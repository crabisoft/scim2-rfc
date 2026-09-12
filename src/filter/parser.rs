use winnow::ascii::digit1;
use winnow::ascii::{Caseless, multispace0};
use winnow::combinator::{alt, delimited, not, opt, preceded, repeat, terminated};
use winnow::prelude::*;
use winnow::token::{any, literal, one_of, take_while};

use super::attribute_path::is_name_character;
use super::{CompareOperator, CompareValue, Filter};
use crate::{AttributePath, Error, PatchPath};

/// Parses the text of a filter.
pub(super) fn filter(text: &str) -> Result<Filter, Error> {
    delimited(multispace0, or_expression, multispace0)
        .parse(text)
        .map_err(|error| Error::InvalidFilter(syntax_error(text, error.offset())))
}

/// Parses the `path` of a PATCH operation (RFC 7644 §3.5.2, Figure 7).
pub(crate) fn patch_path(text: &str) -> Result<PatchPath, Error> {
    delimited(
        multispace0,
        alt((
            patch_values,
            attribute_expression.map(PatchPath::Expression),
            attribute_path.map(PatchPath::Attribute),
        )),
        multispace0,
    )
    .parse(text)
    .map_err(|error| Error::InvalidPath(syntax_error(text, error.offset())))
}

fn patch_values(input: &mut &str) -> ModalResult<PatchPath> {
    let (path, filter) = selection.parse_next(input)?;
    let sub_attribute =
        opt(preceded(literal('.'), take_while(1.., is_name_character))).parse_next(input)?;
    Ok(PatchPath::Values {
        path,
        filter,
        sub_attribute: sub_attribute.map(str::to_owned),
    })
}

fn syntax_error(text: &str, offset: usize) -> String {
    let column = text
        .get(..offset)
        .map_or(0, |before| before.chars().count())
        + 1;
    format!("invalid syntax at column {column}")
}

// RFC 7644 §3.4.2.2: "not" takes precedence over "and", which takes
// precedence over "or".
fn or_expression(input: &mut &str) -> ModalResult<Filter> {
    let first = and_expression.parse_next(input)?;
    repeat(
        0..,
        preceded((multispace0, word("or"), multispace0), and_expression),
    )
    .fold(
        move || first.clone(),
        |left, right| Filter::Or(Box::new(left), Box::new(right)),
    )
    .parse_next(input)
}

fn and_expression(input: &mut &str) -> ModalResult<Filter> {
    let first = primary.parse_next(input)?;
    repeat(
        0..,
        preceded((multispace0, word("and"), multispace0), primary),
    )
    .fold(
        move || first.clone(),
        |left, right| Filter::And(Box::new(left), Box::new(right)),
    )
    .parse_next(input)
}

fn primary(input: &mut &str) -> ModalResult<Filter> {
    alt((negation, group, value_path, attribute_expression)).parse_next(input)
}

// RFC 7644 §3.4.2.2 writes "not(" in its grammar (Figure 1) and "not (" in its
// examples (Figure 2): both are read.
fn negation(input: &mut &str) -> ModalResult<Filter> {
    preceded((word("not"), multispace0), group)
        .map(|filter| Filter::Not(Box::new(filter)))
        .parse_next(input)
}

fn group(input: &mut &str) -> ModalResult<Filter> {
    delimited(
        (literal('('), multispace0),
        or_expression,
        (multispace0, literal(')')),
    )
    .parse_next(input)
}

// A sub-attribute has no sub-attributes: the attribute before the brackets
// cannot be a sub-attribute, and the filter in the brackets cannot hold other
// brackets (errata 4690 and 7322 of RFC 7644 forbid them).
fn value_path(input: &mut &str) -> ModalResult<Filter> {
    let (path, filter) = selection.parse_next(input)?;
    // Not in the grammar of RFC 7644 §3.4.2.2: a sub-attribute after the
    // brackets is one more condition on the same value.
    let condition = attribute_expression.verify(|condition: &Filter| match condition {
        Filter::Present(path) | Filter::Compare { path, .. } => {
            path.uri().is_none() && path.sub_attribute().is_none()
        }
        _ => false,
    });
    let filter = match opt(preceded(literal('.'), condition)).parse_next(input)? {
        Some(condition) => Filter::And(Box::new(filter), Box::new(condition)),
        None => filter,
    };
    Ok(Filter::ValuePath {
        path,
        filter: Box::new(filter),
    })
}

// An attribute and the filter in brackets that selects some of its values.
fn selection(input: &mut &str) -> ModalResult<(AttributePath, Filter)> {
    let path = attribute_path
        .verify(|path: &AttributePath| path.sub_attribute().is_none())
        .parse_next(input)?;
    let filter = delimited(
        (literal('['), multispace0),
        or_expression.verify(|filter: &Filter| !has_value_path(filter)),
        (multispace0, literal(']')),
    )
    .parse_next(input)?;
    Ok((path, filter))
}

fn has_value_path(filter: &Filter) -> bool {
    match filter {
        Filter::ValuePath { .. } => true,
        Filter::And(left, right) | Filter::Or(left, right) => {
            has_value_path(left) || has_value_path(right)
        }
        Filter::Not(filter) => has_value_path(filter),
        Filter::Present(_) | Filter::Compare { .. } => false,
    }
}

fn attribute_expression(input: &mut &str) -> ModalResult<Filter> {
    let path = attribute_path.parse_next(input)?;
    multispace0.parse_next(input)?;
    alt((
        word("pr").map(|()| Filter::Present(path.clone())),
        (compare_operator, multispace0, compare_value).map(|(operator, _, value)| {
            Filter::Compare {
                path: path.clone(),
                operator,
                value,
            }
        }),
    ))
    .parse_next(input)
}

// RFC 7644 §3.4.2.2: "attribute operators used in filters are case
// insensitive".
fn compare_operator(input: &mut &str) -> ModalResult<CompareOperator> {
    alt((
        word("eq").value(CompareOperator::Equal),
        word("ne").value(CompareOperator::NotEqual),
        word("co").value(CompareOperator::Contains),
        word("sw").value(CompareOperator::StartsWith),
        word("ew").value(CompareOperator::EndsWith),
        word("gt").value(CompareOperator::GreaterThan),
        word("ge").value(CompareOperator::GreaterThanOrEqual),
        word("lt").value(CompareOperator::LessThan),
        word("le").value(CompareOperator::LessThanOrEqual),
    ))
    .parse_next(input)
}

fn attribute_path(input: &mut &str) -> ModalResult<AttributePath> {
    take_while(1.., |c: char| {
        !c.is_whitespace() && !matches!(c, '[' | ']' | '(' | ')' | '"')
    })
    .try_map(AttributePath::parse)
    .parse_next(input)
}

fn compare_value(input: &mut &str) -> ModalResult<CompareValue> {
    alt((
        word("true").value(CompareValue::Boolean(true)),
        word("false").value(CompareValue::Boolean(false)),
        word("null").value(CompareValue::Null),
        number,
        string,
    ))
    .parse_next(input)
}

// A keyword, an operator or a literal, whatever its case: RFC 7644 §3.4.2.2
// makes operators case insensitive, and true, false and null are read the same
// way. Whitespace around it is optional, so no name character can follow it:
// "a prand b pr" is not "a pr and b pr".
fn word<'i>(text: &'static str) -> impl ModalParser<&'i str, (), winnow::error::ContextError> {
    terminated(Caseless(text), not(one_of(is_name_character))).void()
}

// RFC 7644 §3.4.2.2: a number follows the JSON rules (RFC 7159).
fn number(input: &mut &str) -> ModalResult<CompareValue> {
    (
        opt(literal('-')),
        alt((
            literal('0').void(),
            (
                one_of('1'..='9'),
                take_while(0.., |c: char| c.is_ascii_digit()),
            )
                .void(),
        )),
        opt((literal('.'), digit1)),
        opt((one_of(['e', 'E']), opt(one_of(['+', '-'])), digit1)),
    )
        .take()
        .try_map(serde_json::from_str::<serde_json::Number>)
        .map(CompareValue::Number)
        .parse_next(input)
}

// RFC 7644 §3.4.2.2: a string follows the JSON rules (RFC 7159), so
// serde_json decodes it, and refuses an unknown escape.
fn string(input: &mut &str) -> ModalResult<CompareValue> {
    let characters = alt((
        take_while(1.., |c: char| c != '"' && c != '\\').void(),
        (literal('\\'), any).void(),
    ));
    (
        literal('"'),
        repeat::<_, _, (), _, _>(0.., characters),
        literal('"'),
    )
        .take()
        .try_map(serde_json::from_str::<String>)
        .map(CompareValue::String)
        .parse_next(input)
}

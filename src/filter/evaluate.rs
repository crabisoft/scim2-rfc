use std::borrow::Cow;

use serde_json::Value;

use super::attribute_path::find_by_name;
use super::{CompareOperator, CompareValue, Filter};
use crate::SchemaAttribute;

impl Filter {
    /// Returns whether a JSON object matches the filter. `attributes` defines
    /// the attributes of the object.
    pub(crate) fn matches(&self, value: &Value, attributes: &[SchemaAttribute]) -> bool {
        match self {
            Filter::Compare {
                path,
                operator,
                value: expected,
            } => {
                let attribute = find_by_name(attributes, path.name());
                let actual = member(value, path.name()).unwrap_or(&Value::Null);
                compare(actual, *operator, expected, attribute)
            }
            Filter::Present(path) => member(value, path.name()).is_some_and(has_value),
            Filter::And(left, right) => {
                left.matches(value, attributes) && right.matches(value, attributes)
            }
            Filter::Or(left, right) => {
                left.matches(value, attributes) || right.matches(value, attributes)
            }
            Filter::Not(filter) => !filter.matches(value, attributes),
            _ => false,
        }
    }
}

impl Filter {
    /// Returns whether one value of the attribute that this comparison or
    /// presence test names matches it. Any other filter matches nothing.
    pub(crate) fn matches_value(&self, value: &Value, attribute: Option<&SchemaAttribute>) -> bool {
        match self {
            Filter::Compare {
                operator,
                value: expected,
                ..
            } => compare(value, *operator, expected, attribute),
            Filter::Present(_) => has_value(value),
            _ => false,
        }
    }
}

// RFC 7644 §3.4.2.2: "If the attribute has a non-empty or non-null value, or
// if it contains a non-empty node for complex attributes, there is a match."
fn has_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(values) => !values.is_empty(),
        Value::Object(members) => !members.is_empty(),
        Value::Bool(_) | Value::Number(_) => true,
    }
}

fn compare(
    actual: &Value,
    operator: CompareOperator,
    expected: &CompareValue,
    attribute: Option<&SchemaAttribute>,
) -> bool {
    // "ne" is the negation of "eq", whatever the types of the two values.
    if operator == CompareOperator::NotEqual {
        return !compare(actual, CompareOperator::Equal, expected, attribute);
    }
    match (actual, expected) {
        (Value::String(actual), CompareValue::String(expected)) => {
            // RFC 7644 §3.4.2.2: the "caseExact" characteristic of the
            // attribute decides the case sensitivity.
            let exact = attribute.and_then(|attribute| attribute.case_exact) == Some(true);
            let (actual, expected) = if exact {
                (
                    Cow::Borrowed(actual.as_str()),
                    Cow::Borrowed(expected.as_str()),
                )
            } else {
                (
                    Cow::Owned(actual.to_lowercase()),
                    Cow::Owned(expected.to_lowercase()),
                )
            };
            match operator {
                CompareOperator::Equal => actual == expected,
                // Handled above, as the negation of "eq".
                CompareOperator::NotEqual => false,
                CompareOperator::Contains => actual.contains(expected.as_ref()),
                CompareOperator::StartsWith => actual.starts_with(expected.as_ref()),
                CompareOperator::EndsWith => actual.ends_with(expected.as_ref()),
                // RFC 7644 §3.4.2.2: "For string attribute types, this is a
                // lexicographical comparison".
                CompareOperator::GreaterThan => actual > expected,
                CompareOperator::GreaterThanOrEqual => actual >= expected,
                CompareOperator::LessThan => actual < expected,
                CompareOperator::LessThanOrEqual => actual <= expected,
            }
        }
        (Value::Bool(actual), CompareValue::Boolean(expected)) => {
            operator == CompareOperator::Equal && actual == expected
        }
        (Value::Number(actual), CompareValue::Number(expected)) => {
            // RFC 7644 §3.4.2.2: "it is a comparison by numeric value".
            let (Some(actual), Some(expected)) = (actual.as_f64(), expected.as_f64()) else {
                return false;
            };
            match operator {
                CompareOperator::Equal => actual == expected,
                CompareOperator::GreaterThan => actual > expected,
                CompareOperator::GreaterThanOrEqual => actual >= expected,
                CompareOperator::LessThan => actual < expected,
                CompareOperator::LessThanOrEqual => actual <= expected,
                _ => false,
            }
        }
        (Value::Null, CompareValue::Null) => operator == CompareOperator::Equal,
        _ => false,
    }
}

// Returns the member of a JSON object named `name`, whatever its case.
fn member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value
        .as_object()?
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests;

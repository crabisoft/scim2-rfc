use super::*;

fn compare(path: &str, operator: CompareOperator, value: CompareValue) -> Filter {
    Filter::Compare {
        path: AttributePath::parse(path).unwrap(),
        operator,
        value,
    }
}

#[test]
fn parses_a_comparison() {
    let filter = Filter::parse(r#"userName eq "bjensen""#);

    assert_eq!(
        filter.ok(),
        Some(compare(
            "userName",
            CompareOperator::Equal,
            CompareValue::String("bjensen".into())
        ))
    );
}

#[test]
fn parses_each_comparison_operator_whatever_its_case() {
    let operators = [
        ("eq", CompareOperator::Equal),
        ("NE", CompareOperator::NotEqual),
        ("Co", CompareOperator::Contains),
        ("sw", CompareOperator::StartsWith),
        ("ew", CompareOperator::EndsWith),
        ("gt", CompareOperator::GreaterThan),
        ("ge", CompareOperator::GreaterThanOrEqual),
        ("lt", CompareOperator::LessThan),
        ("le", CompareOperator::LessThanOrEqual),
    ];

    for (text, operator) in operators {
        let filter = Filter::parse(&format!(r#"title {text} "x""#));

        assert_eq!(
            filter.ok(),
            Some(compare("title", operator, CompareValue::String("x".into()))),
            "{text}"
        );
    }
}

#[test]
fn parses_each_kind_of_comparison_value() {
    let number = |text: &str| CompareValue::Number(serde_json::from_str(text).unwrap());
    let values = [
        ("true", CompareValue::Boolean(true)),
        ("False", CompareValue::Boolean(false)),
        ("NULL", CompareValue::Null),
        ("42", number("42")),
        ("-1.5e3", number("-1.5e3")),
        (r#""O\"Malley""#, CompareValue::String("O\"Malley".into())),
        (r#""café""#, CompareValue::String("café".into())),
    ];

    for (text, value) in values {
        let filter = Filter::parse(&format!("title eq {text}"));

        assert_eq!(
            filter.ok(),
            Some(compare("title", CompareOperator::Equal, value)),
            "{text}"
        );
    }
}

#[test]
fn rejects_a_filter_that_breaks_the_grammar() {
    let invalid = [
        "",
        "   ",
        r#"title eq "a\xb""#,
        r#"title eq "bjensen"#,
        "title eq +1",
        "title eq 01",
        "title eq trueish",
        r#"title regex "a""#,
        "title np",
        "title eq",
        r#"title eq "a" extra"#,
        "(title pr",
        "title pr)",
        "(a pr or (b pr)",
        "externalId eq jyoung",
    ];

    for text in invalid {
        assert!(
            matches!(Filter::parse(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn parses_the_presence_operator() {
    for text in ["title pr", "title PR"] {
        let filter = Filter::parse(text);

        assert_eq!(
            filter.ok(),
            Some(Filter::Present(AttributePath::parse("title").unwrap())),
            "{text}"
        );
    }
}

fn present(path: &str) -> Filter {
    Filter::Present(AttributePath::parse(path).unwrap())
}

fn and(left: Filter, right: Filter) -> Filter {
    Filter::And(Box::new(left), Box::new(right))
}

#[test]
fn parses_and_from_left_to_right_whatever_its_case() {
    let filter = Filter::parse("a pr and b pr AND c pr");

    assert_eq!(
        filter.ok(),
        Some(and(and(present("a"), present("b")), present("c")))
    );
}

fn or(left: Filter, right: Filter) -> Filter {
    Filter::Or(Box::new(left), Box::new(right))
}

#[test]
fn parses_or_with_a_lower_precedence_than_and() {
    let filter = Filter::parse("a pr or b pr and c pr Or d pr");

    assert_eq!(
        filter.ok(),
        Some(or(
            or(present("a"), and(present("b"), present("c"))),
            present("d")
        ))
    );
}

#[test]
fn parses_nested_groups_in_parentheses() {
    let filter = Filter::parse("(( a pr or b pr) and c pr )");

    assert_eq!(
        filter.ok(),
        Some(and(or(present("a"), present("b")), present("c")))
    );
}

fn not(filter: Filter) -> Filter {
    Filter::Not(Box::new(filter))
}

#[test]
fn parses_not_with_the_highest_precedence() {
    let cases = [
        ("a pr and not (b pr)", and(present("a"), not(present("b")))),
        ("NOT(b pr) or c pr", or(not(present("b")), present("c"))),
    ];

    for (text, expected) in cases {
        assert_eq!(Filter::parse(text).ok(), Some(expected), "{text}");
    }
}

fn value_path(path: &str, filter: Filter) -> Filter {
    Filter::ValuePath {
        path: AttributePath::parse(path).unwrap(),
        filter: Box::new(filter),
    }
}

fn string(text: &str) -> CompareValue {
    CompareValue::String(text.into())
}

#[test]
fn parses_a_filter_on_the_values_of_a_multi_valued_attribute() {
    let filter = Filter::parse(r#"emails[ type eq "work" and value co "@example.com" ]"#);

    assert_eq!(
        filter.ok(),
        Some(value_path(
            "emails",
            and(
                compare("type", CompareOperator::Equal, string("work")),
                compare("value", CompareOperator::Contains, string("@example.com"))
            )
        ))
    );
}

#[test]
fn reads_a_sub_attribute_after_the_brackets_as_one_more_condition() {
    let work = || compare("type", CompareOperator::Equal, string("work"));
    let cases = [
        (
            r#"emails[type eq "work"].value co "@acme.com""#,
            value_path(
                "emails",
                and(
                    work(),
                    compare("value", CompareOperator::Contains, string("@acme.com")),
                ),
            ),
        ),
        (
            r#"emails[type eq "work"].display pr"#,
            value_path("emails", and(work(), present("display"))),
        ),
    ];

    for (text, expected) in cases {
        assert_eq!(Filter::parse(text).ok(), Some(expected), "{text}");
    }
}

#[test]
fn rejects_a_filter_in_brackets_that_cannot_select_a_value() {
    let invalid = [
        r#"emails[type eq "work" and x[y eq 1]]"#,
        r#"emails.value[type eq "work"]"#,
        r#"emails[type eq "work"].name.givenName pr"#,
        r#"emails[type eq "work"].urn:example:2.0:Mail:value pr"#,
        "emails[]",
        r#"emails[type eq "work""#,
    ];

    for text in invalid {
        assert!(
            matches!(Filter::parse(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn accepts_any_whitespace_between_the_parts_of_a_filter() {
    let cases = [
        ("  title pr  ", present("title")),
        (
            "title\teq\n\"x\"",
            compare("title", CompareOperator::Equal, string("x")),
        ),
        ("a pr and(b pr)", and(present("a"), present("b"))),
        ("(a pr)and b pr", and(present("a"), present("b"))),
        ("a pr   or    b pr", or(present("a"), present("b"))),
    ];

    for (text, expected) in cases {
        assert_eq!(Filter::parse(text).ok(), Some(expected), "{text:?}");
    }
}

#[test]
fn rejects_a_keyword_glued_to_a_name() {
    for text in ["a prand b pr", "title eqx \"y\"", "title eq trueand b pr"] {
        assert!(
            matches!(Filter::parse(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn reports_the_column_where_the_filter_breaks() {
    let Err(Error::InvalidFilter(message)) = Filter::parse(r#"title eq "a" extra"#) else {
        panic!("the filter must be rejected");
    };

    assert_eq!(message, "invalid syntax at column 14");
}

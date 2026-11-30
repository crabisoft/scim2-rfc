use serde_json::{Value, json};

use super::*;
use crate::{Schema, SchemaAttribute};

/// Returns the sub-attributes of an attribute of the user schema.
fn sub_attributes(attribute: &str) -> Vec<SchemaAttribute> {
    Schema::user()
        .attributes
        .into_iter()
        .find(|a| a.name == attribute)
        .map(|a| a.sub_attributes)
        .unwrap()
}

fn matches(filter: &str, value: &Value, attributes: &[SchemaAttribute]) -> bool {
    Filter::parse(filter)
        .unwrap()
        .matches_record(value, attributes)
}

#[test]
fn compares_strings_with_the_case_of_the_attribute() {
    let email = json!({ "value": "BJensen@Example.com", "type": "work" });
    let emails = sub_attributes("emails");
    let code = json!({ "code": "ABC" });
    let exact = [SchemaAttribute {
        case_exact: Some(true),
        ..SchemaAttribute::string("code", "A case-exact code.")
    }];

    assert!(matches(r#"type eq "WORK""#, &email, &emails));
    assert!(matches(
        r#"value eq "bjensen@example.com""#,
        &email,
        &emails
    ));
    assert!(!matches(r#"type eq "home""#, &email, &emails));
    assert!(matches(r#"code eq "ABC""#, &code, &exact));
    assert!(!matches(r#"code eq "abc""#, &code, &exact));
}

#[test]
fn applies_each_operator_to_strings() {
    let email = json!({ "value": "bjensen@example.com", "type": "work" });
    let emails = sub_attributes("emails");
    let cases = [
        (r#"type ne "home""#, true),
        (r#"type ne "WORK""#, false),
        (r#"value co "@EXAMPLE""#, true),
        (r#"value co "@jensen""#, false),
        (r#"value sw "BJensen""#, true),
        (r#"value sw "example""#, false),
        (r#"value ew ".COM""#, true),
        (r#"value ew ".org""#, false),
        (r#"type gt "home""#, true),
        (r#"type gt "work""#, false),
        (r#"type ge "work""#, true),
        (r#"type lt "zone""#, true),
        (r#"type lt "work""#, false),
        (r#"type le "WORK""#, true),
    ];

    for (filter, expected) in cases {
        assert_eq!(matches(filter, &email, &emails), expected, "{filter}");
    }
}

#[test]
fn compares_booleans_numbers_and_null() {
    let email = json!({ "value": "b@example.com", "primary": true, "rank": 2 });
    let emails = sub_attributes("emails");
    let cases = [
        ("primary eq true", true),
        ("primary eq false", false),
        ("primary ne false", true),
        ("rank eq 2", true),
        ("rank eq 2.0", true),
        ("rank gt 1", true),
        ("rank le 1.5", false),
        ("display eq null", true),
        ("primary eq null", false),
        ("display ne null", false),
        ("primary ne null", true),
        (r#"primary eq "true""#, false),
        (r#"primary ne "true""#, true),
    ];

    for (filter, expected) in cases {
        assert_eq!(matches(filter, &email, &emails), expected, "{filter}");
    }
}

#[test]
fn tests_presence_and_combines_conditions() {
    let email = json!({
        "value": "b@example.com",
        "type": "work",
        "display": null,
        "tags": [],
        "nick": "",
        "empty": {},
        "full": { "a": 1 }
    });
    let emails = sub_attributes("emails");
    let cases = [
        ("value pr", true),
        ("display pr", false),
        ("tags pr", false),
        ("primary pr", false),
        ("nick pr", false),
        ("empty pr", false),
        ("full pr", true),
        (r#"type eq "work" and value pr"#, true),
        (r#"type eq "home" and value pr"#, false),
        (r#"type eq "home" or value pr"#, true),
        (r#"type eq "home" or primary pr"#, false),
        (r#"not (type eq "home")"#, true),
        ("not (value pr)", false),
    ];

    for (filter, expected) in cases {
        assert_eq!(matches(filter, &email, &emails), expected, "{filter}");
    }
}

#[test]
fn orders_numbers() {
    let value = json!({ "rank": 2 });
    let cases = [
        ("rank gt 2", false),
        ("rank ge 2", true),
        ("rank ge 3", false),
        ("rank lt 3", true),
        ("rank lt 2", false),
        ("rank le 2", true),
    ];

    for (filter, expected) in cases {
        assert_eq!(matches(filter, &value, &[]), expected, "{filter}");
    }
}

#[test]
fn compares_one_simple_value_of_an_attribute() {
    let value_matches =
        |filter: &str, value: Value| Filter::parse(filter).unwrap().matches_value(&value, None);

    assert!(value_matches(r#"schemas ne "a""#, json!("b")));
    assert!(!value_matches(r#"schemas ne "a""#, json!("A")));
    assert!(value_matches("schemas pr", json!("a")));
    assert!(!value_matches("schemas pr", json!("")));
    assert!(!value_matches("schemas pr and schemas pr", json!("a")));
}

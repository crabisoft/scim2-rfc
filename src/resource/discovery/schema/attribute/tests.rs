use serde_json::json;

use super::*;

#[test]
fn describes_a_string_attribute_with_the_default_characteristics() {
    let attribute = SchemaAttribute::string("nickName", "The casual way to address the user.");

    assert_eq!(
        serde_json::to_value(attribute).unwrap(),
        json!({
            "name": "nickName",
            "type": "string",
            "multiValued": false,
            "description": "The casual way to address the user.",
            "required": false,
            "caseExact": false,
            "mutability": "readWrite",
            "returned": "default",
            "uniqueness": "none",
        })
    );
}

#[test]
fn serializes_each_attribute_type() {
    let values = [
        (AttributeType::String, "string"),
        (AttributeType::Boolean, "boolean"),
        (AttributeType::Decimal, "decimal"),
        (AttributeType::Integer, "integer"),
        (AttributeType::DateTime, "dateTime"),
        (AttributeType::Reference, "reference"),
        (AttributeType::Binary, "binary"),
        (AttributeType::Complex, "complex"),
    ];

    for (value, text) in values {
        assert_eq!(serde_json::to_value(value).unwrap(), json!(text));
    }
}

#[test]
fn serializes_each_mutability() {
    let values = [
        (Mutability::ReadOnly, "readOnly"),
        (Mutability::ReadWrite, "readWrite"),
        (Mutability::Immutable, "immutable"),
        (Mutability::WriteOnly, "writeOnly"),
    ];

    for (value, text) in values {
        assert_eq!(serde_json::to_value(value).unwrap(), json!(text));
    }
}

#[test]
fn serializes_each_returned() {
    let values = [
        (Returned::Always, "always"),
        (Returned::Never, "never"),
        (Returned::Default, "default"),
        (Returned::Request, "request"),
    ];

    for (value, text) in values {
        assert_eq!(serde_json::to_value(value).unwrap(), json!(text));
    }
}

#[test]
fn serializes_each_uniqueness() {
    let values = [
        (Uniqueness::None, "none"),
        (Uniqueness::Server, "server"),
        (Uniqueness::Global, "global"),
    ];

    for (value, text) in values {
        assert_eq!(serde_json::to_value(value).unwrap(), json!(text));
    }
}

#[test]
fn describes_a_boolean_attribute_without_case_or_uniqueness() {
    let attribute = SchemaAttribute::boolean("active", "The administrative status of the user.");

    assert_eq!(
        serde_json::to_value(attribute).unwrap(),
        json!({
            "name": "active",
            "type": "boolean",
            "multiValued": false,
            "description": "The administrative status of the user.",
            "required": false,
            "mutability": "readWrite",
            "returned": "default",
        })
    );
}

#[test]
fn describes_a_complex_attribute_with_its_sub_attributes() {
    let attribute = SchemaAttribute::complex(
        "name",
        "The components of the user's real name.",
        vec![SchemaAttribute::string(
            "givenName",
            "The given name of the User.",
        )],
    );

    assert_eq!(
        serde_json::to_value(attribute).unwrap(),
        json!({
            "name": "name",
            "type": "complex",
            "multiValued": false,
            "description": "The components of the user's real name.",
            "required": false,
            "mutability": "readWrite",
            "returned": "default",
            "subAttributes": [{
                "name": "givenName",
                "type": "string",
                "multiValued": false,
                "description": "The given name of the User.",
                "required": false,
                "caseExact": false,
                "mutability": "readWrite",
                "returned": "default",
                "uniqueness": "none",
            }],
        })
    );
}

#[test]
fn describes_a_reference_attribute_with_its_reference_types() {
    let attribute = SchemaAttribute::reference(
        "profileUrl",
        "A fully qualified URL pointing to a page representing the User's online profile.",
        &["external"],
    );

    assert_eq!(
        serde_json::to_value(attribute).unwrap(),
        json!({
            "name": "profileUrl",
            "type": "reference",
            "referenceTypes": ["external"],
            "multiValued": false,
            "description": "A fully qualified URL pointing to a page representing the User's online profile.",
            "required": false,
            "caseExact": false,
            "mutability": "readWrite",
            "returned": "default",
            "uniqueness": "none",
        })
    );
}

#[test]
fn describes_a_binary_attribute() {
    let attribute = SchemaAttribute::binary("value", "The value of an X.509 certificate.");

    assert_eq!(
        serde_json::to_value(attribute).unwrap(),
        json!({
            "name": "value",
            "type": "binary",
            "multiValued": false,
            "description": "The value of an X.509 certificate.",
            "required": false,
            "caseExact": false,
            "mutability": "readWrite",
            "returned": "default",
            "uniqueness": "none",
        })
    );
}

#[test]
fn lists_the_canonical_values_of_an_attribute() {
    let mut attribute =
        SchemaAttribute::string("type", "A label indicating the attribute's function.");
    attribute.canonical_values = Some(vec!["work".into(), "home".into()]);

    let json = serde_json::to_value(attribute).unwrap();

    assert_eq!(json.get("canonicalValues"), Some(&json!(["work", "home"])));
}

#[test]
fn keeps_an_explicit_empty_list_of_canonical_values() {
    let mut attribute =
        SchemaAttribute::string("type", "A label indicating the attribute's function.");
    attribute.canonical_values = Some(Vec::new());

    let json = serde_json::to_value(attribute).unwrap();

    assert_eq!(json.get("canonicalValues"), Some(&json!([])));
}

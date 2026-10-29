use serde_json::{Value, json};

use super::*;

/// Returns a schema of RFC 7643 §8.7.1, without its `meta`.
fn rfc_schema(id: &str) -> Value {
    let schemas: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/rfc7643_schemas.json"
    ))
    .unwrap();
    let mut schema = schemas
        .into_iter()
        .find(|schema| schema.get("id") == Some(&Value::from(id)))
        .unwrap();
    schema.as_object_mut().unwrap().remove("meta");
    schema
}

#[track_caller]
fn assert_same_json(actual: &Value, expected: &Value) {
    if let Some(path) = first_difference(actual, expected, String::new()) {
        panic!("first difference at `{path}`");
    }
}

fn first_difference(actual: &Value, expected: &Value, path: String) -> Option<String> {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            a.keys()
                .chain(e.keys())
                .find_map(|key| match (a.get(key), e.get(key)) {
                    (Some(x), Some(y)) => first_difference(x, y, format!("{path}.{key}")),
                    _ => Some(format!("{path}.{key}")),
                })
        }
        (Value::Array(a), Value::Array(e)) if a.len() == e.len() => {
            a.iter().zip(e).enumerate().find_map(|(i, (x, y))| {
                let label = y
                    .get("name")
                    .and_then(Value::as_str)
                    .map_or(i.to_string(), String::from);
                first_difference(x, y, format!("{path}[{label}]"))
            })
        }
        _ if actual == expected => None,
        _ => Some(path),
    }
}

#[test]
fn declares_the_group_schema_of_rfc_7643_with_the_display_of_its_members() {
    let actual = serde_json::to_value(Schema::group()).unwrap();
    let mut expected = rfc_schema("urn:ietf:params:scim:schemas:core:2.0:Group");
    // RFC 7643 §8.7.1 does not list "display"; §2.4 and the group of §8.4 do.
    let members = expected
        .get_mut("attributes")
        .and_then(Value::as_array_mut)
        .and_then(|attributes| {
            attributes
                .iter_mut()
                .find(|attribute| attribute.get("name") == Some(&json!("members")))
        })
        .and_then(|members| members.get_mut("subAttributes"))
        .and_then(Value::as_array_mut)
        .unwrap();
    members.insert(
        1,
        json!({
            "name": "display",
            "type": "string",
            "multiValued": false,
            "description": "A human-readable name, primarily used for display purposes.",
            "required": false,
            "caseExact": false,
            "mutability": "immutable",
            "returned": "default",
            "uniqueness": "none"
        }),
    );

    assert_same_json(&actual, &expected);
}

#[test]
fn declares_the_enterprise_user_schema_of_rfc_7643() {
    let actual = serde_json::to_value(Schema::enterprise_user()).unwrap();

    assert_same_json(
        &actual,
        &rfc_schema("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User"),
    );
}

#[test]
fn declares_the_user_schema_of_rfc_7643() {
    let actual = serde_json::to_value(Schema::user()).unwrap();

    assert_same_json(
        &actual,
        &rfc_schema("urn:ietf:params:scim:schemas:core:2.0:User"),
    );
}

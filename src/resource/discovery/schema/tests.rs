use serde_json::Value;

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
fn declares_the_group_schema_of_rfc_7643() {
    let actual = serde_json::to_value(Schema::group()).unwrap();

    assert_same_json(
        &actual,
        &rfc_schema("urn:ietf:params:scim:schemas:core:2.0:Group"),
    );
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

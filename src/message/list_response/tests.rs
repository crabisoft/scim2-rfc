use super::*;

#[test]
fn builds_list_response_with_accurate_items_per_page() {
    let response = ListResponse::new(42, 1, vec![1, 2]);

    let body = serde_json::to_value(&response).unwrap();

    assert_eq!(body.get("itemsPerPage"), Some(&serde_json::json!(2)));
    assert_eq!(body.get("totalResults"), Some(&serde_json::json!(42)));
    assert_eq!(body.get("startIndex"), Some(&serde_json::json!(1)));
}

#[test]
fn serializes_list_response_with_rfc_schema_and_resources_key() {
    let response = ListResponse::new(2, 1, vec!["a", "b"]);

    let body = serde_json::to_value(&response).unwrap();

    assert_eq!(body.get("Resources"), Some(&serde_json::json!(["a", "b"])));
    assert_eq!(
        body.get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:api:messages:2.0:ListResponse"
        ]))
    );
}

#[test]
fn keeps_an_empty_resources_array_on_an_empty_page() {
    let response = ListResponse::<String>::new(42, 1, Vec::new());

    let body = serde_json::to_value(&response).unwrap();

    assert_eq!(body.get("Resources"), Some(&serde_json::json!([])));
    assert_eq!(body.get("itemsPerPage"), Some(&serde_json::json!(0)));
    assert_eq!(body.get("totalResults"), Some(&serde_json::json!(42)));
}

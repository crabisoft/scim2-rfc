use super::*;

#[test]
fn serializes_scim_error_status_as_string() {
    let response = ScimErrorResponse::new(409, Some(ScimType::Uniqueness), "exists");

    let body = serde_json::to_value(&response).unwrap();

    assert_eq!(body.get("status"), Some(&serde_json::json!("409")));
    assert_eq!(
        body.get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:api:messages:2.0:Error"
        ]))
    );
}

#[test]
fn maps_all_scim_error_variants_to_rfc_status_and_type() {
    assert_maps_to(
        Error::InvalidFilter("userName eq".into()),
        "400",
        Some("invalidFilter"),
    );
    assert_maps_to(Error::NotFound("2819c223".into()), "404", None);
    assert_maps_to(Error::Mutability("x".into()), "400", Some("mutability"));
    assert_maps_to(Error::InvalidValue("x".into()), "400", Some("invalidValue"));
    assert_maps_to(Error::InvalidPath("x".into()), "400", Some("invalidPath"));
    assert_maps_to(Error::NoTarget("x".into()), "400", Some("noTarget"));
    assert_maps_to(
        Error::InvalidPatch("x".into()),
        "400",
        Some("invalidSyntax"),
    );
    assert_maps_to(
        Error::UniquenessConflict("userName".into()),
        "409",
        Some("uniqueness"),
    );
}

#[track_caller]
fn assert_maps_to(error: Error, status: &str, scim_type: Option<&str>) {
    let body = serde_json::to_value(ScimErrorResponse::from(&error)).unwrap();

    assert_eq!(body.get("status"), Some(&serde_json::json!(status)));
    assert_eq!(
        body.get("scimType"),
        scim_type.map(|keyword| serde_json::json!(keyword)).as_ref()
    );
}

#[test]
fn hides_backend_failure_details_from_the_client() {
    let error = Error::Backend("connection to db.internal:5432 refused".into());

    let body = serde_json::to_value(ScimErrorResponse::from(&error)).unwrap();

    assert_eq!(body.get("status"), Some(&serde_json::json!("500")));
    assert_eq!(body.get("scimType"), None);
    assert_eq!(
        body.get("detail"),
        Some(&serde_json::json!("internal server error"))
    );
}

#[test]
fn can_cross_threads() {
    fn assert_send_sync<T: Send + Sync + 'static>() {}

    assert_send_sync::<Error>();
}

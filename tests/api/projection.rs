use scim2_rfc::{Projection, Schema};

#[test]
fn returns_the_shape_of_the_attributes_example_of_rfc_7644() {
    let user: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_full_user.json")).unwrap();
    let projection = Projection::new(Some("userName"), None).unwrap();

    let projected = projection.apply(&user, &Schema::user(), &[Schema::enterprise_user()]);

    // RFC 7644 §3.9 returns "schemas", "id" and "userName" for
    // attributes=userName.
    assert_eq!(
        projected,
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
            "id": "2819c223-7f76-453a-919d-413861904646",
            "userName": "bjensen@example.com"
        })
    );
}

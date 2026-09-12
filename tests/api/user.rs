use scim2_rfc::{ScimUser, UserName};

#[test]
fn round_trips_the_full_user_example_of_rfc_7643() {
    let mut input: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_full_user.json")).unwrap();

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    assert!(user.extensions.is_empty(), "{:?}", user.extensions.keys());
    input.as_object_mut().unwrap().remove("password");
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn builds_a_user_from_its_user_name() {
    let user = ScimUser::new(UserName::parse("bjensen@example.com").unwrap());

    assert_eq!(
        serde_json::to_value(&user).unwrap(),
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
            "userName": "bjensen@example.com",
        })
    );
}

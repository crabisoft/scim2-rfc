use scim2_rfc::{Error, Password, ScimUser, UserName, UserNameComparison, UserNameKey};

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
fn reads_the_password_of_the_full_user_example_of_rfc_7643() {
    let user: ScimUser =
        serde_json::from_str(include_str!("../fixtures/rfc7643_full_user.json")).unwrap();

    assert_eq!(
        user.password.as_ref().map(Password::expose),
        Some("t1meMa$heen")
    );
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

// A rule of the application: the user name before an "@", in ASCII lower case.
struct LocalPart;

impl UserNameComparison for LocalPart {
    fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error> {
        let text = user_name.as_str();
        let local = text.split_once('@').map_or(text, |(local, _)| local);
        Ok(UserNameKey::new(local.to_ascii_lowercase()))
    }
}

#[test]
fn compares_user_names_through_a_rule_of_the_application() -> Result<(), Error> {
    let key = LocalPart.key(&UserName::parse("BJensen@example.com")?)?;

    assert_eq!(key.as_str(), "bjensen");
    Ok(())
}

use serde_json::json;

use super::*;
use crate::{UserName, UsernameCaseMapped};

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";

fn prepare(body: serde_json::Value) -> Result<PreparedUser, Error> {
    prepare_user(&body, &ResourceDefinition::user(), &UsernameCaseMapped)
}

#[test]
fn prepares_a_user_with_the_key_of_its_user_name() {
    let prepared = prepare(json!({ "schemas": [USER], "userName": "BJensen" })).unwrap();

    assert_eq!(
        prepared.user.user_name.as_ref().map(UserName::as_str),
        Some("BJensen")
    );
    assert_eq!(
        prepared.user_name_key,
        UsernameCaseMapped
            .key(&UserName::parse("bjensen").unwrap())
            .unwrap()
    );
}

#[test]
fn ignores_the_read_only_attributes_of_the_body() {
    // RFC 7644 §3.3: readOnly attributes in the body "SHALL be ignored".
    let prepared = prepare(json!({
        "schemas": [USER],
        "userName": "bjensen",
        "id": "2819c223",
        "meta": { "resourceType": "User" },
        "groups": [{ "value": "e9e30dba" }],
    }))
    .unwrap();

    assert_eq!(prepared.user.id, None);
    assert_eq!(prepared.user.meta, None);
    assert!(prepared.user.groups.is_empty());
}

#[test]
fn ignores_the_attributes_and_the_extensions_that_the_definition_does_not_name() {
    let badge = "urn:example:params:scim:schemas:extension:badge:2.0:User";
    let prepared = prepare(json!({
        "schemas": [USER, badge],
        "userName": "bjensen",
        "customAttr": 42,
        badge: { "code": "B-17" },
    }))
    .unwrap();

    assert!(
        prepared.user.extensions.is_empty(),
        "{:?}",
        prepared.user.extensions.keys()
    );
    assert_eq!(
        serde_json::to_value(&prepared.user).unwrap().get("schemas"),
        Some(&json!([USER]))
    );
}

#[test]
fn ignores_the_read_only_and_unknown_sub_attributes_of_the_body() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let prepared = prepare(json!({
        "schemas": [USER, enterprise],
        "userName": "bjensen",
        "emails": [{ "value": "bjensen@example.com", "label": "desk" }],
        enterprise: {
            "department": "Tour Operations",
            "badge": "B-17",
            "manager": { "value": "26118915", "displayName": "John Smith" },
        },
    }))
    .unwrap();

    let email = prepared.user.emails.first().unwrap();
    assert!(email.extensions.is_empty(), "{:?}", email.extensions.keys());
    let extension = prepared.user.enterprise.unwrap();
    assert!(
        extension.extensions.is_empty(),
        "{:?}",
        extension.extensions.keys()
    );
    assert_eq!(extension.department.as_deref(), Some("Tour Operations"));
    let manager = extension.manager.unwrap();
    assert_eq!(manager.value.as_deref(), Some("26118915"));
    assert_eq!(manager.display_name, None);
}

#[test]
fn reads_the_attribute_names_of_the_body_whatever_their_case() {
    // RFC 7643 §2.1: "Attribute names are case insensitive".
    let prepared = prepare(json!({
        "Schemas": [USER],
        "USERNAME": "bjensen",
        "Emails": [{ "VALUE": "bjensen@example.com" }],
        "URN:IETF:PARAMS:SCIM:SCHEMAS:EXTENSION:ENTERPRISE:2.0:USER": { "Department": "Tour Operations" },
    }))
    .unwrap();

    assert_eq!(
        prepared
            .user
            .emails
            .first()
            .and_then(|email| email.value.as_deref()),
        Some("bjensen@example.com")
    );
    assert_eq!(
        prepared
            .user
            .enterprise
            .and_then(|enterprise| enterprise.department),
        Some("Tour Operations".into())
    );
}

const BADGE: &str = "urn:example:params:scim:schemas:extension:badge:2.0:User";

// The users with a badge extension that is required and has a required code.
fn users_with_a_required_badge() -> Result<ResourceDefinition, Error> {
    let mut resource_type = crate::ResourceType::user();
    resource_type.schema_extensions = vec![crate::SchemaExtension::new(BADGE, true)];
    let mut code = SchemaAttribute::string("code", "The code of the badge.");
    code.required = true;
    let badge = crate::Schema::new(
        BADGE,
        vec![code, SchemaAttribute::string("note", "A note.")],
    );
    ResourceDefinition::new(resource_type, &[crate::Schema::user(), badge])
}

#[test]
fn rejects_a_body_without_a_required_extension_or_attribute() -> Result<(), Error> {
    let definition = users_with_a_required_badge()?;
    let bodies = [
        json!({ "userName": "bjensen" }),
        json!({ "userName": "bjensen", BADGE: { "note": "spare" } }),
        json!({ BADGE: { "code": "B-17" } }),
    ];

    for body in bodies {
        let result = prepare_user(&body, &definition, &UsernameCaseMapped);
        assert!(
            matches!(result, Err(Error::InvalidValue(_))),
            "{body}: {result:?}"
        );
    }
    Ok(())
}

#[test]
fn prepares_a_body_with_its_required_extension_and_attributes() -> Result<(), Error> {
    let definition = users_with_a_required_badge()?;
    let body = json!({ "userName": "bjensen", BADGE: { "code": "B-17" } });

    let prepared = prepare_user(&body, &definition, &UsernameCaseMapped)?;

    assert_eq!(
        prepared.user.extensions.get(BADGE),
        Some(&json!({ "code": "B-17" }))
    );
    Ok(())
}

#[test]
fn rejects_a_user_name_that_the_comparison_refuses() {
    let result = prepare(json!({ "schemas": [USER], "userName": "b jensen" }));

    assert!(matches!(result, Err(Error::InvalidValue(_))), "{result:?}");
}

const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";

#[test]
fn prepares_a_group_without_its_read_only_and_unknown_attributes() -> Result<(), Error> {
    let body = json!({
        "schemas": [GROUP],
        "id": "e9e30dba",
        "displayName": "Tour Guides",
        "members": [{ "value": "2819c223", "label": "lead" }],
        "customAttr": 42,
    });

    let group = prepare_group(&body, &ResourceDefinition::group())?;

    assert_eq!(group.id, None);
    assert_eq!(group.display_name.as_deref(), Some("Tour Guides"));
    assert!(group.extensions.is_empty(), "{:?}", group.extensions.keys());
    let member = group.members.first();
    assert_eq!(
        member.and_then(|member| member.value.as_deref()),
        Some("2819c223")
    );
    assert!(member.is_some_and(|member| member.extensions.is_empty()));
    Ok(())
}

#[test]
fn rejects_a_group_body_without_display_name() {
    let result = prepare_group(&json!({ "schemas": [GROUP] }), &ResourceDefinition::group());

    assert!(matches!(result, Err(Error::InvalidValue(_))), "{result:?}");
}

#[test]
fn reads_a_boolean_sent_as_the_text_true_or_false_whatever_its_case() {
    let prepared = prepare(json!({
        "schemas": [USER],
        "userName": "bjensen",
        "active": "True",
        "emails": [{ "value": "bjensen@example.com", "primary": "FALSE" }],
    }))
    .unwrap();

    assert_eq!(prepared.user.active, Some(true));
    assert_eq!(
        prepared.user.emails.first().and_then(|email| email.primary),
        Some(false)
    );
}

#[test]
fn rejects_a_boolean_sent_as_another_text() {
    let prepared = prepare(json!({ "schemas": [USER], "userName": "bjensen", "active": "yes" }));

    assert!(matches!(prepared, Err(Error::InvalidValue(_))));
}

#[test]
fn keeps_the_display_of_the_members_of_a_group() -> Result<(), Error> {
    let body = json!({
        "schemas": [GROUP],
        "displayName": "Tour Guides",
        "members": [{ "value": "2819c223", "display": "Babs Jensen" }],
    });

    let group = prepare_group(&body, &ResourceDefinition::group())?;

    assert_eq!(
        group
            .members
            .first()
            .and_then(|member| member.display.as_deref()),
        Some("Babs Jensen")
    );
    Ok(())
}

fn password_of(prepared: &PreparedUser) -> Option<&str> {
    match &prepared.password {
        PasswordChange::Set(password) => Some(password.expose()),
        PasswordChange::Unchanged | PasswordChange::Removed => None,
    }
}

#[test]
fn gives_the_password_of_the_body_apart_from_the_user() -> Result<(), Error> {
    // RFC 7643 §4.1.1: a service provider that holds the password "SHOULD"
    // hash it, so the store gets it apart from the attributes it returns.
    let prepared = prepare(json!({ "userName": "bjensen", "password": "t1meMa$heen" }))?;

    assert_eq!(password_of(&prepared), Some("t1meMa$heen"));
    assert!(prepared.user.password.is_none());
    Ok(())
}

#[test]
fn removes_the_password_that_the_body_sets_to_null_and_keeps_the_one_it_leaves_out()
-> Result<(), Error> {
    let removed = prepare(json!({ "userName": "bjensen", "Password": null }))?;
    let left_out = prepare(json!({ "userName": "bjensen" }))?;

    assert!(matches!(removed.password, PasswordChange::Removed));
    assert!(matches!(left_out.password, PasswordChange::Unchanged));
    Ok(())
}

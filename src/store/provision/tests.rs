use secrecy::ExposeSecret;
use serde_json::json;

use super::*;
use crate::store::{ScimGroupStore, ScimUserStore};
use crate::testing::{FixedIdUsers, MemGroups, MemUsers, block_on};
use crate::{Group, ResourceDefinition, UserName, UsernameCaseMapped};

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";

fn create(users: &MemUsers, body: serde_json::Value) -> Result<ScimUser, Error> {
    block_on(create_user(
        users,
        &body,
        &ResourceDefinition::user(),
        &UsernameCaseMapped,
    ))?
}

#[test]
fn creates_a_user_with_the_id_that_the_store_issues() -> Result<(), Error> {
    let users = MemUsers::default();

    let user = create(&users, json!({ "schemas": [USER], "userName": "bjensen" }))?;

    let id = user
        .id
        .clone()
        .ok_or_else(|| Error::NotFound("no id".into()))?;
    let stored = block_on(users.get(&id))??;
    assert_eq!(
        stored
            .and_then(|stored| stored.user_name)
            .as_ref()
            .map(UserName::as_str),
        Some("bjensen")
    );
    Ok(())
}

#[test]
fn refuses_a_user_whose_user_name_has_the_key_of_another() -> Result<(), Error> {
    let users = MemUsers::default();
    create(&users, json!({ "schemas": [USER], "userName": "BJensen" }))?;

    let second = create(&users, json!({ "schemas": [USER], "userName": "bjensen" }));

    assert!(
        matches!(second, Err(Error::UniquenessConflict(_))),
        "{second:?}"
    );
    Ok(())
}

#[test]
fn refuses_an_id_that_contains_bulk_id() {
    // RFC 7643 §3.1: "bulkId" "MUST NOT be used within any unique identifier
    // value".
    for id in ["bulkId", "x-bulkId-1"].map(Some) {
        let user = block_on(create_user(
            &FixedIdUsers(id),
            &json!({ "schemas": [USER], "userName": "bjensen" }),
            &ResourceDefinition::user(),
            &UsernameCaseMapped,
        ));

        assert!(
            matches!(user, Ok(Err(Error::Backend(_)))),
            "{id:?}: {user:?}"
        );
    }
}

#[test]
fn refuses_a_created_user_without_id() {
    // RFC 7643 §3.1: "Each representation of the resource MUST include a
    // non-empty "id" value."
    let user = block_on(create_user(
        &FixedIdUsers(None),
        &json!({ "schemas": [USER], "userName": "bjensen" }),
        &ResourceDefinition::user(),
        &UsernameCaseMapped,
    ));

    assert!(matches!(user, Ok(Err(Error::Backend(_)))), "{user:?}");
}

#[test]
fn gets_a_user_by_its_id_or_finds_none() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(&users, json!({ "schemas": [USER], "userName": "bjensen" }))?;
    let id = created
        .id
        .clone()
        .ok_or_else(|| Error::NotFound("no id".into()))?;

    let found = block_on(get_user(&users, &id))??;
    let missing = block_on(get_user(&users, &ResourceId::parse("missing")?))?;

    assert_eq!(found.id, Some(id));
    assert!(matches!(missing, Err(Error::NotFound(_))), "{missing:?}");
    Ok(())
}

fn replace(users: &MemUsers, id: &ResourceId, body: serde_json::Value) -> Result<ScimUser, Error> {
    block_on(replace_user(
        users,
        id,
        &body,
        &ResourceDefinition::user(),
        &UsernameCaseMapped,
    ))?
}

#[test]
fn replaces_the_attributes_of_a_user() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "schemas": [USER], "userName": "bjensen", "displayName": "Babs" }),
    )?;
    let id = created
        .id
        .clone()
        .ok_or_else(|| Error::NotFound("no id".into()))?;

    replace(
        &users,
        &id,
        json!({ "schemas": [USER], "userName": "bjensen", "title": "Tour Guide" }),
    )?;

    let stored = block_on(get_user(&users, &id))??;
    assert_eq!(stored.display_name, None);
    assert_eq!(stored.title.as_deref(), Some("Tour Guide"));
    Ok(())
}

// The users, with a "nickName" that is immutable.
fn users_with_an_immutable_nick_name() -> Result<ResourceDefinition, Error> {
    let mut schema = crate::Schema::user();
    for attribute in &mut schema.attributes {
        if attribute.name == "nickName" {
            attribute.mutability = crate::Mutability::Immutable;
        }
    }
    ResourceDefinition::new(
        crate::ResourceType::user(),
        &[schema, crate::Schema::enterprise_user()],
    )
}

#[test]
fn keeps_the_value_of_an_immutable_attribute_that_is_set() -> Result<(), Error> {
    let definition = users_with_an_immutable_nick_name()?;
    let users = MemUsers::default();
    let put = |id: &ResourceId, body: serde_json::Value| {
        block_on(replace_user(
            &users,
            id,
            &body,
            &definition,
            &UsernameCaseMapped,
        ))
    };
    let babs = block_on(create_user(
        &users,
        &json!({ "userName": "bjensen", "nickName": "Babs" }),
        &definition,
        &UsernameCaseMapped,
    ))??;
    let babs = babs.id.ok_or_else(|| Error::NotFound("no id".into()))?;
    let jim = block_on(create_user(
        &users,
        &json!({ "userName": "jsmith" }),
        &definition,
        &UsernameCaseMapped,
    ))??;
    let jim = jim.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    let changed = put(&babs, json!({ "userName": "bjensen", "nickName": "Bob" }))?;
    let same = put(&babs, json!({ "userName": "bjensen", "nickName": "Babs" }))?;
    let first = put(&jim, json!({ "userName": "jsmith", "nickName": "Jim" }))?;

    assert!(matches!(changed, Err(Error::Mutability(_))), "{changed:?}");
    assert!(same.is_ok(), "{same:?}");
    assert!(first.is_ok(), "{first:?}");
    Ok(())
}

#[test]
fn keeps_an_immutable_value_that_the_replacement_leaves_out() -> Result<(), Error> {
    let definition = users_with_an_immutable_nick_name()?;
    let users = MemUsers::default();
    let created = block_on(create_user(
        &users,
        &json!({ "userName": "bjensen", "nickName": "Babs" }),
        &definition,
        &UsernameCaseMapped,
    ))??;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    let replaced = block_on(replace_user(
        &users,
        &id,
        &json!({ "userName": "bjensen" }),
        &definition,
        &UsernameCaseMapped,
    ))??;

    assert_eq!(replaced.nick_name.as_deref(), Some("Babs"));
    Ok(())
}

#[test]
fn refuses_a_replacement_that_takes_the_user_name_key_of_another() -> Result<(), Error> {
    let users = MemUsers::default();
    create(&users, json!({ "schemas": [USER], "userName": "bjensen" }))?;
    let jim = create(&users, json!({ "schemas": [USER], "userName": "jsmith" }))?;
    let jim = jim.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    let taken = replace(
        &users,
        &jim,
        json!({ "schemas": [USER], "userName": "BJensen" }),
    );
    let own = replace(
        &users,
        &jim,
        json!({ "schemas": [USER], "userName": "JSmith" }),
    );

    assert!(
        matches!(taken, Err(Error::UniquenessConflict(_))),
        "{taken:?}"
    );
    assert!(own.is_ok(), "{own:?}");
    Ok(())
}

#[test]
fn never_creates_a_user_on_replace() -> Result<(), Error> {
    // RFC 7644 §3.5.1: "HTTP PUT MUST NOT be used to create new resources."
    let users = MemUsers::default();
    let missing = ResourceId::parse("user-1")?;

    let replaced = replace(
        &users,
        &missing,
        json!({ "schemas": [USER], "userName": "bjensen" }),
    );

    assert!(matches!(replaced, Err(Error::NotFound(_))), "{replaced:?}");
    assert!(block_on(users.get(&missing))??.is_none());
    Ok(())
}

#[test]
fn deletes_a_user_and_finds_it_no_more() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(&users, json!({ "schemas": [USER], "userName": "bjensen" }))?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    block_on(delete_user(&users, &id))??;
    let again = block_on(delete_user(&users, &id))?;

    assert!(matches!(
        block_on(get_user(&users, &id))?,
        Err(Error::NotFound(_))
    ));
    assert!(matches!(again, Err(Error::NotFound(_))), "{again:?}");
    Ok(())
}

const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";

fn create_a_group(groups: &MemGroups, body: serde_json::Value) -> Result<Group, Error> {
    block_on(create_group(groups, &body, &ResourceDefinition::group()))?
}

#[test]
fn creates_a_group_with_the_id_that_the_store_issues() -> Result<(), Error> {
    let groups = MemGroups::default();

    let group = create_a_group(
        &groups,
        json!({ "schemas": [GROUP], "displayName": "Tour Guides" }),
    )?;

    let id = group
        .id
        .clone()
        .ok_or_else(|| Error::NotFound("no id".into()))?;
    let stored = block_on(get_group(&groups, &id))??;
    assert_eq!(stored.display_name.as_deref(), Some("Tour Guides"));
    Ok(())
}

fn replace_a_group(
    groups: &MemGroups,
    id: &ResourceId,
    body: serde_json::Value,
) -> Result<Group, Error> {
    block_on(replace_group(
        groups,
        id,
        &body,
        &ResourceDefinition::group(),
    ))?
}

#[test]
fn replaces_the_members_of_a_group() -> Result<(), Error> {
    let groups = MemGroups::default();
    let created = create_a_group(
        &groups,
        json!({ "schemas": [GROUP], "displayName": "Tour Guides", "members": [{ "value": "user-1" }] }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    replace_a_group(
        &groups,
        &id,
        json!({ "schemas": [GROUP], "displayName": "Tour Guides", "members": [{ "value": "user-2" }] }),
    )?;

    let stored = block_on(get_group(&groups, &id))??;
    let members: Vec<_> = stored
        .members
        .iter()
        .filter_map(|member| member.value.as_deref())
        .collect();
    assert_eq!(members, ["user-2"]);
    Ok(())
}

#[test]
fn keeps_the_immutable_sub_attributes_of_a_member_that_stays() -> Result<(), Error> {
    let groups = MemGroups::default();
    let created = create_a_group(
        &groups,
        json!({ "displayName": "Tour Guides", "members": [{ "value": "user-1", "type": "User" }] }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;
    let put = |members: serde_json::Value| {
        replace_a_group(
            &groups,
            &id,
            json!({ "displayName": "Tour Guides", "members": members }),
        )
    };

    let changed = put(json!([{ "value": "user-1", "type": "Group" }]));
    let left_out = put(json!([{ "value": "user-1" }, { "value": "user-2", "type": "User" }]))?;

    assert!(matches!(changed, Err(Error::Mutability(_))), "{changed:?}");
    let types: Vec<_> = left_out
        .members
        .iter()
        .map(|member| member.r#type.clone().map(String::from))
        .collect();
    assert_eq!(types, [Some("User".to_owned()), Some("User".to_owned())]);
    Ok(())
}

#[test]
fn deletes_a_group_and_finds_it_no_more() -> Result<(), Error> {
    let groups = MemGroups::default();
    let created = create_a_group(&groups, json!({ "displayName": "Tour Guides" }))?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    block_on(delete_group(&groups, &id))??;
    let again = block_on(delete_group(&groups, &id))?;

    assert!(matches!(
        block_on(get_group(&groups, &id))?,
        Err(Error::NotFound(_))
    ));
    assert!(matches!(again, Err(Error::NotFound(_))), "{again:?}");
    Ok(())
}

fn assert_send<T: Send>(_: &T) {}

// Generic on the stores, as a web server is: only the bounds of the traits
// make the futures Send.
fn assert_futures_are_send<U: ScimUserStore, G: ScimGroupStore>(users: &U, groups: &G) {
    let (body, user, group) = (
        json!({}),
        ResourceDefinition::user(),
        ResourceDefinition::group(),
    );
    let Ok(id) = ResourceId::parse("1") else {
        return;
    };

    assert_send(&create_user(users, &body, &user, &UsernameCaseMapped));
    assert_send(&get_user(users, &id));
    assert_send(&replace_user(users, &id, &body, &user, &UsernameCaseMapped));
    assert_send(&delete_user(users, &id));
    assert_send(&create_group(groups, &body, &group));
    assert_send(&get_group(groups, &id));
    assert_send(&replace_group(groups, &id, &body, &group));
    assert_send(&delete_group(groups, &id));
}

#[test]
fn gives_futures_that_can_move_between_threads() {
    // A web server runs each request on any thread of its pool.
    assert_futures_are_send(&MemUsers::default(), &MemGroups::default());
}

#[test]
fn keeps_an_immutable_sub_attribute_of_a_single_valued_attribute() -> Result<(), Error> {
    let mut schema = crate::Schema::user();
    for attribute in schema
        .attributes
        .iter_mut()
        .filter(|attribute| attribute.name == "name")
    {
        for sub_attribute in &mut attribute.sub_attributes {
            if sub_attribute.name == "givenName" {
                sub_attribute.mutability = crate::Mutability::Immutable;
            }
        }
    }
    let definition = ResourceDefinition::new(
        crate::ResourceType::user(),
        &[schema, crate::Schema::enterprise_user()],
    )?;
    let users = MemUsers::default();
    let created = block_on(create_user(
        &users,
        &json!({ "userName": "bjensen", "name": { "givenName": "Barbara" } }),
        &definition,
        &UsernameCaseMapped,
    ))??;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    let changed = block_on(replace_user(
        &users,
        &id,
        &json!({ "userName": "bjensen", "name": { "givenName": "Babs" } }),
        &definition,
        &UsernameCaseMapped,
    ))?;

    assert!(matches!(changed, Err(Error::Mutability(_))), "{changed:?}");
    Ok(())
}

fn stored_password(users: &MemUsers, id: &ResourceId) -> Result<Option<String>, Error> {
    let user = block_on(get_user(users, id))??;
    Ok(user
        .password
        .map(|password| password.expose_secret().to_owned()))
}

#[test]
fn stores_the_password_that_a_replacement_sends() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    replace(
        &users,
        &id,
        json!({ "userName": "bjensen", "password": "n3wPa$$" }),
    )?;

    assert_eq!(stored_password(&users, &id)?.as_deref(), Some("n3wPa$$"));
    Ok(())
}

#[test]
fn keeps_the_password_that_a_replacement_leaves_out() -> Result<(), Error> {
    // A client never reads the password (RFC 7643 §4.1.1): a GET then a PUT
    // leaves it out.
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    replace(&users, &id, json!({ "userName": "bjensen" }))?;

    assert_eq!(
        stored_password(&users, &id)?.as_deref(),
        Some("t1meMa$heen")
    );
    Ok(())
}

#[test]
fn clears_the_password_that_a_replacement_sets_to_null() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    replace(
        &users,
        &id,
        json!({ "userName": "bjensen", "Password": null }),
    )?;

    assert_eq!(stored_password(&users, &id)?, None);
    Ok(())
}

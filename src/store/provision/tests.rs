use serde_json::json;

use super::*;
use crate::store::{ListQuery, Listed, ScimGroupStore, ScimUserStore};
use crate::testing::{FixedIdUsers, FixedListUsers, MemGroups, MemUsers, RecordingUsers, block_on};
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

fn replace(
    users: &impl ScimUserStore,
    id: &ResourceId,
    body: serde_json::Value,
) -> Result<ScimUser, Error> {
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
    let page = crate::PageQuery::new(None, None, crate::PageSizes::new(20, 100));
    let Ok(query) = ListQuery::new(None, None, None, page, &user, &UsernameCaseMapped) else {
        return;
    };
    assert_send(&list_users(users, &query, &user, &UsernameCaseMapped));
    assert_send(&list_groups(groups, &query, &group));
    let request = crate::PatchRequest {
        operations: Vec::new(),
    };
    assert_send(&patch_user(
        users,
        &id,
        &request,
        &user,
        &UsernameCaseMapped,
    ));
    assert_send(&patch_group(groups, &id, &request, &group));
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
    users.password_of(id)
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

fn list(
    users: &MemUsers,
    filter: Option<&str>,
    sort_by: Option<&str>,
    start_index: i64,
    count: i64,
) -> Result<serde_json::Value, Error> {
    let definition = ResourceDefinition::user();
    let page = crate::PageQuery::new(
        Some(start_index),
        Some(count),
        crate::PageSizes::new(20, 100),
    );
    let query = ListQuery::new(
        filter,
        sort_by,
        None,
        page,
        &definition,
        &UsernameCaseMapped,
    )?;
    let response = block_on(list_users(users, &query, &definition, &UsernameCaseMapped))??;
    serde_json::to_value(response).map_err(|error| Error::Backend(Box::new(error)))
}

#[test]
fn lists_the_users_that_match_in_sorted_pages() -> Result<(), Error> {
    let users = MemUsers::default();
    for user_name in ["bjensen", "jsmith", "alice", "bob jones"] {
        let body = json!({ "userName": user_name, "title": "Guide" });
        // "bob jones" is refused by the key: it is not created.
        let _ = create(&users, body);
    }

    let page = list(&users, Some(r#"title eq "guide""#), Some("userName"), 2, 1)?;

    assert_eq!(page.get("totalResults"), Some(&json!(3)));
    assert_eq!(page.get("startIndex"), Some(&json!(2)));
    let names: Vec<_> = page
        .get("Resources")
        .and_then(serde_json::Value::as_array)
        .map(|users| {
            users
                .iter()
                .filter_map(|user| user.get("userName"))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(names, [&json!("bjensen")]);
    Ok(())
}

fn a_user(user_name: &str) -> Result<ScimUser, Error> {
    Ok(ScimUser::new(UserName::parse(user_name)?))
}

fn list_from(
    listed: Listed<ScimUser>,
    filter: Option<&str>,
    count: i64,
) -> Result<serde_json::Value, Error> {
    let definition = ResourceDefinition::user();
    let page = crate::PageQuery::new(Some(1), Some(count), crate::PageSizes::new(20, 100));
    let query = ListQuery::new(filter, None, None, page, &definition, &UsernameCaseMapped)?;
    let response = block_on(list_users(
        &FixedListUsers(listed),
        &query,
        &definition,
        &UsernameCaseMapped,
    ))??;
    serde_json::to_value(response).map_err(|error| Error::Backend(Box::new(error)))
}

#[test]
fn keeps_the_users_that_the_store_filtered() -> Result<(), Error> {
    let listed = Listed::Filtered(vec![a_user("jsmith")?]);

    let page = list_from(listed, Some(r#"userName eq "bjensen""#), 10)?;

    assert_eq!(page.get("totalResults"), Some(&json!(1)));
    Ok(())
}

#[test]
fn keeps_the_page_that_the_store_gives_and_refuses_an_impossible_one() -> Result<(), Error> {
    let two = vec![a_user("bjensen")?, a_user("jsmith")?];
    let page = |resources: Vec<ScimUser>, total_results, count| {
        list_from(
            Listed::Page {
                resources,
                total_results,
            },
            None,
            count,
        )
    };

    let kept = page(two.clone(), 5, 2)?;
    let whole = page(two.clone(), 2, 2)?;
    let too_many = page(two.clone(), 5, 1);
    let too_few = page(two, 1, 2);

    assert_eq!(kept.get("totalResults"), Some(&json!(5)));
    assert_eq!(kept.get("itemsPerPage"), Some(&json!(2)));
    assert_eq!(whole.get("totalResults"), Some(&json!(2)));
    assert!(matches!(too_many, Err(Error::Backend(_))), "{too_many:?}");
    assert!(matches!(too_few, Err(Error::Backend(_))), "{too_few:?}");
    Ok(())
}

#[test]
fn gives_the_store_the_key_of_the_user_name_that_a_query_looks_for() -> Result<(), Error> {
    let definition = ResourceDefinition::user();
    let page = crate::PageQuery::new(None, None, crate::PageSizes::new(20, 100));
    let query = |filter| {
        ListQuery::new(
            Some(filter),
            None,
            None,
            page,
            &definition,
            &UsernameCaseMapped,
        )
    };

    let found = query(r#"userName eq "BJensen""#)?;
    let other = query(r#"title eq "BJensen""#)?;

    let expected = UsernameCaseMapped.key(&UserName::parse("bjensen")?)?;
    assert_eq!(found.user_name_key(), Some(&expected));
    assert_eq!(other.user_name_key(), None);
    Ok(())
}

#[test]
fn finds_no_user_for_a_user_name_that_the_key_refuses() -> Result<(), Error> {
    let listed = Listed::Filtered(vec![a_user("bjensen")?]);

    let page = list_from(listed, Some(r#"userName eq "b jensen""#), 10)?;

    assert_eq!(page.get("totalResults"), Some(&json!(0)));
    Ok(())
}

#[test]
fn lists_the_groups_that_match_in_sorted_pages() -> Result<(), Error> {
    let groups = MemGroups::default();
    for name in ["Tour Guides", "Accounting", "Guide Leads"] {
        create_a_group(&groups, json!({ "displayName": name }))?;
    }
    let definition = ResourceDefinition::group();
    let page = crate::PageQuery::new(None, None, crate::PageSizes::new(20, 100));
    let query = ListQuery::new(
        Some(r#"displayName co "guide""#),
        Some("displayName"),
        Some("descending"),
        page,
        &definition,
        &UsernameCaseMapped,
    )?;

    let response = block_on(list_groups(&groups, &query, &definition))??;

    let response =
        serde_json::to_value(response).map_err(|error| Error::Backend(Box::new(error)))?;
    let names: Vec<_> = response
        .get("Resources")
        .and_then(serde_json::Value::as_array)
        .map(|groups| {
            groups
                .iter()
                .filter_map(|group| group.get("displayName"))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(names, [&json!("Tour Guides"), &json!("Guide Leads")]);
    Ok(())
}

const PATCH_OP: &str = "urn:ietf:params:scim:api:messages:2.0:PatchOp";

fn patch(
    users: &impl ScimUserStore,
    id: &ResourceId,
    operations: serde_json::Value,
) -> Result<ScimUser, Error> {
    let request =
        crate::PatchRequest::try_from(json!({ "schemas": [PATCH_OP], "Operations": operations }))?;
    block_on(patch_user(
        users,
        id,
        &request,
        &ResourceDefinition::user(),
        &UsernameCaseMapped,
    ))?
}

#[test]
fn patches_the_attributes_of_a_user() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "displayName": "Babs" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    patch(
        &users,
        &id,
        json!([{ "op": "replace", "path": "displayName", "value": "Barbara" }]),
    )?;

    let stored = block_on(get_user(&users, &id))??;
    assert_eq!(stored.display_name.as_deref(), Some("Barbara"));
    Ok(())
}

#[test]
fn keeps_the_password_that_a_patch_does_not_change_and_sets_the_one_it_sends() -> Result<(), Error>
{
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    patch(
        &users,
        &id,
        json!([{ "op": "replace", "path": "displayName", "value": "Babs" }]),
    )?;
    let kept = stored_password(&users, &id)?;
    patch(
        &users,
        &id,
        json!([{ "op": "replace", "path": "password", "value": "n3wPa$$" }]),
    )?;
    let changed = stored_password(&users, &id)?;
    patch(&users, &id, json!([{ "op": "remove", "path": "password" }]))?;
    let removed = stored_password(&users, &id)?;

    assert_eq!(kept.as_deref(), Some("t1meMa$heen"));
    assert_eq!(changed.as_deref(), Some("n3wPa$$"));
    assert_eq!(removed, None);
    Ok(())
}

#[test]
fn patches_the_members_of_a_group() -> Result<(), Error> {
    let groups = MemGroups::default();
    let created = create_a_group(
        &groups,
        json!({ "displayName": "Tour Guides", "members": [{ "value": "user-1" }] }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;
    let request = crate::PatchRequest::try_from(json!({
        "schemas": [PATCH_OP],
        "Operations": [
            { "op": "add", "path": "members", "value": [{ "value": "user-2" }] },
            { "op": "remove", "path": "members[value eq \"user-1\"]" },
        ],
    }))?;

    block_on(patch_group(
        &groups,
        &id,
        &request,
        &ResourceDefinition::group(),
    ))??;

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
fn never_gives_back_to_the_store_the_password_that_it_reads() -> Result<(), Error> {
    // RFC 7643 §4.1.1: a store "SHOULD" hash the password. A password that
    // the store returns can be a hash, which the store must not get again
    // as a new password.
    let users = RecordingUsers::with_password("hash-of-t1meMa$heen")?;
    let id = ResourceId::parse(RecordingUsers::ID)?;

    replace(&users, &id, json!({ "userName": "bjensen" }))?;
    patch(
        &users,
        &id,
        json!([{ "op": "replace", "path": "displayName", "value": "Babs" }]),
    )?;

    let replaced = users.replaced()?;
    assert_eq!(replaced.len(), 2);
    for prepared in replaced {
        assert!(prepared.user.password.is_none());
        assert!(matches!(prepared.password, PasswordChange::Unchanged));
    }
    Ok(())
}

#[test]
fn keeps_the_password_when_a_patch_removes_another_attribute() -> Result<(), Error> {
    let users = MemUsers::default();
    let created = create(
        &users,
        json!({ "userName": "bjensen", "displayName": "Babs", "password": "t1meMa$heen" }),
    )?;
    let id = created.id.ok_or_else(|| Error::NotFound("no id".into()))?;

    patch(
        &users,
        &id,
        json!([{ "op": "remove", "path": "displayName" }]),
    )?;

    assert_eq!(
        stored_password(&users, &id)?.as_deref(),
        Some("t1meMa$heen")
    );
    Ok(())
}

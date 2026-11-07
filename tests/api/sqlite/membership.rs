//! The groups of a user, from the members of the groups.

use scim2_rfc::{Group, MemberRef};

use super::*;

// RFC 7643 §4.1.2: "groups" lists the groups of the user; the service
// provider computes it from the members of the groups.
#[tokio::test]
async fn gives_a_user_the_groups_that_list_it() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    let groups = SqliteGroups::new(pool);
    let user = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let user_id = user.id.ok_or("the user has no id")?;
    let mut guides = Group::new("Tour Guides");
    guides.members = vec![MemberRef::new(user_id.as_str())];
    groups.create(guides).await?;
    groups.create(Group::new("Admins")).await?;

    let read = users.get(&user_id).await?.ok_or("the user is not found")?;

    assert_eq!(
        json_of(&read.groups)?,
        serde_json::json!([
            { "value": "group-1", "display": "Tour Guides", "type": "direct" },
        ])
    );
    Ok(())
}

// A store with a user, "user-1", and the groups that list it.
async fn a_user_in(groups_of_members: &[&[&str]]) -> Result<(SqliteUsers, SqliteGroups), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    let groups = SqliteGroups::new(pool);
    users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    for (index, members) in groups_of_members.iter().enumerate() {
        let mut group = Group::new(&format!("Group {}", index + 1));
        group.members = members.iter().map(|value| MemberRef::new(value)).collect();
        groups.create(group).await?;
    }
    Ok((users, groups))
}

fn group_values(user: &ScimUser) -> Vec<&str> {
    user.groups
        .iter()
        .filter_map(|membership| membership.value.as_deref())
        .collect()
}

#[tokio::test]
async fn gives_a_group_once_when_it_lists_the_user_twice() -> Result<(), Failure> {
    let (users, _groups) = a_user_in(&[&["user-1", "user-1"], &["user-1"]]).await?;

    let read = users
        .get(&scim2_rfc::ResourceId::parse("user-1")?)
        .await?
        .ok_or("the user is not found")?;

    assert_eq!(group_values(&read), ["group-1", "group-2"]);
    Ok(())
}

// RFC 7643 §2.3.7: a service provider "MAY choose to enforce referential
// integrity". The store removes a deleted user from its groups.
#[tokio::test]
async fn removes_a_deleted_user_from_its_groups() -> Result<(), Failure> {
    let (users, groups) = a_user_in(&[&["user-1", "user-9"]]).await?;

    users
        .delete(&scim2_rfc::ResourceId::parse("user-1")?)
        .await?;

    let group = groups
        .get(&scim2_rfc::ResourceId::parse("group-1")?)
        .await?
        .ok_or("the group is not found")?;
    let values: Vec<_> = group
        .members
        .iter()
        .filter_map(|member| member.value.as_deref())
        .collect();
    assert_eq!(values, ["user-9"]);
    Ok(())
}

#[tokio::test]
async fn gives_the_listed_users_their_groups() -> Result<(), Failure> {
    let (users, _groups) = a_user_in(&[&["user-1"], &["user-9"], &["user-1"]]).await?;
    let sizes = scim2_rfc::PageSizes::new(100, 1000);
    let query = |filter, sort_by, count| {
        scim2_rfc::ListQuery::new(
            filter,
            sort_by,
            None,
            scim2_rfc::PageQuery::new(None, count, sizes),
            &ResourceDefinition::user(),
            &NfcLowercase,
        )
    };

    for query in [
        query(Some(r#"userName eq "bjensen""#), None, None)?,
        query(None, None, Some(10))?,
        query(None, Some("userName"), None)?,
    ] {
        let listed = users.list(&query).await?;

        let (scim2_rfc::Listed::All(found)
        | scim2_rfc::Listed::Filtered(found)
        | scim2_rfc::Listed::Page {
            resources: found, ..
        }) = listed;
        let [user] = found.as_slice() else {
            return Err(format!("not one user: {found:?}").into());
        };
        assert_eq!(group_values(user), ["group-1", "group-3"]);
    }
    Ok(())
}

// RFC 7644 §3.5.1: a PUT returns "the entire resource", with the
// attributes that the service provider manages.
#[tokio::test]
async fn gives_a_replaced_user_its_groups() -> Result<(), Failure> {
    let (users, _groups) = a_user_in(&[&["user-1"]]).await?;

    let replaced = users
        .replace(
            &scim2_rfc::ResourceId::parse("user-1")?,
            a_prepared_user(serde_json::json!({ "userName": "bjensen", "title": "Guide" }))?,
        )
        .await?;

    assert_eq!(group_values(&replaced), ["group-1"]);
    Ok(())
}

// RFC 7643 §3.1: "lastModified" is "the most recent DateTime that the
// details of this resource were updated". A group that loses a member
// changes.
#[tokio::test]
async fn dates_the_change_of_a_group_that_loses_a_deleted_user() -> Result<(), Failure> {
    let (users, groups) = a_user_in(&[&["user-1"], &["user-9"]]).await?;
    let group_ids = [
        scim2_rfc::ResourceId::parse("group-1")?,
        scim2_rfc::ResourceId::parse("group-2")?,
    ];
    let mut before = Vec::new();
    for id in &group_ids {
        before.push(groups.get(id).await?.ok_or("the group is not found")?.meta);
    }

    users
        .delete(&scim2_rfc::ResourceId::parse("user-1")?)
        .await?;

    let mut after = Vec::new();
    for id in &group_ids {
        after.push(groups.get(id).await?.ok_or("the group is not found")?.meta);
    }
    let [Some(left_before), Some(kept_before)] = before.as_slice() else {
        return Err("a group has no meta".into());
    };
    let [Some(left_after), Some(kept_after)] = after.as_slice() else {
        return Err("a group has no meta".into());
    };
    assert!(
        timestamp(left_after.last_modified.clone())?
            > timestamp(left_before.last_modified.clone())?
    );
    assert_eq!(kept_after, kept_before);
    Ok(())
}

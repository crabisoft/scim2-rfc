//! The store of the groups.

use scim2_rfc::{Group, MemberRef};

use super::*;

fn a_group(display_name: &str, members: &[&str]) -> Group {
    let mut group = Group::new(display_name);
    group.members = members.iter().map(|value| MemberRef::new(value)).collect();
    group
}

fn member_values(group: &Group) -> Vec<&str> {
    group
        .members
        .iter()
        .filter_map(|member| member.value.as_deref())
        .collect()
}

#[tokio::test]
async fn gives_back_a_created_group_with_its_members_in_order() -> Result<(), Failure> {
    let groups = groups().await?;

    let created = groups
        .create(a_group("Tour Guides", &["user-2", "user-1", "user-3"]))
        .await?;
    let id = created.id.clone().ok_or("the created group has no id")?;
    let read = groups.get(&id).await?.ok_or("the group is not found")?;

    assert_eq!(json_of(&read)?, json_of(&created)?);
    assert_eq!(read.display_name.as_deref(), Some("Tour Guides"));
    assert_eq!(member_values(&read), ["user-2", "user-1", "user-3"]);
    let meta = read.meta.ok_or("the group has no meta")?;
    timestamp(meta.created.clone())?;
    assert_eq!(meta.last_modified, meta.created);
    Ok(())
}

#[tokio::test]
async fn replaces_a_group_and_its_members() -> Result<(), Failure> {
    let groups = groups().await?;
    let created = groups
        .create(a_group("Tour Guides", &["user-1", "user-2"]))
        .await?;
    let id = created.id.clone().ok_or("the created group has no id")?;

    let replaced = groups.replace(&id, a_group("Guides", &["user-3"])).await?;
    let read = groups.get(&id).await?.ok_or("the group is not found")?;

    assert_eq!(json_of(&read)?, json_of(&replaced)?);
    assert_eq!(read.id, Some(id));
    assert_eq!(read.display_name.as_deref(), Some("Guides"));
    assert_eq!(member_values(&read), ["user-3"]);
    let created_meta = created.meta.ok_or("the created group has no meta")?;
    let read_meta = read.meta.ok_or("the read group has no meta")?;
    assert_eq!(read_meta.created, created_meta.created);
    assert!(timestamp(read_meta.last_modified)? > timestamp(created_meta.last_modified)?);
    Ok(())
}

#[tokio::test]
async fn refuses_to_replace_or_delete_an_unknown_group() -> Result<(), Failure> {
    let groups = groups().await?;

    for id in ["group-9", "user-1"] {
        let id = scim2_rfc::ResourceId::parse(id)?;
        let replaced = groups.replace(&id, a_group("Guides", &[])).await;
        let deleted = groups.delete(&id).await;

        assert!(
            matches!(replaced, Err(Error::NotFound(_))),
            "{id:?}: {replaced:?}"
        );
        assert!(
            matches!(deleted, Err(Error::NotFound(_))),
            "{id:?}: {deleted:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn deletes_a_group_and_its_members() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let groups = SqliteGroups::new(pool.clone());
    let created = groups
        .create(a_group("Tour Guides", &["user-1", "user-2"]))
        .await?;
    let id = created.id.ok_or("the created group has no id")?;

    groups.delete(&id).await?;

    assert!(groups.get(&id).await?.is_none());
    let (members,): (i64,) = sqlx::query_as("SELECT count(*) FROM members")
        .fetch_one(&pool)
        .await?;
    assert_eq!(members, 0);
    Ok(())
}

// The crate filters, sorts and pages the groups.
#[tokio::test]
async fn gives_all_the_groups_with_their_members() -> Result<(), Failure> {
    let groups = groups().await?;
    groups.create(a_group("Tour Guides", &["user-1"])).await?;
    groups
        .create(a_group("Admins", &["user-2", "user-1"]))
        .await?;
    let query = scim2_rfc::ListQuery::new(
        None,
        None,
        None,
        scim2_rfc::PageQuery::new(None, None, scim2_rfc::PageSizes::new(100, 1000)),
        &ResourceDefinition::group(),
        &NfcLowercase,
    )?;

    let listed = groups.list(&query).await?;

    let scim2_rfc::Listed::All(all) = listed else {
        return Err(format!("not all: {listed:?}").into());
    };
    let names: Vec<_> = all
        .iter()
        .map(|group| group.display_name.as_deref())
        .collect();
    assert_eq!(names, [Some("Tour Guides"), Some("Admins")]);
    let members: Vec<_> = all.iter().map(member_values).collect();
    assert_eq!(members, [vec!["user-1"], vec!["user-2", "user-1"]]);
    Ok(())
}

//! The store of the users.

use super::*;

#[tokio::test]
async fn gives_back_a_created_user() -> Result<(), Failure> {
    let users = users().await?;

    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let id = created.id.clone().ok_or("the created user has no id")?;
    let read = users.get(&id).await?.ok_or("the user is not found")?;

    assert_eq!(json_of(&read)?, json_of(&created)?);
    assert_eq!(
        read.user_name.map(|name| name.as_str().to_owned()),
        Some("bjensen".into())
    );
    Ok(())
}

// RFC 7643 §3.1: "created" and "lastModified" are DateTime values; at the
// creation, the resource has no later change.
#[tokio::test]
async fn dates_a_created_user() -> Result<(), Failure> {
    let users = users().await?;

    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;

    let meta = created.meta.ok_or("the created user has no meta")?;
    let date = meta
        .created
        .ok_or("the created user has no creation date")?;
    date.parse::<jiff::Timestamp>()?;
    assert_eq!(meta.last_modified, Some(date));
    Ok(())
}

#[tokio::test]
async fn refuses_a_second_user_with_the_same_user_name_key() -> Result<(), Failure> {
    let users = users().await?;
    let first = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;

    let second = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "BJensen" }),
        )?)
        .await;

    assert!(
        matches!(second, Err(Error::UniquenessConflict(_))),
        "{second:?}"
    );
    let first_id = first.id.ok_or("the first user has no id")?;
    let next_id = scim2_rfc::ResourceId::parse("user-2")?;
    assert!(users.get(&next_id).await?.is_none());
    assert!(users.get(&first_id).await?.is_some());
    Ok(())
}

// RFC 7644 §3.5.1: the service provider keeps the attributes that it
// manages, such as "id" and "meta.created".
#[tokio::test]
async fn replaces_a_user_and_keeps_its_id_and_creation_date() -> Result<(), Failure> {
    let users = users().await?;
    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let id = created.id.clone().ok_or("the created user has no id")?;

    let replaced = users
        .replace(
            &id,
            a_prepared_user(serde_json::json!({ "userName": "babs", "title": "Tour Guide" }))?,
        )
        .await?;
    let read = users.get(&id).await?.ok_or("the user is not found")?;

    assert_eq!(json_of(&read)?, json_of(&replaced)?);
    assert_eq!(read.id, Some(id));
    assert_eq!(read.title.as_deref(), Some("Tour Guide"));
    let created_meta = created.meta.ok_or("the created user has no meta")?;
    let read_meta = read.meta.ok_or("the read user has no meta")?;
    assert_eq!(read_meta.created, created_meta.created);
    assert!(timestamp(read_meta.last_modified)? > timestamp(created_meta.last_modified)?);
    Ok(())
}

#[tokio::test]
async fn refuses_to_replace_an_unknown_user() -> Result<(), Failure> {
    let users = users().await?;

    for id in ["user-9", "group-1"] {
        let replaced = users
            .replace(
                &scim2_rfc::ResourceId::parse(id)?,
                a_prepared_user(serde_json::json!({ "userName": "bjensen" }))?,
            )
            .await;

        assert!(
            matches!(replaced, Err(Error::NotFound(_))),
            "{id}: {replaced:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn refuses_to_give_a_user_the_user_name_key_of_another() -> Result<(), Failure> {
    let users = users().await?;
    users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let other = users
        .create(a_prepared_user(serde_json::json!({ "userName": "babs" }))?)
        .await?;
    let other_id = other.id.clone().ok_or("the other user has no id")?;

    let replaced = users
        .replace(
            &other_id,
            a_prepared_user(serde_json::json!({ "userName": "BJENSEN" }))?,
        )
        .await;

    assert!(
        matches!(replaced, Err(Error::UniquenessConflict(_))),
        "{replaced:?}"
    );
    let read = users
        .get(&other_id)
        .await?
        .ok_or("the other user is not found")?;
    assert_eq!(json_of(&read)?, json_of(&other)?);
    Ok(())
}

#[tokio::test]
async fn deletes_a_user() -> Result<(), Failure> {
    let users = users().await?;
    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let id = created.id.ok_or("the created user has no id")?;

    users.delete(&id).await?;

    assert!(users.get(&id).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn refuses_to_delete_an_unknown_user() -> Result<(), Failure> {
    let users = users().await?;

    for id in ["user-9", "group-1"] {
        let deleted = users.delete(&scim2_rfc::ResourceId::parse(id)?).await;

        assert!(
            matches!(deleted, Err(Error::NotFound(_))),
            "{id}: {deleted:?}"
        );
    }
    Ok(())
}

// RFC 7643 §3.1: an id is "non-reassignable".
#[tokio::test]
async fn never_gives_the_id_of_a_deleted_user_again() -> Result<(), Failure> {
    let users = users().await?;
    let deleted = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await?;
    let deleted_id = deleted.id.ok_or("the deleted user has no id")?;
    users.delete(&deleted_id).await?;

    let created = users
        .create(a_prepared_user(serde_json::json!({ "userName": "babs" }))?)
        .await?;

    assert_ne!(created.id, Some(deleted_id));
    Ok(())
}

async fn stored_hash(pool: &sqlx::SqlitePool, id: &str) -> Result<Option<String>, Failure> {
    let number: i64 = id.strip_prefix("user-").ok_or("not a user id")?.parse()?;
    let (hash,): (Option<String>,) =
        sqlx::query_as("SELECT password_hash FROM users WHERE number = ?")
            .bind(number)
            .fetch_one(pool)
            .await?;
    Ok(hash)
}

// Returns whether a hash that the store keeps is the Argon2 hash of a
// password, and not the password itself.
fn is_hash_of(hash: &str, password: &str) -> bool {
    use argon2::PasswordVerifier;
    hash != password
        && argon2::PasswordHash::new(hash).is_ok_and(|parsed| {
            argon2::Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
}

// RFC 7643 §4.1.1: the password "SHOULD be hashed".
#[tokio::test]
async fn keeps_a_hash_of_the_password() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());

    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
        )?)
        .await?;

    let id = created.id.ok_or("the created user has no id")?;
    let hash = stored_hash(&pool, id.as_str()).await?;
    assert!(hash.is_some_and(|hash| is_hash_of(&hash, "t1meMa$heen")));
    Ok(())
}

// Creates a user with a password, then replaces it with a body, and returns
// the hash that the store keeps.
async fn hash_after_replace(body: serde_json::Value) -> Result<Option<String>, Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen", "password": "t1meMa$heen" }),
        )?)
        .await?;
    let id = created.id.ok_or("the created user has no id")?;

    users.replace(&id, a_prepared_user(body)?).await?;

    stored_hash(&pool, id.as_str()).await
}

#[tokio::test]
async fn replaces_the_hash_of_a_new_password() -> Result<(), Failure> {
    let hash =
        hash_after_replace(serde_json::json!({ "userName": "bjensen", "password": "n3wPa$$" }))
            .await?;

    assert!(hash.is_some_and(|hash| is_hash_of(&hash, "n3wPa$$")));
    Ok(())
}

// RFC 7643 §4.1.1: a client never reads the password, so a body that
// leaves it out keeps it.
#[tokio::test]
async fn keeps_the_password_of_a_body_without_one() -> Result<(), Failure> {
    let hash = hash_after_replace(serde_json::json!({ "userName": "bjensen" })).await?;

    assert!(hash.is_some_and(|hash| is_hash_of(&hash, "t1meMa$heen")));
    Ok(())
}

#[tokio::test]
async fn removes_the_password_of_a_body_with_a_null_one() -> Result<(), Failure> {
    let hash =
        hash_after_replace(serde_json::json!({ "userName": "bjensen", "password": null })).await?;

    assert_eq!(hash, None);
    Ok(())
}

fn a_query(
    filter: Option<&str>,
    sort_by: Option<&str>,
    start_index: Option<i64>,
    count: Option<i64>,
) -> Result<scim2_rfc::ListQuery, Error> {
    let page = scim2_rfc::PageQuery::new(start_index, count, scim2_rfc::PageSizes::new(100, 1000));
    scim2_rfc::ListQuery::new(
        filter,
        sort_by,
        None,
        page,
        &ResourceDefinition::user(),
        &NfcLowercase,
    )
}

async fn users_named(names: &[&str]) -> Result<SqliteUsers, Failure> {
    let users = users().await?;
    for name in names {
        users
            .create(a_prepared_user(serde_json::json!({ "userName": name }))?)
            .await?;
    }
    Ok(users)
}

fn user_names(users: &[ScimUser]) -> Vec<&str> {
    users
        .iter()
        .filter_map(|user| user.user_name.as_ref())
        .map(|name| name.as_str())
        .collect()
}

#[tokio::test]
async fn finds_a_user_by_the_key_of_its_user_name() -> Result<(), Failure> {
    let users = users_named(&["bjensen", "babs"]).await?;

    let listed = users
        .list(&a_query(
            Some(r#"userName eq "BJENSEN""#),
            None,
            None,
            None,
        )?)
        .await?;

    let scim2_rfc::Listed::Filtered(found) = listed else {
        return Err(format!("not filtered: {listed:?}").into());
    };
    assert_eq!(user_names(&found), ["bjensen"]);
    Ok(())
}

// Without a filter or a sort, the database gives the page, in the order of
// creation, with the number of users.
#[tokio::test]
async fn gives_a_page_of_the_users() -> Result<(), Failure> {
    let users = users_named(&["bjensen", "babs", "jsmith", "mpepper"]).await?;

    let listed = users.list(&a_query(None, None, Some(2), Some(2))?).await?;

    let scim2_rfc::Listed::Page {
        resources,
        total_results,
    } = listed
    else {
        return Err(format!("not a page: {listed:?}").into());
    };
    assert_eq!(user_names(&resources), ["babs", "jsmith"]);
    assert_eq!(total_results, 4);
    Ok(())
}

#[tokio::test]
async fn gives_a_short_last_page() -> Result<(), Failure> {
    let users = users_named(&["bjensen", "babs", "jsmith"]).await?;

    let listed = users.list(&a_query(None, None, Some(3), Some(2))?).await?;

    let scim2_rfc::Listed::Page {
        resources,
        total_results,
    } = listed
    else {
        return Err(format!("not a page: {listed:?}").into());
    };
    assert_eq!(user_names(&resources), ["jsmith"]);
    assert_eq!(total_results, 3);
    Ok(())
}

// The crate filters and sorts the users that the store does not.
#[tokio::test]
async fn gives_all_the_users_for_another_filter_or_a_sort() -> Result<(), Failure> {
    let users = users_named(&["bjensen", "babs"]).await?;

    for query in [
        a_query(Some(r#"userName sw "b""#), None, None, None)?,
        a_query(None, Some("userName"), None, None)?,
    ] {
        let listed = users.list(&query).await?;

        let scim2_rfc::Listed::All(all) = listed else {
            return Err(format!("not all: {listed:?}").into());
        };
        assert_eq!(user_names(&all), ["bjensen", "babs"]);
    }
    Ok(())
}

// A row that does not hold a user gives an error, never a default user.
#[tokio::test]
async fn refuses_a_row_that_does_not_hold_a_user() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    sqlx::query(
        "INSERT INTO users (user_name_key, created, last_modified, resource) \
         VALUES ('bjensen', '2026-12-02T10:00:00Z', '2026-12-02T10:00:00Z', 'not json')",
    )
    .execute(&pool)
    .await?;

    let read = users.get(&scim2_rfc::ResourceId::parse("user-1")?).await;

    assert!(matches!(read, Err(Error::Backend(_))), "{read:?}");
    Ok(())
}

#[tokio::test]
async fn gives_a_backend_error_when_the_database_fails() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    pool.close().await;

    let read = users.get(&scim2_rfc::ResourceId::parse("user-1")?).await;

    assert!(matches!(read, Err(Error::Backend(_))), "{read:?}");
    Ok(())
}

// Only the unique index gives a conflict: another error of the database
// is a backend error.
#[tokio::test]
async fn gives_a_backend_error_for_another_database_error_on_a_write() -> Result<(), Failure> {
    let pool = open_in_memory().await?;
    let users = SqliteUsers::new(pool.clone());
    sqlx::query("DROP TABLE users").execute(&pool).await?;

    let created = users
        .create(a_prepared_user(
            serde_json::json!({ "userName": "bjensen" }),
        )?)
        .await;

    assert!(matches!(created, Err(Error::Backend(_))), "{created:?}");
    Ok(())
}

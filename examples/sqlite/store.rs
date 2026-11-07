//! Stores of users and groups in a SQLite database.

use std::collections::HashMap;

use argon2::{Argon2, PasswordHasher};
use scim2_rfc::{
    Error, Group, GroupMembership, GroupMembershipType, ListQuery, Listed, Meta, Password,
    PasswordChange, PreparedUser, ResourceId, ScimGroupStore, ScimUser, ScimUserStore, UserNameKey,
};
use sqlx::sqlite::{SqlitePoolOptions, SqliteRow};
use sqlx::{FromRow, Row, SqlitePool};

// AUTOINCREMENT never gives a number twice, even after a delete: an id is
// "non-reassignable" (RFC 7643 §3.1).
const SCHEMA: &str = "
CREATE TABLE users (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    user_name_key TEXT NOT NULL UNIQUE,
    password_hash TEXT,
    created TEXT NOT NULL,
    last_modified TEXT NOT NULL,
    resource TEXT NOT NULL
);

CREATE TABLE groups (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    created TEXT NOT NULL,
    last_modified TEXT NOT NULL,
    resource TEXT NOT NULL
);

-- One row for each member of a group, in the order of the group.
CREATE TABLE members (
    group_number INTEGER NOT NULL REFERENCES groups (number) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    -- The id of the member, which gives the groups of a user.
    value TEXT,
    resource TEXT NOT NULL,
    PRIMARY KEY (group_number, position)
);
CREATE INDEX members_by_value ON members (value);
";

/// Opens a database in memory and creates its tables.
pub(crate) async fn open_in_memory() -> Result<SqlitePool, sqlx::Error> {
    // Each connection to "sqlite::memory:" opens its own database: the pool
    // keeps one connection, for the life of the pool.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .min_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await?;
    sqlx::raw_sql(SCHEMA).execute(&pool).await?;
    Ok(pool)
}

fn backend(error: sqlx::Error) -> Error {
    Error::Backend(error.into())
}

// The unique index on the comparison key keeps the user names unique.
fn user_name_taken(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(database) if database.is_unique_violation() => {
            Error::UniquenessConflict("userName".into())
        }
        _ => backend(error),
    }
}

/// The users, in a SQLite database. A clone shares the database.
#[derive(Clone)]
pub(crate) struct SqliteUsers {
    pool: SqlitePool,
}

impl SqliteUsers {
    pub(crate) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

// The id of a user is "user-" and the number of its row.
fn user_id(number: i64) -> Result<ResourceId, Error> {
    ResourceId::parse(&format!("user-{number}"))
}

fn user_number(id: &ResourceId) -> Option<i64> {
    id.as_str().strip_prefix("user-")?.parse().ok()
}

// RFC 7643 §4.1.1: the password "SHOULD be hashed". Argon2 is slow on
// purpose, so it runs on a thread that may block.
async fn hash(password: Password) -> Result<String, Error> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.expose().as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|error| Error::Backend(error.to_string().into()))
    })
    .await
    .map_err(|error| Error::Backend(error.into()))?
}

// A user as the table keeps it.
struct UserRow {
    number: i64,
    created: String,
    last_modified: String,
    resource: String,
}

impl FromRow<'_, SqliteRow> for UserRow {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            number: row.try_get("number")?,
            created: row.try_get("created")?,
            last_modified: row.try_get("last_modified")?,
            resource: row.try_get("resource")?,
        })
    }
}

impl TryFrom<UserRow> for ScimUser {
    type Error = Error;

    fn try_from(row: UserRow) -> Result<Self, Error> {
        let mut user: ScimUser =
            serde_json::from_str(&row.resource).map_err(|error| Error::Backend(error.into()))?;
        user.id = Some(user_id(row.number)?);
        let mut meta = Meta::default();
        meta.created = Some(row.created);
        meta.last_modified = Some(row.last_modified);
        user.meta = Some(meta);
        Ok(user)
    }
}

// Reads the users of rows, with their groups. RFC 7643 §4.1.2: the groups
// of a user come from the members of the groups. The store keeps no nested
// groups: each membership is direct.
async fn users_of(
    connection: &mut sqlx::SqliteConnection,
    rows: Vec<UserRow>,
) -> Result<Vec<ScimUser>, Error> {
    let mut users: Vec<ScimUser> = rows
        .into_iter()
        .map(ScimUser::try_from)
        .collect::<Result<_, _>>()?;
    let ids: Vec<&str> = users
        .iter()
        .filter_map(|user| user.id.as_ref())
        .map(ResourceId::as_str)
        .collect();
    let ids = serde_json::to_string(&ids).map_err(|error| Error::Backend(error.into()))?;
    // One statement reads the groups of every user: json_each gives the ids
    // of the JSON array.
    let memberships: Vec<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT DISTINCT members.value, groups.number, \
         json_extract(groups.resource, '$.displayName') \
         FROM members JOIN groups ON groups.number = members.group_number \
         WHERE members.value IN (SELECT value FROM json_each(?)) \
         ORDER BY groups.number",
    )
    .bind(ids)
    .fetch_all(connection)
    .await
    .map_err(backend)?;
    let mut groups_by_user: HashMap<String, Vec<GroupMembership>> = HashMap::new();
    for (user_id, number, display) in memberships {
        let mut membership = GroupMembership::default();
        membership.value = Some(group_id(number)?.as_str().to_owned());
        membership.display = display;
        membership.r#type = Some(GroupMembershipType::Direct);
        groups_by_user.entry(user_id).or_default().push(membership);
    }
    for user in &mut users {
        let id = user.id.as_ref().map(ResourceId::as_str);
        user.groups = id
            .and_then(|id| groups_by_user.remove(id))
            .unwrap_or_default();
    }
    Ok(users)
}

impl SqliteUsers {
    // The page of a query without a filter or a sort, in the order of
    // creation. A transaction gives the page and the count from the same
    // state of the table.
    async fn page(&self, query: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let page = query.page();
        // An offset beyond the largest SQLite integer gives an empty page,
        // as the largest integer does.
        let offset = i64::try_from(page.zero_based_offset()).unwrap_or(i64::MAX);
        let count = i64::try_from(page.count()).unwrap_or(i64::MAX);
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let rows: Vec<UserRow> = sqlx::query_as(
            "SELECT number, created, last_modified, resource FROM users \
             ORDER BY number LIMIT ? OFFSET ?",
        )
        .bind(count)
        .bind(offset)
        .fetch_all(&mut *transaction)
        .await
        .map_err(backend)?;
        let (total,): (i64,) = sqlx::query_as("SELECT count(*) FROM users")
            .fetch_one(&mut *transaction)
            .await
            .map_err(backend)?;
        let resources = users_of(&mut transaction, rows).await?;
        transaction.commit().await.map_err(backend)?;
        Ok(Listed::Page {
            resources,
            total_results: u64::try_from(total).map_err(|error| Error::Backend(error.into()))?,
        })
    }
}

impl ScimUserStore for SqliteUsers {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let Some(number) = user_number(id) else {
            return Ok(None);
        };
        // A transaction reads the user and its groups from the same state.
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let row: Option<UserRow> = sqlx::query_as(
            "SELECT number, created, last_modified, resource FROM users WHERE number = ?",
        )
        .bind(number)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(backend)?;
        let users = users_of(&mut transaction, row.into_iter().collect()).await?;
        transaction.commit().await.map_err(backend)?;
        Ok(users.into_iter().next())
    }

    async fn list(&self, query: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        if query.user_name_key().is_none() && query.filter().is_none() && query.sort().is_none() {
            return self.page(query).await;
        }
        // A transaction reads the users and their groups from the same state.
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        // A NULL key selects every user.
        let rows: Vec<UserRow> = sqlx::query_as(
            "SELECT number, created, last_modified, resource FROM users \
             WHERE ?1 IS NULL OR user_name_key = ?1 ORDER BY number",
        )
        .bind(query.user_name_key().map(UserNameKey::as_str))
        .fetch_all(&mut *transaction)
        .await
        .map_err(backend)?;
        let users = users_of(&mut transaction, rows).await?;
        transaction.commit().await.map_err(backend)?;
        Ok(match query.user_name_key() {
            Some(_) => Listed::Filtered(users),
            None => Listed::All(users),
        })
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let resource =
            serde_json::to_string(&prepared.user).map_err(|error| Error::Backend(error.into()))?;
        let password_hash = match prepared.password {
            PasswordChange::Set(password) => Some(hash(password).await?),
            PasswordChange::Unchanged | PasswordChange::Removed => None,
        };
        let now = jiff::Timestamp::now().to_string();
        let row: UserRow = sqlx::query_as(
            "INSERT INTO users (user_name_key, password_hash, created, last_modified, resource) \
             VALUES (?, ?, ?, ?, ?) RETURNING number, created, last_modified, resource",
        )
        .bind(prepared.user_name_key.as_str())
        .bind(password_hash)
        .bind(&now)
        .bind(&now)
        .bind(&resource)
        .fetch_one(&self.pool)
        .await
        .map_err(user_name_taken)?;
        ScimUser::try_from(row)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let not_found = || Error::NotFound(id.as_str().to_owned());
        let number = user_number(id).ok_or_else(not_found)?;
        let resource =
            serde_json::to_string(&prepared.user).map_err(|error| Error::Backend(error.into()))?;
        // A request that leaves the password out keeps it.
        let (changes_password, password_hash) = match prepared.password {
            PasswordChange::Set(password) => (true, Some(hash(password).await?)),
            PasswordChange::Removed => (true, None),
            PasswordChange::Unchanged => (false, None),
        };
        let now = jiff::Timestamp::now().to_string();
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let row: Option<UserRow> = sqlx::query_as(
            "UPDATE users SET user_name_key = ?, \
             password_hash = CASE WHEN ? THEN ? ELSE password_hash END, \
             last_modified = ?, resource = ? \
             WHERE number = ? RETURNING number, created, last_modified, resource",
        )
        .bind(prepared.user_name_key.as_str())
        .bind(changes_password)
        .bind(password_hash)
        .bind(&now)
        .bind(&resource)
        .bind(number)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(user_name_taken)?;
        let row = row.ok_or_else(not_found)?;
        let users = users_of(&mut transaction, vec![row]).await?;
        transaction.commit().await.map_err(backend)?;
        users.into_iter().next().ok_or_else(not_found)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let deleted = sqlx::query("DELETE FROM users WHERE number = ?")
            .bind(user_number(id))
            .execute(&mut *transaction)
            .await
            .map_err(backend)?;
        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        // RFC 7643 §2.3.7: a service provider "MAY choose to enforce
        // referential integrity". The store removes the user from its groups,
        // which change (RFC 7643 §3.1, "lastModified").
        sqlx::query(
            "UPDATE groups SET last_modified = ? \
             WHERE number IN (SELECT group_number FROM members WHERE value = ?)",
        )
        .bind(jiff::Timestamp::now().to_string())
        .bind(id.as_str())
        .execute(&mut *transaction)
        .await
        .map_err(backend)?;
        sqlx::query("DELETE FROM members WHERE value = ?")
            .bind(id.as_str())
            .execute(&mut *transaction)
            .await
            .map_err(backend)?;
        transaction.commit().await.map_err(backend)?;
        Ok(())
    }
}

// The id of a group is "group-" and the number of its row.
fn group_id(number: i64) -> Result<ResourceId, Error> {
    ResourceId::parse(&format!("group-{number}"))
}

fn group_number(id: &ResourceId) -> Option<i64> {
    id.as_str().strip_prefix("group-")?.parse().ok()
}

// A group as the table keeps it, without its members.
struct GroupRow {
    number: i64,
    created: String,
    last_modified: String,
    resource: String,
}

impl FromRow<'_, SqliteRow> for GroupRow {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            number: row.try_get("number")?,
            created: row.try_get("created")?,
            last_modified: row.try_get("last_modified")?,
            resource: row.try_get("resource")?,
        })
    }
}

// Reads a group from its row and the rows of its members, in order.
fn read_group(row: GroupRow, members: Vec<(String,)>) -> Result<Group, Error> {
    let invalid = |error: serde_json::Error| Error::Backend(error.into());
    let mut group: Group = serde_json::from_str(&row.resource).map_err(invalid)?;
    group.id = Some(group_id(row.number)?);
    group.members = members
        .iter()
        .map(|(member,)| serde_json::from_str(member).map_err(invalid))
        .collect::<Result<_, _>>()?;
    let mut meta = Meta::default();
    meta.created = Some(row.created);
    meta.last_modified = Some(row.last_modified);
    group.meta = Some(meta);
    Ok(group)
}

// The members of a group, in order.
async fn members_of(
    connection: &mut sqlx::SqliteConnection,
    number: i64,
) -> Result<Vec<(String,)>, Error> {
    sqlx::query_as("SELECT resource FROM members WHERE group_number = ? ORDER BY position")
        .bind(number)
        .fetch_all(connection)
        .await
        .map_err(backend)
}

// Writes the members of a group, from a JSON array, in one statement:
// json_each gives the members of the array with their positions.
async fn write_members(
    connection: &mut sqlx::SqliteConnection,
    number: i64,
    members: &str,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO members (group_number, position, value, resource) \
         SELECT ?, key, json_extract(value, '$.value'), value FROM json_each(?)",
    )
    .bind(number)
    .bind(members)
    .execute(connection)
    .await
    .map_err(backend)?;
    Ok(())
}

/// The groups, in a SQLite database. A clone shares the database.
#[derive(Clone)]
pub(crate) struct SqliteGroups {
    pool: SqlitePool,
}

impl SqliteGroups {
    pub(crate) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ScimGroupStore for SqliteGroups {
    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let Some(number) = group_number(id) else {
            return Ok(None);
        };
        // A transaction reads the group and its members from the same state.
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let row: Option<GroupRow> = sqlx::query_as(
            "SELECT number, created, last_modified, resource FROM groups WHERE number = ?",
        )
        .bind(number)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(backend)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let members = members_of(&mut transaction, number).await?;
        transaction.commit().await.map_err(backend)?;
        read_group(row, members).map(Some)
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let rows: Vec<GroupRow> = sqlx::query_as(
            "SELECT number, created, last_modified, resource FROM groups ORDER BY number",
        )
        .fetch_all(&mut *transaction)
        .await
        .map_err(backend)?;
        let members: Vec<(i64, String)> = sqlx::query_as(
            "SELECT group_number, resource FROM members ORDER BY group_number, position",
        )
        .fetch_all(&mut *transaction)
        .await
        .map_err(backend)?;
        transaction.commit().await.map_err(backend)?;
        let mut members_by_group: HashMap<i64, Vec<(String,)>> = HashMap::new();
        for (number, member) in members {
            members_by_group.entry(number).or_default().push((member,));
        }
        let groups = rows
            .into_iter()
            .map(|row| {
                let members = members_by_group.remove(&row.number).unwrap_or_default();
                read_group(row, members)
            })
            .collect::<Result<_, _>>()?;
        Ok(Listed::All(groups))
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let invalid = |error: serde_json::Error| Error::Backend(error.into());
        let members =
            serde_json::to_string(&std::mem::take(&mut group.members)).map_err(invalid)?;
        let resource = serde_json::to_string(&group).map_err(invalid)?;
        let now = jiff::Timestamp::now().to_string();
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let row: GroupRow = sqlx::query_as(
            "INSERT INTO groups (created, last_modified, resource) VALUES (?, ?, ?) \
             RETURNING number, created, last_modified, resource",
        )
        .bind(&now)
        .bind(&now)
        .bind(&resource)
        .fetch_one(&mut *transaction)
        .await
        .map_err(backend)?;
        write_members(&mut transaction, row.number, &members).await?;
        let members = members_of(&mut transaction, row.number).await?;
        transaction.commit().await.map_err(backend)?;
        read_group(row, members)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let not_found = || Error::NotFound(id.as_str().to_owned());
        let number = group_number(id).ok_or_else(not_found)?;
        let invalid = |error: serde_json::Error| Error::Backend(error.into());
        let members =
            serde_json::to_string(&std::mem::take(&mut group.members)).map_err(invalid)?;
        let resource = serde_json::to_string(&group).map_err(invalid)?;
        let now = jiff::Timestamp::now().to_string();
        let mut transaction = self.pool.begin().await.map_err(backend)?;
        let row: Option<GroupRow> = sqlx::query_as(
            "UPDATE groups SET last_modified = ?, resource = ? WHERE number = ? \
             RETURNING number, created, last_modified, resource",
        )
        .bind(&now)
        .bind(&resource)
        .bind(number)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(backend)?;
        let row = row.ok_or_else(not_found)?;
        sqlx::query("DELETE FROM members WHERE group_number = ?")
            .bind(number)
            .execute(&mut *transaction)
            .await
            .map_err(backend)?;
        write_members(&mut transaction, number, &members).await?;
        let members = members_of(&mut transaction, number).await?;
        transaction.commit().await.map_err(backend)?;
        read_group(row, members)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let deleted = sqlx::query("DELETE FROM groups WHERE number = ?")
            .bind(group_number(id))
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

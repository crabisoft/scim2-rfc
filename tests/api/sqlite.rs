//! The stores of the SQLite example, tested on a database in memory.

#[path = "sqlite/groups.rs"]
mod groups;
#[path = "sqlite/membership.rs"]
mod membership;
#[path = "../../examples/sqlite/store.rs"]
pub(crate) mod store;
#[path = "sqlite/users.rs"]
mod users;

use scim2_rfc::{
    Error, NfcLowercase, PreparedUser, ResourceDefinition, ScimGroupStore, ScimUser, ScimUserStore,
    prepare_user,
};
use store::{SqliteGroups, SqliteUsers, open_in_memory};

type Failure = Box<dyn std::error::Error>;

async fn users() -> Result<SqliteUsers, Failure> {
    Ok(SqliteUsers::new(open_in_memory().await?))
}

async fn groups() -> Result<SqliteGroups, Failure> {
    Ok(SqliteGroups::new(open_in_memory().await?))
}

fn a_prepared_user(body: serde_json::Value) -> Result<PreparedUser, Error> {
    prepare_user(&body, &ResourceDefinition::user(), &NfcLowercase)
}

fn json_of(resource: &impl serde::Serialize) -> Result<serde_json::Value, Failure> {
    Ok(serde_json::to_value(resource)?)
}

fn timestamp(date: Option<String>) -> Result<jiff::Timestamp, Failure> {
    Ok(date.ok_or("the date is missing")?.parse()?)
}

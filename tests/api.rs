//! Tests of the public API, as a user of the crate sees it.

#[path = "api/discovery.rs"]
mod discovery;
#[path = "api/filter.rs"]
mod filter;
#[path = "api/group.rs"]
mod group;
#[path = "api/patch.rs"]
mod patch;
#[path = "api/projection.rs"]
mod projection;
#[path = "api/query.rs"]
mod query;
#[path = "api/thread_safety.rs"]
mod thread_safety;
#[path = "api/user.rs"]
mod user;

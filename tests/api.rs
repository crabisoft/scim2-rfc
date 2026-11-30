//! Tests of the public API, as a user of the crate sees it.

#[cfg(feature = "axum")]
#[path = "api/axum.rs"]
mod axum;
#[cfg(feature = "axum")]
#[path = "api/conformance.rs"]
mod conformance;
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
#[cfg(feature = "axum")]
#[path = "api/properties.rs"]
mod properties;
#[path = "api/query.rs"]
mod query;
#[cfg(feature = "axum")]
#[path = "api/support.rs"]
mod support;
#[path = "api/thread_safety.rs"]
mod thread_safety;
#[path = "api/user.rs"]
mod user;

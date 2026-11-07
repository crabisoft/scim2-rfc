//! Tests of the public API, as a user of the crate sees it.

#[cfg(feature = "tower")]
#[path = "api/conformance.rs"]
mod conformance;
#[path = "api/discovery.rs"]
mod discovery;
#[path = "api/filter.rs"]
mod filter;
#[cfg(feature = "tower")]
#[path = "api/frameworks.rs"]
mod frameworks;
#[path = "api/group.rs"]
mod group;
#[path = "api/patch.rs"]
mod patch;
#[path = "api/projection.rs"]
mod projection;
#[cfg(feature = "tower")]
#[path = "api/properties.rs"]
mod properties;
#[path = "api/query.rs"]
mod query;
#[cfg(feature = "tower")]
#[path = "api/service.rs"]
mod service;
#[path = "api/sqlite.rs"]
mod sqlite;
#[cfg(feature = "tower")]
#[path = "api/support.rs"]
mod support;
#[path = "api/thread_safety.rs"]
mod thread_safety;
#[cfg(feature = "tower")]
#[path = "api/transport.rs"]
mod transport;
#[path = "api/user.rs"]
mod user;

//! SCIM 2.0 building blocks for a service provider.
//!
//! The crate implements the resources of RFC 7643 and the filter and
//! PATCH semantics of RFC 7644. It does no I/O: the caller keeps
//! control of storage and transport.

mod error;
mod message;
mod query;

pub use error::{Error, ScimErrorResponse, ScimType};
pub use message::ListResponse;
pub use query::PageQuery;

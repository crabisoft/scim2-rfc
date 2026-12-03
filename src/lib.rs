//! SCIM 2.0 building blocks for a service provider.
//!
//! The crate implements the resources of RFC 7643 and the filter and
//! PATCH semantics of RFC 7644. Its core does no I/O: the application
//! stores the resources behind the [`ScimUserStore`] and [`ScimGroupStore`]
//! traits, and the crate applies the rules of the RFCs around them.
//!
//! # Examples
//!
//! The example evaluates a filter on a user, then applies a PATCH request
//! to it:
//!
//! ```
//! use scim2_rfc::{Filter, PatchRequest, ResourceDefinition};
//! use serde_json::json;
//!
//! let users = ResourceDefinition::user();
//! let user = json!({
//!     "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
//!     "userName": "bjensen",
//!     "emails": [{"value": "bjensen@example.com", "type": "work"}],
//!     "active": true
//! });
//!
//! let filter = Filter::parse(r#"emails[type eq "work" and value ew "example.com"]"#)?
//!     .check(users.core(), users.extensions())?;
//! assert!(filter.matches(&user, users.core(), users.extensions()));
//!
//! let patch = PatchRequest::try_from(json!({
//!     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
//!     "Operations": [{"op": "replace", "path": "active", "value": false}]
//! }))?;
//! let patched = patch.apply(&user, users.core(), users.extensions())?;
//! assert_eq!(patched["active"], false);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! To serve SCIM requests, the application implements [`ScimUserStore`]
//! and [`ScimGroupStore`]. Functions such as [`create_user`] and
//! [`patch_user`] apply the RFC rules around these stores. With the `http`
//! feature, [`ScimService`] routes the HTTP requests to these functions.
//!
//! # Features
//!
//! No feature is active by default: without features, the crate has no
//! HTTP dependency.
//!
//! - `http`: [`ScimService`], which serves the users, the groups and the
//!   discovery endpoints with the request and response types of the `http`
//!   crate. Any HTTP framework can call it.
//! - `tower`: implements the `Service` trait of `tower` for [`ScimService`],
//!   for the frameworks built on `tower`. It activates `http`.
//!
//! The examples `axum`, `actix_web` and `warp` of the repository serve
//! [`ScimService`] with these three frameworks. The example `sqlite`
//! implements [`ScimUserStore`] and [`ScimGroupStore`] on a SQLite
//! database: it issues the ids, keeps the user names unique, hashes the
//! passwords and computes the groups of each user.
//!
#![cfg_attr(feature = "http", doc = "[`ScimService`]: ScimService")]
#![cfg_attr(not(feature = "http"), doc = "[`ScimService`]: #features")]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod date_time;
mod error;
mod filter;
mod message;
#[cfg(doctest)]
mod non_exhaustive;
mod patch;
mod query;
mod resource;
#[cfg(feature = "http")]
mod server;
mod store;
#[cfg(test)]
mod testing;

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

#[cfg(feature = "http")]
pub use bytes;
pub use error::{Error, ScimErrorResponse, ScimType};
pub use filter::{AttributePath, CompareOperator, CompareValue, Filter};
#[cfg(feature = "http")]
pub use http;
#[cfg(feature = "tower")]
pub use http_body;
pub use message::ListResponse;
pub use patch::{PatchOperation, PatchPath, PatchRequest, PatchVerb};
pub use query::{PageQuery, PageSizes, Projection, Sort};
pub use resource::{
    Address, AddressType, AttributeType, AuthenticationScheme, AuthenticationSchemeType,
    BulkCapability, Capability, Email, EmailType, EnterpriseUser, Entitlement, ExternalId,
    FilterCapability, Group, GroupMembership, GroupMembershipType, Im, ImType, Manager, MemberRef,
    MemberType, Meta, Mutability, Name, NfcLowercase, Pagination, Password, PhoneNumber,
    PhoneNumberType, Photo, PhotoType, ResourceDefinition, ResourceId, ResourceType, Returned,
    Role, Schema, SchemaAttribute, SchemaExtension, ScimUser, ServiceProviderConfig, Uniqueness,
    UserName, UserNameComparison, UserNameKey, UsernameCaseMapped, X509Certificate,
};
#[cfg(feature = "tower")]
pub use server::ScimBody;
#[cfg(feature = "http")]
pub use server::{MAX_SCIM_BODY_BYTES, ScimService};
pub use store::{
    ListQuery, Listed, PasswordChange, PreparedUser, ScimGroupStore, ScimUserStore, create_group,
    create_user, delete_group, delete_user, get_group, get_user, list_groups, list_users,
    patch_group, patch_user, prepare_group, prepare_user, replace_group, replace_user,
};

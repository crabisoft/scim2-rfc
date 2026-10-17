//! SCIM 2.0 building blocks for a service provider.
//!
//! The crate implements the resources of RFC 7643 and the filter and
//! PATCH semantics of RFC 7644. Its core does no I/O: the application
//! stores the resources behind the [`ScimUserStore`] and [`ScimGroupStore`]
//! traits, and the crate applies the rules of the RFCs around them.
//!
//! # Features
//!
//! - `axum` (default): `ScimRouter`, an `axum` router that serves the
//!   users, the groups and the discovery endpoints over HTTP. Without it,
//!   the crate has no HTTP dependency.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "axum")]
mod axum;
mod date_time;
mod error;
mod filter;
mod message;
#[cfg(doctest)]
mod non_exhaustive;
mod patch;
mod query;
mod resource;
mod store;
#[cfg(test)]
mod testing;

#[cfg(feature = "axum")]
pub use axum::{MAX_SCIM_BODY_BYTES, ScimRouter};
pub use error::{Error, ScimErrorResponse, ScimType};
pub use filter::{AttributePath, CompareOperator, CompareValue, Filter};
pub use message::ListResponse;
pub use patch::{PatchOperation, PatchPath, PatchRequest, PatchVerb};
pub use query::{PageQuery, PageSizes, Projection, Sort};
pub use resource::{
    Address, AddressType, AttributeType, AuthenticationScheme, AuthenticationSchemeType,
    BulkCapability, Capability, Email, EmailType, EnterpriseUser, Entitlement, ExternalId,
    FilterCapability, Group, GroupMembership, GroupMembershipType, Im, ImType, Manager, MemberRef,
    MemberType, Meta, Mutability, Name, NfcLowercase, Pagination, PhoneNumber, PhoneNumberType,
    Photo, PhotoType, ResourceDefinition, ResourceId, ResourceType, Returned, Role, Schema,
    SchemaAttribute, SchemaExtension, ScimUser, ServiceProviderConfig, Uniqueness, UserName,
    UserNameComparison, UserNameKey, UsernameCaseMapped, X509Certificate,
};
pub use store::{
    ListQuery, Listed, PreparedUser, ScimGroupStore, ScimUserStore, create_group, create_user,
    delete_group, delete_user, get_group, get_user, list_groups, list_users, patch_group,
    patch_user, prepare_group, prepare_user, replace_group, replace_user,
};

//! SCIM 2.0 building blocks for a service provider.
//!
//! The crate implements the resources of RFC 7643 and the filter and
//! PATCH semantics of RFC 7644. It does no I/O: the caller keeps
//! control of storage and transport.

mod error;
mod message;
#[cfg(doctest)]
mod non_exhaustive;
mod query;
mod resource;

pub use error::{Error, ScimErrorResponse, ScimType};
pub use message::ListResponse;
pub use query::{PageQuery, PageSizes};
pub use resource::{
    Address, AddressType, Email, EmailType, EnterpriseUser, Entitlement, ExternalId, Group,
    GroupMembership, GroupMembershipType, Im, ImType, Manager, MemberRef, MemberType, Meta, Name,
    PhoneNumber, PhoneNumberType, Photo, PhotoType, ResourceId, Role, ScimUser, UserName,
    X509Certificate,
};

//! SCIM 2.0 building blocks for a service provider.
//!
//! The crate implements the resources of RFC 7643 and the filter and
//! PATCH semantics of RFC 7644. It does no I/O: the caller keeps
//! control of storage and transport.

mod date_time;
mod error;
mod filter;
mod message;
#[cfg(doctest)]
mod non_exhaustive;
mod patch;
mod query;
mod resource;

pub use error::{Error, ScimErrorResponse, ScimType};
pub use filter::{AttributePath, CompareOperator, CompareValue, Filter};
pub use message::ListResponse;
pub use patch::{PatchOperation, PatchPath, PatchRequest, PatchVerb};
pub use query::{PageQuery, PageSizes, Projection};
pub use resource::{
    Address, AddressType, AttributeType, AuthenticationScheme, AuthenticationSchemeType,
    BulkCapability, Capability, Email, EmailType, EnterpriseUser, Entitlement, ExternalId,
    FilterCapability, Group, GroupMembership, GroupMembershipType, Im, ImType, Manager, MemberRef,
    MemberType, Meta, Mutability, Name, NfcLowercase, Pagination, PhoneNumber, PhoneNumberType,
    Photo, PhotoType, ResourceDefinition, ResourceId, ResourceType, Returned, Role, Schema,
    SchemaAttribute, SchemaExtension, ScimUser, ServiceProviderConfig, Uniqueness, UserName,
    UserNameComparison, UserNameKey, UsernameCaseMapped, X509Certificate,
};

#[macro_use]
mod canonical_type;
#[macro_use]
mod redacted_debug;
mod definition;
mod discovery;
mod external_id;
mod group;
mod id;
mod meta;
mod schemas;
mod text_boolean;
mod user;

pub use definition::ResourceDefinition;
pub(crate) use discovery::common_attributes;
pub use discovery::{
    AttributeType, AuthenticationScheme, AuthenticationSchemeType, BulkCapability, Capability,
    FilterCapability, Mutability, Pagination, ResourceType, Returned, Schema, SchemaAttribute,
    SchemaExtension, ServiceProviderConfig, Uniqueness,
};
pub use external_id::ExternalId;
pub use group::{Group, MemberRef, MemberType};
pub use id::ResourceId;
pub use meta::Meta;
pub(crate) use schemas::USER_SCHEMA;
pub(crate) use text_boolean::boolean_from_text;
pub use user::{
    Address, AddressType, Email, EmailType, EnterpriseUser, Entitlement, GroupMembership,
    GroupMembershipType, Im, ImType, Manager, Name, NfcLowercase, Password, PhoneNumber,
    PhoneNumberType, Photo, PhotoType, Role, ScimUser, UserName, UserNameComparison, UserNameKey,
    UsernameCaseMapped, X509Certificate,
};

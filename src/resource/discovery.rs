mod resource_type;
mod schema;
mod service_provider_config;

pub use resource_type::{ResourceType, SchemaExtension};
pub(crate) use schema::common_attributes;
pub use schema::{AttributeType, Mutability, Returned, Schema, SchemaAttribute, Uniqueness};
pub use service_provider_config::{
    AuthenticationScheme, AuthenticationSchemeType, BulkCapability, Capability, FilterCapability,
    Pagination, ServiceProviderConfig,
};

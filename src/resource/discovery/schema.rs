use crate::Meta;

mod attribute;
mod common;
mod enterprise_user;
mod group;
mod user;

pub use attribute::{AttributeType, Mutability, Returned, SchemaAttribute, Uniqueness};
pub(crate) use common::common_attributes;

const SCHEMA_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:Schema";

/// The definition of the attributes of a resource ([RFC 7643 §7]).
///
/// [RFC 7643 §7]: https://www.rfc-editor.org/rfc/rfc7643#section-7
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Schema {
    // RFC 7643 §7: each Schema resource has a "schemas" attribute.
    schemas: [&'static str; 1],
    /// The URI of the schema, such as `urn:ietf:params:scim:schemas:core:2.0:User`.
    pub id: String,
    /// The name of the schema, such as "User".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The description of the schema.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The attributes of the schema.
    pub attributes: Vec<SchemaAttribute>,
    /// The metadata of the schema.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl Schema {
    fn new(id: &str, name: &str, description: &str, attributes: Vec<SchemaAttribute>) -> Self {
        Self {
            schemas: [SCHEMA_SCHEMA],
            id: id.to_owned(),
            name: Some(name.to_owned()),
            description: Some(description.to_owned()),
            attributes,
            meta: None,
        }
    }
}

#[cfg(test)]
mod tests;

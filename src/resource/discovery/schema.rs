use crate::Meta;
use crate::resource::schemas::read_core_schema;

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
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Schema {
    // RFC 7643 §7: each Schema resource has a "schemas" attribute.
    #[serde(default = "schema_schemas", deserialize_with = "read_schema_schemas")]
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
    /// The members that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

fn schema_schemas() -> [&'static str; 1] {
    [SCHEMA_SCHEMA]
}

fn read_schema_schemas<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[&'static str; 1], D::Error> {
    read_core_schema(deserializer, SCHEMA_SCHEMA)
}

impl Schema {
    /// Creates a schema from its URI and its attributes, with no name and no
    /// description.
    pub fn new(id: &str, attributes: Vec<SchemaAttribute>) -> Self {
        Self {
            schemas: [SCHEMA_SCHEMA],
            id: id.to_owned(),
            name: None,
            description: None,
            attributes,
            meta: None,
            extensions: serde_json::Map::new(),
        }
    }

    fn described(
        id: &str,
        name: &str,
        description: &str,
        attributes: Vec<SchemaAttribute>,
    ) -> Self {
        Self {
            name: Some(name.to_owned()),
            description: Some(description.to_owned()),
            ..Self::new(id, attributes)
        }
    }
}

#[cfg(test)]
mod tests;

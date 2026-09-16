use crate::Meta;
use crate::resource::schemas::read_core_schema;
use crate::resource::schemas::{ENTERPRISE_USER_SCHEMA, GROUP_SCHEMA, USER_SCHEMA};

const RESOURCE_TYPE_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:ResourceType";

/// A type of resource that the service provider exposes ([RFC 7643 §6]).
///
/// [RFC 7643 §6]: https://www.rfc-editor.org/rfc/rfc7643#section-6
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceType {
    #[serde(
        default = "resource_type_schemas",
        deserialize_with = "read_resource_type_schemas"
    )]
    schemas: [&'static str; 1],
    /// The identifier of the resource type, often equal to its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The name of the resource type, such as "User".
    pub name: String,
    /// The endpoint of the resource type, relative to the base URL, such as "/Users".
    pub endpoint: String,
    /// The description of the resource type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The URI of the base schema of the resource type.
    pub schema: String,
    /// The schema extensions of the resource type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schema_extensions: Vec<SchemaExtension>,
    /// The metadata of the resource type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// The members that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

fn resource_type_schemas() -> [&'static str; 1] {
    [RESOURCE_TYPE_SCHEMA]
}

fn read_resource_type_schemas<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[&'static str; 1], D::Error> {
    read_core_schema(deserializer, RESOURCE_TYPE_SCHEMA)
}

impl ResourceType {
    /// Creates a resource type from its name, its endpoint and the URI of its
    /// base schema. Its `id` is its name, and it has no schema extension.
    pub fn new(name: &str, endpoint: &str, schema: &str) -> Self {
        Self {
            schemas: [RESOURCE_TYPE_SCHEMA],
            id: Some(name.to_owned()),
            name: name.to_owned(),
            endpoint: endpoint.to_owned(),
            description: None,
            schema: schema.to_owned(),
            schema_extensions: Vec::new(),
            meta: None,
            extensions: serde_json::Map::new(),
        }
    }

    /// Returns the resource type of the users, with the enterprise extension as optional.
    pub fn user() -> Self {
        Self {
            description: Some("User Account".into()),
            schema_extensions: vec![SchemaExtension::new(ENTERPRISE_USER_SCHEMA, false)],
            ..Self::new("User", "/Users", USER_SCHEMA)
        }
    }

    /// Returns the resource type of the groups.
    pub fn group() -> Self {
        Self {
            description: Some("Group".into()),
            ..Self::new("Group", "/Groups", GROUP_SCHEMA)
        }
    }
}

/// A schema extension of a resource type.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct SchemaExtension {
    /// The URI of the extension schema.
    pub schema: String,
    /// Whether each resource of this type must include the extension.
    pub required: bool,
}

impl SchemaExtension {
    /// Creates a schema extension from the URI of its schema, and whether each
    /// resource must include it.
    pub fn new(schema: &str, required: bool) -> Self {
        Self {
            schema: schema.to_owned(),
            required,
        }
    }
}

#[cfg(test)]
mod tests;

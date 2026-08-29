use crate::Meta;

const RESOURCE_TYPE_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:ResourceType";
const USER_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const GROUP_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
const ENTERPRISE_USER_SCHEMA: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

/// A type of resource that the service provider exposes ([RFC 7643 §6]).
///
/// [RFC 7643 §6]: https://www.rfc-editor.org/rfc/rfc7643#section-6
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceType {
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schema_extensions: Vec<SchemaExtension>,
    /// The metadata of the resource type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl ResourceType {
    /// Returns the resource type of the users, with the enterprise extension as optional.
    pub fn user() -> Self {
        Self {
            schemas: [RESOURCE_TYPE_SCHEMA],
            id: Some("User".into()),
            name: "User".into(),
            endpoint: "/Users".into(),
            description: Some("User Account".into()),
            schema: USER_SCHEMA.into(),
            schema_extensions: vec![SchemaExtension {
                schema: ENTERPRISE_USER_SCHEMA.into(),
                required: false,
            }],
            meta: None,
        }
    }

    /// Returns the resource type of the groups.
    pub fn group() -> Self {
        Self {
            schemas: [RESOURCE_TYPE_SCHEMA],
            id: Some("Group".into()),
            name: "Group".into(),
            endpoint: "/Groups".into(),
            description: Some("Group".into()),
            schema: GROUP_SCHEMA.into(),
            schema_extensions: Vec::new(),
            meta: None,
        }
    }
}

/// A schema extension of a resource type.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct SchemaExtension {
    /// The URI of the extension schema.
    pub schema: String,
    /// Whether each resource of this type must include the extension.
    pub required: bool,
}

#[cfg(test)]
mod tests;

use super::meta::Meta;
use super::schemas::{GROUP_SCHEMA, WithSchemas, check_schemas, extension_schemas};
use super::{ExternalId, ResourceId};

/// A SCIM group resource ([RFC 7643 §4.2]).
///
/// The `schemas` attribute ([RFC 7643 §3]) has no field: the writer computes
/// it from the attributes. It lists the core schema, then the URN of each
/// extension in [`Group::extensions`]. The reader accepts a missing or empty
/// `schemas`, and rejects one that does not list the core schema.
///
/// [RFC 7643 §3]: https://www.rfc-editor.org/rfc/rfc7643#section-3
/// [RFC 7643 §4.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.2
// The derived functions are inherent methods: the `Serialize` and
// `Deserialize` implementations below wrap them.
#[derive(Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
#[non_exhaustive]
pub struct Group {
    /// The identifier that the service provider assigns to the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<ResourceId>,
    /// The identifier of the group at the provisioning client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<ExternalId>,
    /// The human-readable name of the group. A group always has one, but a
    /// response can leave it out: a client asks for other attributes only,
    /// with the `attributes` parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The users and groups that belong to the group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<MemberRef>,
    /// The metadata of the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// The schema extensions and the attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

/// A reference to a member of a group.
#[derive(Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct MemberRef {
    /// The `id` of the member resource. A response can leave it out: a client
    /// asks for other sub-attributes only, with the `attributes` parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The URI of the member resource (`$ref`).
    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The display name of the member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// The type of the member resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<MemberType>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

impl Group {
    /// Creates a group with a display name and no other attribute.
    pub fn new(display_name: &str) -> Self {
        Self {
            id: None,
            external_id: None,
            display_name: Some(display_name.to_owned()),
            members: Vec::new(),
            meta: None,
            extensions: serde_json::Map::new(),
        }
    }
}

impl serde::Serialize for Group {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        struct Attributes<'a>(&'a Group);

        impl serde::Serialize for Attributes<'_> {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                Group::serialize(self.0, serializer)
            }
        }

        let mut schemas = vec![GROUP_SCHEMA];
        schemas.extend(extension_schemas(&self.extensions));
        WithSchemas {
            schemas,
            attributes: Attributes(self),
        }
        .serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for Group {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut group = Group::deserialize(deserializer)?;
        // The writer computes the schemas from the attributes.
        let schemas = group.extensions.remove("schemas");
        check_schemas(schemas.as_ref(), GROUP_SCHEMA).map_err(serde::de::Error::custom)?;
        Ok(group)
    }
}

redacted_debug!(Group {
    id: shown,
    external_id: shown,
    display_name: shown,
    members: shown,
    meta: shown,
    extensions: redacted
});

impl MemberRef {
    /// Creates a reference to a member from the `id` of the member resource.
    pub fn new(value: &str) -> Self {
        Self {
            value: Some(value.to_owned()),
            reference: None,
            display: None,
            r#type: None,
            extensions: serde_json::Map::new(),
        }
    }
}

redacted_debug!(MemberRef {
    value: shown,
    reference: shown,
    display: redacted,
    r#type: shown,
    extensions: redacted,
});

#[cfg(test)]
mod tests;

canonical_type! {
    /// The type of a group member, with the canonical values of the schema in [RFC 7643 §8.7.1].
    ///
    /// [RFC 7643 §8.7.1]: https://www.rfc-editor.org/rfc/rfc7643#section-8.7.1
    pub enum MemberType {
        /// A user.
        User => "User",
        /// A nested group.
        Group => "Group",
    }
}

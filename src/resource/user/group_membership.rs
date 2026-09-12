/// A group to which a user belongs ([RFC 7643 §4.1.2]).
///
/// The service provider sets these values: all of them are read-only.
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct GroupMembership {
    /// The `id` of the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The URI of the group (`$ref`).
    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// A human-readable name of the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// How the membership was derived: direct or indirect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<GroupMembershipType>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(GroupMembership {
    value: shown,
    reference: shown,
    display: shown,
    r#type: shown,
    extensions: redacted,
});

canonical_type! {
    /// How a group membership was derived, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum GroupMembershipType {
        /// The user belongs to the group itself.
        Direct => "direct",
        /// The membership is transitive or dynamic, for example through a nested group.
        Indirect => "indirect",
    }
}

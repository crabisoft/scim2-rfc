/// An entitlement of a user: a right to a thing, an object or a service ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct Entitlement {
    /// The entitlement, in a form that the client and the service provider agree on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A human-readable form of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// A label for the function of the value. RFC 7643 defines no canonical values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    /// Whether this value is the preferred one. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(Entitlement {
    value: shown,
    display: shown,
    r#type: shown,
    primary: shown,
    extensions: redacted,
});

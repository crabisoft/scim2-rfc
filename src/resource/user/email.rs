/// An email address of a user ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct Email {
    /// The email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A human-readable form of the address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// The function of the address, such as work or home.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<EmailType>,
    /// Whether this address is the preferred one. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(Email {
    value: redacted,
    display: redacted,
    r#type: shown,
    primary: shown,
    extensions: redacted
});

canonical_type! {
    /// The function of an email address, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum EmailType {
        /// A work address.
        Work => "work",
        /// A home address.
        Home => "home",
        /// Any other address.
        Other => "other",
    }
}

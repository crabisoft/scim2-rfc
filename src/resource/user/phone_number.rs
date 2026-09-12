/// A phone number of a user ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct PhoneNumber {
    /// The phone number, in the `tel:` format of RFC 3966 when the client follows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A human-readable form of the number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// The function of the number, such as work or mobile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<PhoneNumberType>,
    /// Whether this number is the preferred one. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(PhoneNumber {
    value: redacted,
    display: redacted,
    r#type: shown,
    primary: shown,
    extensions: redacted,
});

canonical_type! {
    /// The function of a phone number, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum PhoneNumberType {
        /// A work number.
        Work => "work",
        /// A home number.
        Home => "home",
        /// A mobile number.
        Mobile => "mobile",
        /// A fax number.
        Fax => "fax",
        /// A pager number.
        Pager => "pager",
        /// Any other number.
        Other => "other",
    }
}

/// A physical mailing address of a user ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Address {
    /// The full mailing address, formatted for display. It can contain newlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatted: Option<String>,
    /// The full street address. It can contain newlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street_address: Option<String>,
    /// The city or locality.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locality: Option<String>,
    /// The state or region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// The zip code or postal code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    /// The country. RFC 7643 requires an ISO 3166-1 alpha-2 code; the crate keeps the value as sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// The function of the address, such as work or home.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<AddressType>,
    /// Whether this address is the preferred mailing address. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(Address {
    formatted: redacted,
    street_address: redacted,
    locality: redacted,
    region: redacted,
    postal_code: redacted,
    country: redacted,
    r#type: shown,
    primary: shown,
    extensions: redacted,
});

canonical_type! {
    /// The function of an address, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum AddressType {
        /// A work address.
        Work => "work",
        /// A home address.
        Home => "home",
        /// Any other address.
        Other => "other",
    }
}

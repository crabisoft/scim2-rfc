/// A photo of a user ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct Photo {
    /// The URL of an image file of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A human-readable form of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// The size of the photo, such as photo or thumbnail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<PhotoType>,
    /// Whether this value is the preferred one. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(Photo {
    value: redacted,
    display: redacted,
    r#type: shown,
    primary: shown,
    extensions: redacted,
});

canonical_type! {
    /// The size of a photo, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum PhotoType {
        /// A full-size photo.
        Photo => "photo",
        /// A thumbnail.
        Thumbnail => "thumbnail",
    }
}

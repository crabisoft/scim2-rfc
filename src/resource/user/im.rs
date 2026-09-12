/// An instant messaging address of a user ([RFC 7643 §4.1.2]).
///
/// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct Im {
    /// The instant messaging address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A human-readable form of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// The instant messaging service, such as xmpp or skype.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<ImType>,
    /// Whether this value is the preferred one. A missing value means `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(Im {
    value: redacted,
    display: redacted,
    r#type: shown,
    primary: shown,
    extensions: redacted,
});

canonical_type! {
    /// The instant messaging service of an address, with the canonical values of [RFC 7643 §4.1.2].
    ///
    /// [RFC 7643 §4.1.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.2
    pub enum ImType {
        /// AOL Instant Messenger.
        Aim => "aim",
        /// Google Talk.
        Gtalk => "gtalk",
        /// ICQ.
        Icq => "icq",
        /// XMPP.
        Xmpp => "xmpp",
        /// MSN Messenger.
        Msn => "msn",
        /// Skype.
        Skype => "skype",
        /// QQ.
        Qq => "qq",
        /// Yahoo Messenger.
        Yahoo => "yahoo",
        /// Any other service.
        Other => "other",
    }
}

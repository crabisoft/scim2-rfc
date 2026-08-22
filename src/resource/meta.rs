/// The metadata that the service provider keeps on a resource ([RFC 7643 §3.1]).
///
/// The dates stay in their `xsd:dateTime` text form.
///
/// [RFC 7643 §3.1]: https://www.rfc-editor.org/rfc/rfc7643#section-3.1
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Meta {
    /// The name of the resource type of the resource, such as `User`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_type: Option<String>,
    /// The date and time when the service provider added the resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// The date and time of the most recent change to the resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
    /// The URI of the resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The version of the resource, as an entity tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

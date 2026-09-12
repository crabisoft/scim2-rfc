/// The enterprise extension of a user ([RFC 7643 §4.3]), under the schema
/// `urn:ietf:params:scim:schemas:extension:enterprise:2.0:User`.
///
/// [RFC 7643 §4.3]: https://www.rfc-editor.org/rfc/rfc7643#section-4.3
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct EnterpriseUser {
    /// The identifier that the organization assigns to the person, such as a hire number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub employee_number: Option<String>,
    /// The name of a cost center.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_center: Option<String>,
    /// The name of an organization.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// The name of a division.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub division: Option<String>,
    /// The name of a department.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// The manager of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manager: Option<Manager>,
    /// The attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

/// The manager of a user, as a reference to another user.
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Manager {
    /// The `id` of the manager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The URI of the manager (`$ref`).
    #[serde(rename = "$ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The display name of the manager. The service provider sets it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

redacted_debug!(EnterpriseUser {
    employee_number: redacted,
    cost_center: redacted,
    organization: redacted,
    division: redacted,
    department: redacted,
    manager: shown,
    extensions: redacted,
});

redacted_debug!(Manager {
    value: shown,
    reference: shown,
    display_name: redacted,
    extensions: redacted,
});

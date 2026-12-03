/// An error of a SCIM operation.
///
/// A [`ScimErrorResponse`] made from an error gives the HTTP status and the
/// SCIM error type of the response.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, ScimErrorResponse};
///
/// let error = Error::UniquenessConflict("bjensen".into());
/// let response = ScimErrorResponse::from(&error);
/// assert_eq!(response.status(), 409);
///
/// let body = serde_json::to_value(&response)?;
/// assert_eq!(body["status"], "409");
/// assert_eq!(body["scimType"], "uniqueness");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The filter does not follow the grammar of [RFC 7644 §3.4.2.2].
    ///
    /// [RFC 7644 §3.4.2.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.2
    #[error("invalid filter: {0}")]
    InvalidFilter(String),
    /// No resource has this identifier.
    #[error("resource not found: {0}")]
    NotFound(String),
    /// A unique attribute already has this value.
    #[error("value already in use: {0}")]
    UniquenessConflict(String),
    /// The PATCH request body does not follow [RFC 7644 §3.5.2].
    ///
    /// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
    #[error("invalid patch request: {0}")]
    InvalidPatch(String),
    /// The request body is not a JSON message of the expected structure
    /// ([RFC 7644 §3.12], `invalidSyntax`).
    ///
    /// [RFC 7644 §3.12]: https://www.rfc-editor.org/rfc/rfc7644#section-3.12
    #[error("invalid request body: {0}")]
    InvalidSyntax(String),
    /// The request body is larger than the service provider accepts.
    #[error("request body too large: {0}")]
    PayloadTooLarge(String),
    /// A PATCH path or selector yields no value to operate on.
    #[error("no target for patch path: {0}")]
    NoTarget(String),
    /// The PATCH `path` does not follow the PATH rule of [RFC 7644 §3.5.2] (Figure 7).
    ///
    /// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
    #[error("invalid attribute path: {0}")]
    InvalidPath(String),
    /// A required value is missing, or a value is not compatible with the operation, the attribute type or the resource schema.
    #[error("invalid attribute value: {0}")]
    InvalidValue(String),
    /// The operation is not compatible with the mutability or the current state of the attribute.
    #[error("attribute cannot be modified: {0}")]
    Mutability(String),
    /// The storage behind the service provider failed.
    #[error("backend failure: {0}")]
    Backend(#[source] Box<dyn std::error::Error + Send + Sync>),
}

const ERROR_SCHEMA: &str = "urn:ietf:params:scim:api:messages:2.0:Error";

/// The body of a SCIM error response ([RFC 7644 §3.12]).
///
/// [RFC 7644 §3.12]: https://www.rfc-editor.org/rfc/rfc7644#section-3.12
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScimErrorResponse {
    schemas: [&'static str; 1],
    // RFC 7644 §3.12 types the status as a string, not a number.
    #[serde(serialize_with = "serialize_status")]
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    scim_type: Option<ScimType>,
    detail: String,
}

impl ScimErrorResponse {
    /// Creates the error body for an HTTP status.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::ScimErrorResponse;
    ///
    /// let response = ScimErrorResponse::new(404, None, "no user with this id");
    /// assert_eq!(
    ///     serde_json::to_value(&response)?,
    ///     serde_json::json!({
    ///         "schemas": ["urn:ietf:params:scim:api:messages:2.0:Error"],
    ///         "status": "404",
    ///         "detail": "no user with this id"
    ///     })
    /// );
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn new(status: u16, scim_type: Option<ScimType>, detail: &str) -> Self {
        Self {
            schemas: [ERROR_SCHEMA],
            status,
            scim_type,
            detail: detail.to_owned(),
        }
    }

    /// Returns the HTTP status of the error.
    pub fn status(&self) -> u16 {
        self.status
    }
}

impl From<&Error> for ScimErrorResponse {
    fn from(error: &Error) -> Self {
        let detail = error.to_string();
        match error {
            Error::InvalidFilter(_) => Self::new(400, Some(ScimType::InvalidFilter), &detail),
            Error::NotFound(_) => Self::new(404, None, &detail),
            // Not in RFC 7644, which asks for descriptive debugging advice
            // with a 500 (§3.12): the cause can name internal hosts, so it
            // stays in the error value, never in the body (conformance:
            // internal-error-without-its-cause).
            Error::Backend(_) => Self::new(500, None, "internal server error"),
            Error::Mutability(_) => Self::new(400, Some(ScimType::Mutability), &detail),
            Error::InvalidValue(_) => Self::new(400, Some(ScimType::InvalidValue), &detail),
            Error::InvalidPath(_) => Self::new(400, Some(ScimType::InvalidPath), &detail),
            Error::NoTarget(_) => Self::new(400, Some(ScimType::NoTarget), &detail),
            Error::InvalidPatch(_) => Self::new(400, Some(ScimType::InvalidSyntax), &detail),
            Error::InvalidSyntax(_) => Self::new(400, Some(ScimType::InvalidSyntax), &detail),
            Error::PayloadTooLarge(_) => Self::new(413, None, &detail),
            Error::UniquenessConflict(_) => Self::new(409, Some(ScimType::Uniqueness), &detail),
        }
    }
}

fn serialize_status<S: serde::Serializer>(status: &u16, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(status)
}

/// A SCIM detail error keyword ([RFC 7644 §3.12]).
///
/// [RFC 7644 §3.12]: https://www.rfc-editor.org/rfc/rfc7644#section-3.12
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum ScimType {
    /// The operation is not compatible with the mutability of the attribute.
    Mutability,
    /// A required value is missing, or the value is not compatible.
    InvalidValue,
    /// The path attribute is invalid or malformed.
    InvalidPath,
    /// The path yields no attribute or value to operate on.
    NoTarget,
    /// The request body structure is invalid.
    InvalidSyntax,
    /// The filter syntax is invalid, or the attribute and filter comparison combination is not supported.
    InvalidFilter,
    /// One or more attribute values are already in use or are reserved.
    Uniqueness,
}

#[cfg(test)]
mod tests;

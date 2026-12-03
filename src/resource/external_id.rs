use crate::Error;

/// The identifier of a resource at the provisioning client ([RFC 7643 §3.1]).
///
/// [RFC 7643 §3.1]: https://www.rfc-editor.org/rfc/rfc7643#section-3.1
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ExternalId(String);

impl ExternalId {
    /// Parses an identifier.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when the value is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, ExternalId};
    ///
    /// let value = ExternalId::parse("701984")?;
    /// assert_eq!(value.as_str(), "701984");
    ///
    /// let error = ExternalId::parse("").unwrap_err();
    /// assert!(matches!(error, Error::InvalidValue(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn parse(value: &str) -> Result<Self, Error> {
        // RFC 7643 §3.1: an externalId value is non-empty.
        if value.is_empty() {
            return Err(Error::InvalidValue("externalId must not be empty".into()));
        }
        Ok(Self(value.to_owned()))
    }

    /// Returns the identifier as sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ExternalId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<ExternalId> for String {
    fn from(value: ExternalId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests;

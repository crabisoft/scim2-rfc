use crate::Error;

/// The identifier that a service provider assigns to a resource ([RFC 7643 §3.1]).
///
/// [RFC 7643 §3.1]: https://www.rfc-editor.org/rfc/rfc7643#section-3.1
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ResourceId(String);

impl ResourceId {
    /// Parses an identifier.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when the value is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, ResourceId};
    ///
    /// let value = ResourceId::parse("2819c223")?;
    /// assert_eq!(value.as_str(), "2819c223");
    ///
    /// let error = ResourceId::parse("").unwrap_err();
    /// assert!(matches!(error, Error::InvalidValue(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn parse(value: &str) -> Result<Self, Error> {
        // RFC 7643 §3.1: an id value is non-empty.
        if value.is_empty() {
            return Err(Error::InvalidValue("id must not be empty".into()));
        }
        Ok(Self(value.to_owned()))
    }

    /// Returns the identifier as sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ResourceId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<ResourceId> for String {
    fn from(value: ResourceId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests;

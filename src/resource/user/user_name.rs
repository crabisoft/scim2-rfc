use crate::Error;

/// The unique identifier of a user at the service provider ([RFC 7643 §4.1.1]).
///
/// [RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct UserName(String);

impl UserName {
    /// Parses a user name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when the value is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, UserName};
    ///
    /// let value = UserName::parse("bjensen")?;
    /// assert_eq!(value.as_str(), "bjensen");
    ///
    /// let error = UserName::parse("").unwrap_err();
    /// assert!(matches!(error, Error::InvalidValue(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn parse(value: &str) -> Result<Self, Error> {
        // RFC 7643 §4.1.1: each user must include a non-empty userName.
        if value.is_empty() {
            return Err(Error::InvalidValue("userName must not be empty".into()));
        }
        Ok(Self(value.to_owned()))
    }

    /// Returns the user name as sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for UserName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UserName([REDACTED])")
    }
}

impl TryFrom<String> for UserName {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<UserName> for String {
    fn from(value: UserName) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests;

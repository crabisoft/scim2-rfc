use precis_core::profile::Profile;
use unicode_normalization::UnicodeNormalization;

use super::UserName;
use crate::Error;

/// The form of a user name that comparisons use in place of the user name
/// ([RFC 7644 §5]). Two user names with the same key are the same user name.
///
/// [RFC 7644 §5]: https://www.rfc-editor.org/rfc/rfc7644#section-5
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UserNameKey(String);

impl UserNameKey {
    /// Creates a key from the text that a [`UserNameComparison`] gives.
    pub fn new(key: String) -> Self {
        Self(key)
    }

    /// Returns the text of the key, which a store can index.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for UserNameKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UserNameKey([REDACTED])")
    }
}

/// A rule that gives the comparison key of a user name.
///
/// The crate gives two rules: [`UsernameCaseMapped`] and [`NfcLowercase`].
/// An application can write its own.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, UserName, UserNameComparison, UserNameKey};
///
/// /// Compares the user names in ASCII lower case.
/// struct AsciiLowercase;
///
/// impl UserNameComparison for AsciiLowercase {
///     fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error> {
///         Ok(UserNameKey::new(user_name.as_str().to_ascii_lowercase()))
///     }
/// }
///
/// let key = AsciiLowercase.key(&UserName::parse("BJensen")?)?;
/// assert_eq!(key.as_str(), "bjensen");
/// # Ok::<(), Error>(())
/// ```
pub trait UserNameComparison {
    /// Returns the comparison key of a user name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when the rule refuses the user name.
    fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error>;
}

impl<T: UserNameComparison + ?Sized> UserNameComparison for Box<T> {
    fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error> {
        (**self).key(user_name)
    }
}

/// The `UsernameCaseMapped` profile of PRECIS ([RFC 8265 §3.3]), which
/// [RFC 7644 §5] requires for user names.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, UserName, UserNameComparison, UsernameCaseMapped};
///
/// let key = UsernameCaseMapped.key(&UserName::parse("BJensen")?)?;
/// assert_eq!(key.as_str(), "bjensen");
///
/// let error = UsernameCaseMapped.key(&UserName::parse("Barbara Jensen")?).unwrap_err();
/// assert!(matches!(error, Error::InvalidValue(_)));
/// # Ok::<(), Error>(())
/// ```
///
/// [RFC 7644 §5]: https://www.rfc-editor.org/rfc/rfc7644#section-5
/// [RFC 8265 §3.3]: https://www.rfc-editor.org/rfc/rfc8265#section-3.3
#[derive(Debug, Clone, Copy, Default)]
pub struct UsernameCaseMapped;

impl UserNameComparison for UsernameCaseMapped {
    fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error> {
        precis_profiles::UsernameCaseMapped::new()
            .enforce(user_name.as_str())
            .map(|key| UserNameKey::new(key.into_owned()))
            .map_err(|_| Error::InvalidValue("userName is not a valid user name".into()))
    }
}

/// A comparison in Unicode form NFC and in lower case, which refuses no user
/// name. It does not apply the PRECIS rules of [RFC 7644 §5]: use it when
/// the clients send user names that [`UsernameCaseMapped`] refuses, such as
/// names with spaces.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, NfcLowercase, UserName, UserNameComparison};
///
/// let key = NfcLowercase.key(&UserName::parse("Barbara Jensen")?)?;
/// assert_eq!(key.as_str(), "barbara jensen");
/// # Ok::<(), Error>(())
/// ```
///
/// [RFC 7644 §5]: https://www.rfc-editor.org/rfc/rfc7644#section-5
#[derive(Debug, Clone, Copy, Default)]
pub struct NfcLowercase;

impl UserNameComparison for NfcLowercase {
    fn key(&self, user_name: &UserName) -> Result<UserNameKey, Error> {
        let text: String = user_name.as_str().nfc().collect();
        Ok(UserNameKey::new(text.to_lowercase()))
    }
}

#[cfg(test)]
mod tests;

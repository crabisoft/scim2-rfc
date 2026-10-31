use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Deserializer};

use crate::resource::redacted_debug::Redacted;

/// The cleartext password that a client sets for a user ([RFC 7643 §4.1.1]).
///
/// A service provider never returns the password, so this type reads from
/// JSON but does not write to it. Its debug output hides the value, and its
/// memory is cleared when it is dropped.
///
/// # Examples
///
/// ```
/// use scim2_rfc::Password;
///
/// let password = Password::new("t1meMa$heen");
///
/// assert_eq!(password.expose(), "t1meMa$heen");
/// assert_eq!(format!("{password:?}"), "Password([REDACTED])");
/// ```
///
/// [RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
#[derive(Clone)]
pub struct Password(SecretString);

impl Password {
    /// Creates a password from its cleartext value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(SecretString::from(value.into()))
    }

    /// Returns the password in cleartext, for example to hash it.
    pub fn expose(&self) -> &str {
        self.0.expose_secret()
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Password").field(&Redacted).finish()
    }
}

impl<'de> Deserialize<'de> for Password {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_back_the_value_it_is_built_with() {
        let password = Password::new("t1meMa$heen");

        assert_eq!(password.expose(), "t1meMa$heen");
    }

    #[test]
    fn hides_the_value_in_a_debug_output() {
        let password = Password::new("t1meMa$heen");

        assert_eq!(format!("{password:?}"), "Password([REDACTED])");
    }

    #[test]
    fn reads_a_password_from_a_json_string() {
        let password: Password = serde_json::from_value(serde_json::json!("t1meMa$heen")).unwrap();

        assert_eq!(password.expose(), "t1meMa$heen");
    }

    #[test]
    fn rejects_a_password_that_is_not_a_json_string() {
        let read = serde_json::from_value::<Password>(serde_json::json!(42));

        assert!(read.is_err_and(|error| error.is_data()));
    }
}

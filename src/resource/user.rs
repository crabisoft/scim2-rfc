use super::meta::Meta;
use super::schemas::{
    ENTERPRISE_USER_SCHEMA, USER_SCHEMA, WithSchemas, check_schemas, extension_schemas,
};
use super::{ExternalId, ResourceId};

mod address;
mod email;
mod enterprise;
mod entitlement;
mod group_membership;
mod im;
mod password;
mod phone_number;
mod photo;
mod role;
mod user_name;
mod user_name_key;
mod x509_certificate;

pub use address::{Address, AddressType};
pub use email::{Email, EmailType};
pub use enterprise::{EnterpriseUser, Manager};
pub use entitlement::Entitlement;
pub use group_membership::{GroupMembership, GroupMembershipType};
pub use im::{Im, ImType};
pub use password::Password;
pub use phone_number::{PhoneNumber, PhoneNumberType};
pub use photo::{Photo, PhotoType};
pub use role::Role;
pub use user_name::UserName;
pub use user_name_key::{NfcLowercase, UserNameComparison, UserNameKey, UsernameCaseMapped};
pub use x509_certificate::X509Certificate;

/// A SCIM user resource ([RFC 7643 §4.1]).
///
/// The `schemas` attribute ([RFC 7643 §3]) has no field: the writer computes
/// it from the attributes. It lists the core schema, then the enterprise
/// schema when [`ScimUser::enterprise`] is set, then the URN of each
/// extension in [`ScimUser::extensions`]. The reader accepts a missing or
/// empty `schemas`, and rejects one that does not list the core schema.
///
/// [RFC 7643 §3]: https://www.rfc-editor.org/rfc/rfc7643#section-3
/// [RFC 7643 §4.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1
// The derived functions are inherent methods: the `Serialize` and
// `Deserialize` implementations below wrap them.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
#[non_exhaustive]
pub struct ScimUser {
    /// The identifier that the service provider assigns to the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<ResourceId>,
    /// The identifier of the user at the provisioning client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<ExternalId>,
    /// The unique identifier of the user at the service provider. A user
    /// always has one, but a response can leave it out: a client asks for
    /// other attributes only, with the `attributes` parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_name: Option<UserName>,
    /// The components of the name of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    /// The name of the user, suitable for display to end users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The casual way to address the user, such as "Bob" for "Robert".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nick_name: Option<String>,
    /// The URL of the online profile of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_url: Option<String>,
    /// The title of the user, such as "Vice President".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The relationship between the organization and the user, such as "Employee".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_type: Option<String>,
    /// The preferred written or spoken languages of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_language: Option<String>,
    /// The default location of the user, for localization, as a language tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The time zone of the user, in IANA Time Zone database format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// The email addresses of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emails: Vec<Email>,
    /// The phone numbers of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone_numbers: Vec<PhoneNumber>,
    /// The instant messaging addresses of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ims: Vec<Im>,
    /// The photos of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<Photo>,
    /// The physical mailing addresses of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<Address>,
    /// The entitlements of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entitlements: Vec<Entitlement>,
    /// The roles of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<Role>,
    /// The X.509 certificates of the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub x509_certificates: Vec<X509Certificate>,
    /// The groups to which the user belongs. The service provider sets them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupMembership>,
    /// The administrative status of the user. The service provider defines what
    /// a missing value means.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    /// The password that the client sets for the user. [`crate::prepare_user`]
    /// moves it to [`crate::PreparedUser::password`].
    // RFC 7643 §4.1.1: a service provider never returns the password.
    #[serde(skip_serializing)]
    pub password: Option<Password>,
    /// The metadata of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// The enterprise extension of the user.
    #[serde(
        rename = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User",
        skip_serializing_if = "Option::is_none"
    )]
    pub enterprise: Option<EnterpriseUser>,
    /// The schema extensions and the attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

impl ScimUser {
    /// Creates a user with a user name and no other attribute.
    pub fn new(user_name: UserName) -> Self {
        Self {
            id: None,
            external_id: None,
            user_name: Some(user_name),
            name: None,
            display_name: None,
            nick_name: None,
            profile_url: None,
            title: None,
            user_type: None,
            preferred_language: None,
            locale: None,
            timezone: None,
            emails: Vec::new(),
            phone_numbers: Vec::new(),
            ims: Vec::new(),
            photos: Vec::new(),
            addresses: Vec::new(),
            entitlements: Vec::new(),
            roles: Vec::new(),
            x509_certificates: Vec::new(),
            groups: Vec::new(),
            active: None,
            password: None,
            meta: None,
            enterprise: None,
            extensions: serde_json::Map::new(),
        }
    }
}

impl serde::Serialize for ScimUser {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        struct Attributes<'a>(&'a ScimUser);

        impl serde::Serialize for Attributes<'_> {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                ScimUser::serialize(self.0, serializer)
            }
        }

        let mut schemas = vec![USER_SCHEMA];
        if self.enterprise.is_some() {
            schemas.push(ENTERPRISE_USER_SCHEMA);
        }
        schemas.extend(extension_schemas(&self.extensions));
        WithSchemas {
            schemas,
            attributes: Attributes(self),
        }
        .serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for ScimUser {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut user = ScimUser::deserialize(deserializer)?;
        // The writer computes the schemas from the attributes.
        let schemas = user.extensions.remove("schemas");
        check_schemas(schemas.as_ref(), USER_SCHEMA).map_err(serde::de::Error::custom)?;
        Ok(user)
    }
}

redacted_debug!(ScimUser {
    id: shown,
    external_id: shown,
    user_name: redacted,
    name: shown,
    display_name: redacted,
    nick_name: redacted,
    profile_url: redacted,
    title: redacted,
    user_type: redacted,
    preferred_language: redacted,
    locale: redacted,
    timezone: redacted,
    emails: shown,
    phone_numbers: shown,
    ims: shown,
    photos: shown,
    addresses: shown,
    entitlements: shown,
    roles: shown,
    x509_certificates: shown,
    groups: shown,
    active: shown,
    password: redacted,
    meta: shown,
    enterprise: shown,
    extensions: redacted
});

/// The components of the name of a user ([RFC 7643 §4.1.1]).
///
/// [RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
#[derive(Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Name {
    /// The full name, with all middle names, titles and suffixes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatted: Option<String>,
    /// The family name, or last name in most Western languages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family_name: Option<String>,
    /// The given name, or first name in most Western languages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given_name: Option<String>,
    /// The middle names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub middle_name: Option<String>,
    /// The honorific prefixes, or title in most Western languages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honorific_prefix: Option<String>,
    /// The honorific suffixes, or suffix in most Western languages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honorific_suffix: Option<String>,
    /// The sub-attributes that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Name([REDACTED])")
    }
}

#[cfg(test)]
mod tests;

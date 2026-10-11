use crate::resource::schemas::read_core_schema;
use crate::{Meta, PageSizes};

const SERVICE_PROVIDER_CONFIG_SCHEMA: &str =
    "urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig";

/// The features of a service provider ([RFC 7643 §5]).
///
/// [RFC 7643 §5]: https://www.rfc-editor.org/rfc/rfc7643#section-5
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceProviderConfig {
    #[serde(default = "config_schemas", deserialize_with = "read_config_schemas")]
    schemas: [&'static str; 1],
    /// The URL of the documentation of the service provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documentation_uri: Option<String>,
    /// The PATCH operation ([RFC 7644 §3.5.2]).
    ///
    /// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
    pub patch: Capability,
    /// The bulk operations ([RFC 7644 §3.7]).
    ///
    /// [RFC 7644 §3.7]: https://www.rfc-editor.org/rfc/rfc7644#section-3.7
    pub bulk: BulkCapability,
    /// The filters of a query ([RFC 7644 §3.4.2.2]).
    ///
    /// [RFC 7644 §3.4.2.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.2
    pub filter: FilterCapability,
    /// The change of a password.
    pub change_password: Capability,
    /// The sort of the results of a query.
    pub sort: Capability,
    /// The `ETag` headers of the resources.
    pub etag: Capability,
    /// The authentication schemes that the service provider accepts.
    pub authentication_schemes: Vec<AuthenticationScheme>,
    /// The pagination of the service provider ([RFC 9865 §4]). A service
    /// provider can choose not to advertise it.
    ///
    /// [RFC 9865 §4]: https://www.rfc-editor.org/rfc/rfc9865#section-4
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pagination: Option<Pagination>,
    /// The metadata of the configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// The members that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

fn config_schemas() -> [&'static str; 1] {
    [SERVICE_PROVIDER_CONFIG_SCHEMA]
}

fn read_config_schemas<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[&'static str; 1], D::Error> {
    read_core_schema(deserializer, SERVICE_PROVIDER_CONFIG_SCHEMA)
}

impl ServiceProviderConfig {
    /// Creates a configuration that announces no feature, with the page sizes
    /// of the service provider.
    ///
    /// The service provider sets to `true` each feature that it serves: the
    /// filters ([`ServiceProviderConfig::filter`]) and the sort
    /// ([`ServiceProviderConfig::sort`]) when it lists resources with
    /// [`crate::list_users`] or [`crate::list_groups`], and the PATCH
    /// operation ([`ServiceProviderConfig::patch`]) when it applies a
    /// [`crate::PatchRequest`].
    pub fn new(authentication_schemes: Vec<AuthenticationScheme>, page_sizes: PageSizes) -> Self {
        Self {
            schemas: [SERVICE_PROVIDER_CONFIG_SCHEMA],
            documentation_uri: None,
            patch: Capability::default(),
            bulk: BulkCapability::default(),
            filter: FilterCapability {
                supported: false,
                max_results: page_sizes.max_page_size,
            },
            change_password: Capability::default(),
            sort: Capability::default(),
            etag: Capability::default(),
            authentication_schemes,
            pagination: Some(Pagination {
                cursor: false,
                index: true,
                default_page_size: Some(page_sizes.default_page_size),
                max_page_size: Some(page_sizes.max_page_size),
            }),
            meta: None,
            extensions: serde_json::Map::new(),
        }
    }
}

/// Whether the service provider supports a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[non_exhaustive]
pub struct Capability {
    /// Whether the feature is supported.
    pub supported: bool,
}

/// Whether the service provider supports bulk operations, and their limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BulkCapability {
    /// Whether bulk operations are supported.
    pub supported: bool,
    /// The maximum number of operations in a bulk request.
    pub max_operations: u64,
    /// The maximum size of a bulk request, in bytes.
    pub max_payload_size: u64,
}

/// Whether the service provider supports filters, and the size of a response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FilterCapability {
    /// Whether filters are supported.
    pub supported: bool,
    /// The maximum number of resources in a response.
    pub max_results: u64,
}

/// The pagination methods and page sizes of the service provider ([RFC 9865 §4]).
///
/// [RFC 9865 §4]: https://www.rfc-editor.org/rfc/rfc9865#section-4
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Pagination {
    /// Whether the service provider supports cursor-based pagination.
    pub cursor: bool,
    /// Whether the service provider supports index-based pagination.
    pub index: bool,
    /// The number of resources in a page when the request has no `count`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_page_size: Option<u64>,
    /// The maximum number of resources in a page, whatever the `count`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_page_size: Option<u64>,
}

/// An authentication scheme that the service provider accepts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct AuthenticationScheme {
    /// The type of the scheme.
    pub r#type: AuthenticationSchemeType,
    /// The common name of the scheme, such as "HTTP Basic".
    pub name: String,
    /// The description of the scheme.
    pub description: String,
    /// The URL of the specification of the scheme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec_uri: Option<String>,
    /// The URL of the documentation of the scheme at the service provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documentation_uri: Option<String>,
    /// Whether this scheme is the preferred one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
}

impl AuthenticationScheme {
    /// Creates a scheme from its type, name and description.
    pub fn new(r#type: AuthenticationSchemeType, name: &str, description: &str) -> Self {
        Self {
            r#type,
            name: name.to_owned(),
            description: description.to_owned(),
            spec_uri: None,
            documentation_uri: None,
            primary: None,
        }
    }
}

canonical_type! {
    /// The type of an authentication scheme, with the values that [RFC 7643 §5] defines.
    ///
    /// [RFC 7643 §5]: https://www.rfc-editor.org/rfc/rfc7643#section-5
    pub enum AuthenticationSchemeType {
        /// OAuth 1.0.
        OAuth => "oauth",
        /// OAuth 2.0.
        OAuth2 => "oauth2",
        /// An OAuth bearer token.
        OAuthBearerToken => "oauthbearertoken",
        /// HTTP Basic authentication.
        HttpBasic => "httpbasic",
        /// HTTP Digest authentication.
        HttpDigest => "httpdigest",
    }
}

#[cfg(test)]
mod tests;

//! What the example servers share: their settings, the configuration that
//! they announce and the check of the bearer token.

use scim2_rfc::bytes::Bytes;
use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, PageSizes, ScimErrorResponse,
    ServiceProviderConfig, http,
};

/// The path under which the servers serve the SCIM endpoints.
pub(crate) const PREFIX: &str = "/scim/v2";

/// The settings of a server, from the environment: `SCIM_TOKEN` (the
/// bearer token, required), `PORT` (8080 by default) and `BASE_URL` (the URL
/// that the answers give in `meta.location`, such as the public URL of a
/// tunnel).
pub(crate) struct Settings {
    pub(crate) token: String,
    pub(crate) port: u16,
    pub(crate) base_url: String,
}

impl Settings {
    pub(crate) fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let token =
            std::env::var("SCIM_TOKEN").map_err(|_| "set SCIM_TOKEN to the bearer token")?;
        let port = match std::env::var("PORT") {
            Ok(port) => port.parse()?,
            Err(_) => 8080,
        };
        let base_url = std::env::var("BASE_URL")
            .unwrap_or_else(|_| format!("http://localhost:{port}{PREFIX}"));
        Ok(Self {
            token,
            port,
            base_url,
        })
    }
}

/// Returns the configuration that the servers announce: the bearer token
/// and the features that the crate serves.
pub(crate) fn service_provider_config() -> ServiceProviderConfig {
    let mut config = ServiceProviderConfig::new(
        vec![AuthenticationScheme::new(
            AuthenticationSchemeType::OAuthBearerToken,
            "OAuth Bearer Token",
            "Authentication scheme using the OAuth Bearer Token Standard",
        )],
        PageSizes::new(100, 1000),
    );
    config.patch.supported = true;
    config.filter.supported = true;
    config.sort.supported = true;
    config
}

/// Returns `true` when the "Authorization" header carries the bearer token.
pub(crate) fn is_authorized(authorization: Option<&[u8]>, token: &str) -> bool {
    authorization == Some(format!("Bearer {token}").as_bytes())
}

/// Returns the SCIM error 401 for a request without the bearer token.
pub(crate) fn unauthorized() -> http::Response<Bytes> {
    let error = ScimErrorResponse::new(401, None, "a valid bearer token is required");
    let body = serde_json::to_vec(&error).unwrap_or_default();
    let mut response = http::Response::new(Bytes::from(body));
    *response.status_mut() = http::StatusCode::UNAUTHORIZED;
    let headers = response.headers_mut();
    headers.insert(
        http::header::WWW_AUTHENTICATE,
        http::HeaderValue::from_static("Bearer"),
    );
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/scim+json"),
    );
    response
}

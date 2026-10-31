//! What the three example servers share: stores in memory, their settings
//! and the check of the bearer token.

use std::sync::{Arc, Mutex};

use scim2_rfc::bytes::Bytes;
use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, Error, Group, ListQuery, Listed, PageSizes,
    PreparedUser, ResourceId, ScimErrorResponse, ScimGroupStore, ScimService, ScimUser,
    ScimUserStore, ServiceProviderConfig, UserNameKey, http,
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

/// Returns a service on stores in memory, which announces the bearer token
/// and the features that the crate serves.
pub(crate) fn memory_service(base_url: &str) -> ScimService<MemoryUsers, MemoryGroups> {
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
    ScimService::new(MemoryUsers::default(), MemoryGroups::default(), base_url)
        .service_provider_config(config)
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

/// The users, with the comparison key of each user name, which stays
/// unique. A clone shares the users of the original.
///
/// The store ignores the passwords, as RFC 7644 §3.3 lets a service
/// provider ignore what a client sends: the examples have no use for them.
#[derive(Default, Clone)]
pub(crate) struct MemoryUsers {
    users: Arc<Mutex<Vec<(ScimUser, UserNameKey)>>>,
    issued: Arc<Mutex<u64>>,
}

fn poisoned<T>(_: T) -> Error {
    Error::Backend("a lock of the store is poisoned".into())
}

impl ScimUserStore for MemoryUsers {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self.users.lock().map_err(poisoned)?;
        Ok(users
            .iter()
            .find(|(user, _)| user.id.as_ref() == Some(id))
            .map(|(user, _)| user.clone()))
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self.users.lock().map_err(poisoned)?;
        Ok(Listed::All(
            users.iter().map(|(user, _)| user.clone()).collect(),
        ))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut issued = self.issued.lock().map_err(poisoned)?;
        *issued += 1;
        let mut user = prepared.user;
        user.id = Some(ResourceId::parse(&format!("user-{issued}"))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
        let taken = users
            .iter()
            .any(|(user, key)| user.id.as_ref() != Some(id) && *key == prepared.user_name_key);
        if taken {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let Some((stored, key)) = users
            .iter_mut()
            .find(|(user, _)| user.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        let mut user = prepared.user;
        user.id = stored.id.take();
        user.groups = std::mem::take(&mut stored.groups);
        *stored = user.clone();
        *key = prepared.user_name_key;
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

/// The groups.
#[derive(Default, Clone)]
pub(crate) struct MemoryGroups {
    groups: Arc<Mutex<Vec<Group>>>,
    issued: Arc<Mutex<u64>>,
}

impl ScimGroupStore for MemoryGroups {
    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let groups = self.groups.lock().map_err(poisoned)?;
        Ok(groups
            .iter()
            .find(|group| group.id.as_ref() == Some(id))
            .cloned())
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        let groups = self.groups.lock().map_err(poisoned)?;
        Ok(Listed::All(groups.clone()))
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.groups.lock().map_err(poisoned)?;
        let mut issued = self.issued.lock().map_err(poisoned)?;
        *issued += 1;
        group.id = Some(ResourceId::parse(&format!("group-{issued}"))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.groups.lock().map_err(poisoned)?;
        let Some(stored) = groups
            .iter_mut()
            .find(|group| group.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        group.id = stored.id.take();
        *stored = group.clone();
        Ok(group)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut groups = self.groups.lock().map_err(poisoned)?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

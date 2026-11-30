//! A SCIM server with stores in memory.
//!
//! Run it with `SCIM_TOKEN=secret cargo run --example memory_server`, then
//! call `http://localhost:8080/scim/v2/Users` with the header
//! `Authorization: Bearer secret`. `PORT` changes the port, and `BASE_URL`
//! the URL that the answers give in `meta.location`, such as the public URL
//! of a tunnel.

use std::sync::Mutex;

use axum::Router;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, Error, Group, ListQuery, Listed, PageSizes,
    PreparedUser, ResourceId, ScimErrorResponse, ScimGroupStore, ScimRouter, ScimUser,
    ScimUserStore, ServiceProviderConfig, UserNameKey,
};

// The users, with the comparison key of each user name, which stays unique.
#[derive(Default)]
struct MemoryUsers {
    users: Mutex<Vec<(ScimUser, UserNameKey)>>,
    issued: Mutex<u64>,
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

#[derive(Default)]
struct MemoryGroups {
    groups: Mutex<Vec<Group>>,
    issued: Mutex<u64>,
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

// Lets through the requests that carry the bearer token of SCIM_TOKEN.
async fn authenticate(token: String, request: Request, next: Next) -> Response {
    let expected = format!("Bearer {token}");
    let given = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    if given == Some(expected.as_str()) {
        return next.run(request).await;
    }
    let error = ScimErrorResponse::new(401, None, "a valid bearer token is required");
    let headers = [(header::WWW_AUTHENTICATE, "Bearer")];
    match serde_json::to_vec(&error) {
        Ok(body) => (
            StatusCode::UNAUTHORIZED,
            headers,
            [(header::CONTENT_TYPE, "application/scim+json")],
            body,
        )
            .into_response(),
        Err(_) => (StatusCode::UNAUTHORIZED, headers).into_response(),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let token = std::env::var("SCIM_TOKEN").map_err(|_| "set SCIM_TOKEN to the bearer token")?;
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".to_owned());
    let base_url =
        std::env::var("BASE_URL").unwrap_or_else(|_| format!("http://localhost:{port}/scim/v2"));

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
    let scim = ScimRouter::new(MemoryUsers::default(), MemoryGroups::default(), &base_url)
        .service_provider_config(config)
        .into_router()
        .layer(middleware::from_fn(move |request, next| {
            authenticate(token.clone(), request, next)
        }));
    let app = Router::new().nest("/scim/v2", scim);

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    println!("SCIM server on {base_url}");
    axum::serve(listener, app).await?;
    Ok(())
}

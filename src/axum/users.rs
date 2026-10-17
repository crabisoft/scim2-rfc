use std::collections::HashMap;
use std::sync::Arc;

use ::axum::body::Bytes;
use ::axum::extract::rejection::BytesRejection;
use ::axum::extract::{Path, Query, State};
use ::axum::http::{StatusCode, header};
use ::axum::response::{IntoResponse, Response};

use super::ScimRouter;
use super::message::{list_query, located, projection, read_json, scim_error, scim_json};
use crate::{
    PatchRequest, ResourceId, ScimGroupStore, ScimUserStore, create_user, delete_user, get_user,
    list_users, patch_user, replace_user,
};

// RFC 7644 §3.3: a creation answers 201, with the URI of the resource in the
// "Location" header.
pub(super) async fn create_a_user<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Query(parameters): Query<HashMap<String, String>>,
    body: Result<Bytes, BytesRejection>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let created = async {
        let projection = projection(&parameters)?;
        let body = read_json(body, router.max_body_bytes)?;
        let user = create_user(
            &router.users,
            &body,
            &router.user_definition,
            &router.comparison,
        )
        .await?;
        router.located(&user, &router.user_definition, &projection)
    };
    match created.await {
        Ok((user, location)) => located(StatusCode::CREATED, &user, &location, header::LOCATION),
        Err(error) => scim_error(&error),
    }
}

// RFC 7644 §3.4.2: a query of the users, with its parameters in the URL.
pub(super) async fn list_the_users<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Query(parameters): Query<HashMap<String, String>>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let listed = async {
        let projection = projection(&parameters)?;
        let query = list_query(
            &parameters,
            router.page_sizes,
            &router.user_definition,
            &router.comparison,
        )?;
        let page = list_users(
            &router.users,
            &query,
            &router.user_definition,
            &router.comparison,
        )
        .await?;
        page.try_map(|user| {
            router
                .located(&user, &router.user_definition, &projection)
                .map(|(user, _)| user)
        })
    };
    match listed.await {
        Ok(page) => scim_json(StatusCode::OK, &page),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn get_a_user<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Query(parameters): Query<HashMap<String, String>>,
    Path(id): Path<String>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let found = async {
        let projection = projection(&parameters)?;
        let user = get_user(&router.users, &ResourceId::parse(&id)?).await?;
        router.located(&user, &router.user_definition, &projection)
    };
    match found.await {
        Ok((user, location)) => located(StatusCode::OK, &user, &location, header::CONTENT_LOCATION),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn replace_a_user<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Query(parameters): Query<HashMap<String, String>>,
    Path(id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let replaced = async {
        let projection = projection(&parameters)?;
        let body = read_json(body, router.max_body_bytes)?;
        let id = ResourceId::parse(&id)?;
        let user = replace_user(
            &router.users,
            &id,
            &body,
            &router.user_definition,
            &router.comparison,
        )
        .await?;
        router.located(&user, &router.user_definition, &projection)
    };
    match replaced.await {
        Ok((user, location)) => located(StatusCode::OK, &user, &location, header::CONTENT_LOCATION),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn patch_a_user<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Query(parameters): Query<HashMap<String, String>>,
    Path(id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let patched = async {
        let projection = projection(&parameters)?;
        let request = PatchRequest::try_from(read_json(body, router.max_body_bytes)?)?;
        let id = ResourceId::parse(&id)?;
        let user = patch_user(
            &router.users,
            &id,
            &request,
            &router.user_definition,
            &router.comparison,
        )
        .await?;
        router.located(&user, &router.user_definition, &projection)
    };
    match patched.await {
        Ok((user, location)) => located(StatusCode::OK, &user, &location, header::CONTENT_LOCATION),
        Err(error) => scim_error(&error),
    }
}

// RFC 7644 §3.6: a deletion answers 204 (No Content).
pub(super) async fn delete_a_user<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Path(id): Path<String>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let deleted = async { delete_user(&router.users, &ResourceId::parse(&id)?).await };
    match deleted.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => scim_error(&error),
    }
}

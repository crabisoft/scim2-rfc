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
    PatchRequest, ResourceId, ScimGroupStore, ScimUserStore, create_group, delete_group, get_group,
    list_groups, patch_group, replace_group,
};

pub(super) async fn list_the_groups<U, G>(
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
            &router.group_definition,
            &router.comparison,
        )?;
        let page = list_groups(&router.groups, &query, &router.group_definition).await?;
        page.try_map(|group| {
            router
                .located(&group, &router.group_definition, &projection)
                .map(|(group, _)| group)
        })
    };
    match listed.await {
        Ok(page) => scim_json(StatusCode::OK, &page),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn get_a_group<U, G>(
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
        let group = get_group(&router.groups, &ResourceId::parse(&id)?).await?;
        router.located(&group, &router.group_definition, &projection)
    };
    match found.await {
        Ok((group, location)) => {
            located(StatusCode::OK, &group, &location, header::CONTENT_LOCATION)
        }
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn patch_a_group<U, G>(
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
        let group = patch_group(&router.groups, &id, &request, &router.group_definition).await?;
        router.located(&group, &router.group_definition, &projection)
    };
    match patched.await {
        Ok((group, location)) => {
            located(StatusCode::OK, &group, &location, header::CONTENT_LOCATION)
        }
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn delete_a_group<U, G>(
    State(router): State<Arc<ScimRouter<U, G>>>,
    Path(id): Path<String>,
) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    let deleted = async { delete_group(&router.groups, &ResourceId::parse(&id)?).await };
    match deleted.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn create_a_group<U, G>(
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
        let group = create_group(&router.groups, &body, &router.group_definition).await?;
        router.located(&group, &router.group_definition, &projection)
    };
    match created.await {
        Ok((group, location)) => located(StatusCode::CREATED, &group, &location, header::LOCATION),
        Err(error) => scim_error(&error),
    }
}

pub(super) async fn replace_a_group<U, G>(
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
        let group = replace_group(&router.groups, &id, &body, &router.group_definition).await?;
        router.located(&group, &router.group_definition, &projection)
    };
    match replaced.await {
        Ok((group, location)) => {
            located(StatusCode::OK, &group, &location, header::CONTENT_LOCATION)
        }
        Err(error) => scim_error(&error),
    }
}

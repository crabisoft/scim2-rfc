//! The HTTP adapter: an [`axum`] router that serves the SCIM endpoints of
//! [RFC 7644 §3.2].
//!
//! [RFC 7644 §3.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.2

use std::sync::Arc;

use ::axum::Router;
use ::axum::extract::{DefaultBodyLimit, State};
use ::axum::http::StatusCode;
use ::axum::middleware::map_response;
use ::axum::response::Response;
use ::axum::routing::{any, get};
use serde_json::Value;

use crate::{
    Error, PageSizes, Projection, ResourceDefinition, ScimGroupStore, ScimUserStore,
    ServiceProviderConfig, UserNameComparison, UsernameCaseMapped,
};

mod discovery;
mod groups;
mod message;
mod users;

/// A router that serves the users and groups of two stores over HTTP.
///
/// The application mounts the router under its own path prefix, such as
/// `/scim/v2`, and adds its authentication as a layer.
pub struct ScimRouter<U, G> {
    users: U,
    groups: G,
    base_url: String,
    user_definition: ResourceDefinition,
    group_definition: ResourceDefinition,
    comparison: Box<dyn UserNameComparison + Send + Sync>,
    config: ServiceProviderConfig,
    max_body_bytes: usize,
    page_sizes: PageSizes,
}

/// The default maximum size of a request body: 1 MiB, the size of the
/// example of [RFC 7644 §3.7.4].
///
/// [RFC 7644 §3.7.4]: https://www.rfc-editor.org/rfc/rfc7644#section-3.7.4
pub const MAX_SCIM_BODY_BYTES: usize = 1_048_576;

impl<U, G> ScimRouter<U, G>
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    /// Creates a router on two stores. `base_url` is the URL under which the
    /// application mounts the router, such as `https://example.com/scim/v2`.
    pub fn new(users: U, groups: G, base_url: &str) -> Self {
        Self {
            users,
            groups,
            base_url: base_url.trim_end_matches('/').to_owned(),
            user_definition: ResourceDefinition::user(),
            group_definition: ResourceDefinition::group(),
            comparison: Box::new(UsernameCaseMapped),
            config: ServiceProviderConfig::new(Vec::new(), PageSizes::new(100, 1000)),
            max_body_bytes: MAX_SCIM_BODY_BYTES,
            page_sizes: PageSizes::new(100, 1000),
        }
    }

    /// Sets the configuration that `GET /ServiceProviderConfig` returns. Its
    /// pagination, when it gives both page sizes, sets the page sizes of the
    /// lists.
    #[must_use]
    pub fn service_provider_config(mut self, config: ServiceProviderConfig) -> Self {
        // RFC 9865 §4: the pagination of the config gives the page sizes.
        let pagination = config.pagination.as_ref();
        if let Some((default, max)) = pagination
            .and_then(|pagination| pagination.default_page_size.zip(pagination.max_page_size))
        {
            self.page_sizes = PageSizes::new(default, max);
        }
        self.config = config;
        self
    }

    /// Sets the rule that compares user names ([RFC 7644 §5]). The default
    /// is [`UsernameCaseMapped`].
    ///
    /// [RFC 7644 §5]: https://www.rfc-editor.org/rfc/rfc7644#section-5
    #[must_use]
    pub fn comparison(
        mut self,
        comparison: impl UserNameComparison + Send + Sync + 'static,
    ) -> Self {
        self.comparison = Box::new(comparison);
        self
    }

    /// Sets the definition of the users: their resource type and schemas.
    /// The default is [`ResourceDefinition::user`].
    #[must_use]
    pub fn user_definition(mut self, definition: ResourceDefinition) -> Self {
        self.user_definition = definition;
        self
    }

    /// Sets the definition of the groups: their resource type and schemas.
    /// The default is [`ResourceDefinition::group`].
    #[must_use]
    pub fn group_definition(mut self, definition: ResourceDefinition) -> Self {
        self.group_definition = definition;
        self
    }

    /// Sets the maximum size of a request body, in bytes.
    #[must_use]
    pub fn max_body_bytes(mut self, max_body_bytes: usize) -> Self {
        self.max_body_bytes = max_body_bytes;
        self
    }

    /// Returns the axum router.
    pub fn into_router(self) -> Router {
        Router::new()
            .route(
                "/ServiceProviderConfig",
                get(service_provider_config::<U, G>),
            )
            .route(
                "/ResourceTypes",
                get(discovery::list_the_resource_types::<U, G>),
            )
            .route(
                "/ResourceTypes/{id}",
                get(discovery::get_a_resource_type::<U, G>),
            )
            .route("/Schemas", get(discovery::list_the_schemas::<U, G>))
            .route("/Schemas/{id}", get(discovery::get_a_schema::<U, G>))
            .route(
                "/Users",
                get(users::list_the_users::<U, G>).post(users::create_a_user::<U, G>),
            )
            .route(
                "/Users/{id}",
                get(users::get_a_user::<U, G>)
                    .put(users::replace_a_user::<U, G>)
                    .patch(users::patch_a_user::<U, G>)
                    .delete(users::delete_a_user::<U, G>),
            )
            .route(
                "/Groups",
                get(groups::list_the_groups::<U, G>).post(groups::create_a_group::<U, G>),
            )
            .route(
                "/Groups/{id}",
                get(groups::get_a_group::<U, G>)
                    .put(groups::replace_a_group::<U, G>)
                    .patch(groups::patch_a_group::<U, G>)
                    .delete(groups::delete_a_group::<U, G>),
            )
            // RFC 7644 §3.11 and Table 9 of §3.12: 501 for a feature that
            // the router does not serve.
            .route("/Me", any(message::not_implemented))
            .route("/Bulk", any(message::not_implemented))
            .route("/.search", any(message::not_implemented))
            .route("/Users/.search", any(message::not_implemented))
            .route("/Groups/.search", any(message::not_implemented))
            .fallback(message::not_found)
            .layer(map_response(message::method_not_allowed))
            .layer(DefaultBodyLimit::max(self.max_body_bytes))
            .with_state(Arc::new(self))
    }

    // Returns the representation of a resource, with the "meta" attributes
    // that the router assigns (RFC 7643 §3.1), and its location.
    fn located(
        &self,
        resource: &impl serde::Serialize,
        definition: &ResourceDefinition,
        projection: &Projection,
    ) -> Result<(Value, String), Error> {
        let mut resource =
            serde_json::to_value(resource).map_err(|error| Error::Backend(Box::new(error)))?;
        let resource_type = definition.resource_type();
        let id = resource
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Backend("the store gave a resource without id".into()))?;
        let location = format!("{}{}/{id}", self.base_url, resource_type.endpoint);
        if let Some(members) = resource.as_object_mut() {
            let meta = members
                .entry("meta")
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(meta) = meta.as_object_mut() {
                meta.insert("resourceType".into(), resource_type.name.clone().into());
                meta.insert("location".into(), location.clone().into());
            }
        }
        // RFC 7644 §3.9: the "attributes" and "excludedAttributes" parameters
        // apply to every answer that holds a resource.
        let resource = projection.apply(&resource, definition.core(), definition.extensions());
        Ok((resource, location))
    }
}

async fn service_provider_config<U, G>(State(router): State<Arc<ScimRouter<U, G>>>) -> Response
where
    U: ScimUserStore + Send + 'static,
    G: ScimGroupStore + Send + 'static,
{
    message::scim_json(StatusCode::OK, &router.config)
}

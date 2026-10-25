//! The HTTP adapter: a service that serves the SCIM endpoints of
//! [RFC 7644 §3.2] with the request and response types of the `http` crate.
//!
//! [RFC 7644 §3.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.2

use std::sync::Arc;

use bytes::Bytes;
use http::{Method, Request, Response, StatusCode, header};
use serde_json::Value;

mod discovery;
mod groups;
mod message;
mod route;
#[cfg(feature = "tower")]
mod tower;
mod users;

#[cfg(feature = "tower")]
pub use tower::ScimBody;

use self::message::{parameters, scim_error, scim_json};
use self::route::Route;
use crate::{
    Error, PageSizes, Projection, ResourceDefinition, ScimGroupStore, ScimUserStore,
    ServiceProviderConfig, UserNameComparison, UsernameCaseMapped,
};

/// A service that serves the users and groups of two stores over HTTP,
/// with the discovery endpoints of [RFC 7644 §4].
///
/// The service takes a request of the `http` crate and returns a response,
/// so any HTTP framework can call it. The application mounts it under its
/// own path prefix, such as `/scim/v2`, and gives it the path that follows
/// the prefix. It does not authenticate the requests: the application does,
/// before it calls [`ScimService::handle`].
///
/// A clone shares the configuration of the original, and holds a clone of
/// each store. With the `tower` feature, the service is a `tower` service,
/// which the frameworks built on `tower` mount as it is.
///
/// # Examples
///
/// ```
/// # use scim2_rfc::{Error, Group, ListQuery, Listed, PreparedUser, ResourceId, ScimUser};
/// # use scim2_rfc::{ScimGroupStore, ScimUserStore};
/// # struct Users;
/// # impl ScimUserStore for Users {
/// #     async fn get(&self, _: &ResourceId) -> Result<Option<ScimUser>, Error> { Ok(None) }
/// #     async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> { Ok(Listed::All(Vec::new())) }
/// #     async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
/// #         let mut user = prepared.user;
/// #         user.id = Some(ResourceId::parse("2819c223")?);
/// #         Ok(user)
/// #     }
/// #     async fn replace(&self, id: &ResourceId, _: PreparedUser) -> Result<ScimUser, Error> { Err(Error::NotFound(id.as_str().into())) }
/// #     async fn delete(&self, id: &ResourceId) -> Result<(), Error> { Err(Error::NotFound(id.as_str().into())) }
/// # }
/// # struct Groups;
/// # impl ScimGroupStore for Groups {
/// #     async fn get(&self, _: &ResourceId) -> Result<Option<Group>, Error> { Ok(None) }
/// #     async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> { Ok(Listed::All(Vec::new())) }
/// #     async fn create(&self, group: Group) -> Result<Group, Error> { Ok(group) }
/// #     async fn replace(&self, id: &ResourceId, _: Group) -> Result<Group, Error> { Err(Error::NotFound(id.as_str().into())) }
/// #     async fn delete(&self, id: &ResourceId) -> Result<(), Error> { Err(Error::NotFound(id.as_str().into())) }
/// # }
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// use scim2_rfc::ScimService;
/// use scim2_rfc::bytes::Bytes;
/// use scim2_rfc::http::{Request, StatusCode, header};
///
/// // `Users` and `Groups` are the stores of the application.
/// let service = ScimService::new(Users, Groups, "https://example.com/scim/v2");
/// let request = Request::post("/Users")
///     .header(header::CONTENT_TYPE, "application/scim+json")
///     .body(Bytes::from(r#"{"userName":"bjensen"}"#))?;
///
/// let response = service.handle(request).await;
///
/// assert_eq!(response.status(), StatusCode::CREATED);
/// assert_eq!(
///     response.headers()[header::LOCATION],
///     "https://example.com/scim/v2/Users/2819c223"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [RFC 7644 §4]: https://www.rfc-editor.org/rfc/rfc7644#section-4
pub struct ScimService<U, G> {
    users: U,
    groups: G,
    settings: Arc<Settings>,
}

// The configuration of a service, which its clones share.
#[derive(Clone)]
struct Settings {
    base_url: String,
    user_definition: ResourceDefinition,
    group_definition: ResourceDefinition,
    comparison: SharedComparison,
    config: ServiceProviderConfig,
    max_body_bytes: usize,
    page_sizes: PageSizes,
}

// A rule that compares user names, which the clones of a service share.
#[derive(Clone)]
struct SharedComparison(Arc<dyn UserNameComparison + Send + Sync>);

impl UserNameComparison for SharedComparison {
    fn key(&self, user_name: &crate::UserName) -> Result<crate::UserNameKey, Error> {
        self.0.key(user_name)
    }
}

/// The default maximum size of a request body: 1 MiB, the size of the
/// example of [RFC 7644 §3.7.4].
///
/// [RFC 7644 §3.7.4]: https://www.rfc-editor.org/rfc/rfc7644#section-3.7.4
pub const MAX_SCIM_BODY_BYTES: usize = 1_048_576;

impl<U, G> ScimService<U, G> {
    /// Creates a service on two stores. `base_url` is the URL under which the
    /// application serves the endpoints, such as `https://example.com/scim/v2`.
    /// The answers give the locations of the resources under it.
    pub fn new(users: U, groups: G, base_url: &str) -> Self {
        Self {
            users,
            groups,
            settings: Arc::new(Settings {
                base_url: base_url.trim_end_matches('/').to_owned(),
                user_definition: ResourceDefinition::user(),
                group_definition: ResourceDefinition::group(),
                comparison: SharedComparison(Arc::new(UsernameCaseMapped)),
                config: ServiceProviderConfig::new(Vec::new(), PageSizes::new(100, 1000)),
                max_body_bytes: MAX_SCIM_BODY_BYTES,
                page_sizes: PageSizes::new(100, 1000),
            }),
        }
    }

    /// Sets the configuration that `GET /ServiceProviderConfig` returns. Its
    /// pagination, when it gives both page sizes, sets the page sizes of the
    /// lists.
    #[must_use]
    pub fn service_provider_config(mut self, config: ServiceProviderConfig) -> Self {
        let settings = Arc::make_mut(&mut self.settings);
        // RFC 9865 §4: the pagination of the config gives the page sizes.
        let pagination = config.pagination.as_ref();
        if let Some((default, max)) = pagination
            .and_then(|pagination| pagination.default_page_size.zip(pagination.max_page_size))
        {
            settings.page_sizes = PageSizes::new(default, max);
        }
        settings.config = config;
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
        Arc::make_mut(&mut self.settings).comparison = SharedComparison(Arc::new(comparison));
        self
    }

    /// Sets the definition of the users: their resource type and schemas.
    /// The default is [`ResourceDefinition::user`].
    #[must_use]
    pub fn user_definition(mut self, definition: ResourceDefinition) -> Self {
        Arc::make_mut(&mut self.settings).user_definition = definition;
        self
    }

    /// Sets the definition of the groups: their resource type and schemas.
    /// The default is [`ResourceDefinition::group`].
    #[must_use]
    pub fn group_definition(mut self, definition: ResourceDefinition) -> Self {
        Arc::make_mut(&mut self.settings).group_definition = definition;
        self
    }

    /// Sets the maximum size of a request body, in bytes. The default is
    /// [`MAX_SCIM_BODY_BYTES`].
    #[must_use]
    pub fn max_body_bytes(mut self, max_body_bytes: usize) -> Self {
        Arc::make_mut(&mut self.settings).max_body_bytes = max_body_bytes;
        self
    }

    /// Returns the maximum size of a request body, in bytes, that
    /// [`ScimService::max_body_bytes`] sets. A framework that reads the body
    /// can stop one byte over this limit: the service then answers the SCIM
    /// error 413.
    pub fn body_limit(&self) -> usize {
        self.settings.max_body_bytes
    }
}

impl<U, G> Clone for ScimService<U, G>
where
    U: Clone,
    G: Clone,
{
    fn clone(&self) -> Self {
        Self {
            users: self.users.clone(),
            groups: self.groups.clone(),
            settings: Arc::clone(&self.settings),
        }
    }
}

impl<U: ScimUserStore, G: ScimGroupStore> ScimService<U, G> {
    /// Answers a request whose path follows the prefix under which the
    /// application mounts the service, such as `/Users/2819c223`.
    ///
    /// Each error is a SCIM error response ([RFC 7644 §3.12]): 404 for an
    /// unknown path, 405 for a method that the path does not accept, 413 for
    /// a body over the limit, and 501 for `/Me`, `/Bulk` and the searches
    /// with POST, which the service does not serve.
    ///
    /// [RFC 7644 §3.12]: https://www.rfc-editor.org/rfc/rfc7644#section-3.12
    pub async fn handle(&self, request: Request<Bytes>) -> Response<Bytes> {
        let Some(route) = Route::of(request.uri().path()) else {
            return message::not_found();
        };
        if route == Route::NotImplemented {
            return message::not_implemented();
        }
        if !route.methods().contains(request.method()) {
            return message::method_not_allowed(route.methods());
        }
        let parameters = parameters(request.uri().query());
        let body = request.body();
        let method = request.method();
        match route {
            Route::ServiceProviderConfig => scim_json(StatusCode::OK, &self.settings.config),
            Route::ResourceTypes => self.list_the_resource_types(&parameters),
            Route::ResourceType(id) => self.get_a_resource_type(&id),
            Route::Schemas => self.list_the_schemas(&parameters),
            Route::Schema(id) => self.get_a_schema(&id),
            Route::Users if method == Method::POST => self.create_a_user(&parameters, body).await,
            Route::Users => self.list_the_users(&parameters).await,
            Route::User(id) => self.serve_a_user(method, &id, &parameters, body).await,
            Route::Groups if method == Method::POST => self.create_a_group(&parameters, body).await,
            Route::Groups => self.list_the_groups(&parameters).await,
            Route::Group(id) => self.serve_a_group(method, &id, &parameters, body).await,
            Route::NotImplemented => message::not_implemented(),
        }
    }
}

impl<U, G> ScimService<U, G> {
    // Returns the representation of a resource, with the "meta" attributes
    // that the service assigns (RFC 7643 §3.1), and its location.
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
        let location = format!("{}{}/{id}", self.settings.base_url, resource_type.endpoint);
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

// Returns the answer of a request that gives a resource: `status`, with the
// location of the resource in `header`, or the SCIM error.
fn answer(
    result: Result<(Value, String), Error>,
    status: StatusCode,
    header: header::HeaderName,
) -> Response<Bytes> {
    match result {
        Ok((resource, location)) => message::located(status, &resource, &location, header),
        Err(error) => scim_error(&error),
    }
}

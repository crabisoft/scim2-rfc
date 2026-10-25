//! The transports that carry a request to a `ScimService`: a direct call,
//! and the three frameworks of the examples, which mount the service under
//! a path prefix.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use http_body_util::BodyExt;
use scim2_rfc::bytes::Bytes;
use scim2_rfc::http::{Request, Response};
use scim2_rfc::{ScimGroupStore, ScimService, ScimUserStore};
use tower::ServiceExt;

#[path = "../../examples/actix_web/scim.rs"]
mod actix_web_scim;
#[path = "../../examples/warp/scim.rs"]
mod warp_scim;

/// The path under which the frameworks mount the service.
pub(crate) const PREFIX: &str = "/scim/v2";

type Failure = Box<dyn std::error::Error>;
type Sent = Pin<Box<dyn Future<Output = Result<Response<Bytes>, Failure>>>>;

/// A server that answers the requests that a test sends.
pub(crate) struct Server {
    name: &'static str,
    send: Box<dyn Fn(Request<Bytes>) -> Sent>,
}

/// The transports, by name.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Transport {
    Direct,
    Axum,
    ActixWeb,
    Warp,
}

impl Server {
    /// Returns a server that calls `ScimService::handle` without HTTP.
    pub(crate) fn direct<U, G>(service: ScimService<U, G>) -> Self
    where
        U: ScimUserStore + 'static,
        G: ScimGroupStore + 'static,
    {
        let service = Rc::new(service);
        Self {
            name: "direct",
            send: Box::new(move |request| {
                let service = Rc::clone(&service);
                Box::pin(async move { Ok(service.handle(request).await) })
            }),
        }
    }

    /// Returns a server that mounts the service in an axum router, as a tower
    /// service.
    pub(crate) fn axum<U, G>(service: ScimService<U, G>) -> Self
    where
        U: ScimUserStore + Clone + Send + Sync + 'static,
        G: ScimGroupStore + Clone + Send + Sync + 'static,
    {
        let router = axum::Router::new().nest_service(PREFIX, service);
        Self {
            name: "axum",
            send: Box::new(move |request| {
                let router = router.clone();
                Box::pin(async move {
                    let request = prefixed(request)?.map(axum::body::Body::from);
                    let response = router.oneshot(request).await?;
                    let (parts, body) = response.into_parts();
                    Ok(Response::from_parts(
                        parts,
                        body.collect().await?.to_bytes(),
                    ))
                })
            }),
        }
    }

    /// Returns a server that mounts the service in a warp filter.
    pub(crate) fn warp<U, G>(service: ScimService<U, G>) -> Self
    where
        U: ScimUserStore + Send + Sync + 'static,
        G: ScimGroupStore + Send + Sync + 'static,
    {
        let filter = warp_scim::scim_filter(PREFIX, service);
        Self {
            name: "warp",
            send: Box::new(move |request| {
                let filter = filter.clone();
                Box::pin(async move {
                    let request = prefixed(request)?;
                    let mut test = warp::test::request()
                        .method(request.method().as_str())
                        .path(&request.uri().to_string());
                    for (name, value) in request.headers() {
                        test = test.header(name, value);
                    }
                    Ok(test.body(request.into_body()).reply(&filter).await)
                })
            }),
        }
    }

    /// Returns a server that mounts the service in an actix-web scope. It
    /// runs on the actix runtime only.
    pub(crate) async fn actix_web<U, G>(service: ScimService<U, G>) -> Self
    where
        U: ScimUserStore + 'static,
        G: ScimGroupStore + 'static,
    {
        let app = actix_web::test::init_service(
            actix_web::App::new().service(actix_web_scim::scim_scope(PREFIX, service)),
        )
        .await;
        let app = Rc::new(app);
        Self {
            name: "actix-web",
            send: Box::new(move |request| {
                let app = Rc::clone(&app);
                Box::pin(async move {
                    let request = prefixed(request)?;
                    let mut test = actix_web::test::TestRequest::default()
                        .method(request.method().as_str().parse()?)
                        .uri(&request.uri().to_string());
                    for (name, value) in request.headers() {
                        test = test.insert_header((name.as_str(), value.as_bytes()));
                    }
                    let response = actix_web::test::call_service(
                        &app,
                        test.set_payload(request.into_body()).to_request(),
                    )
                    .await;
                    let mut answer = Response::builder().status(response.status().as_u16());
                    for (name, value) in response.headers() {
                        answer = answer.header(name.as_str(), value.as_bytes());
                    }
                    let body = actix_web::test::read_body(response).await;
                    Ok(answer.body(body)?)
                })
            }),
        }
    }

    /// Returns the name of the transport.
    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    /// Sends a request whose path does not hold the prefix of the mount.
    pub(crate) async fn send(&self, request: Request<Bytes>) -> Result<Response<Bytes>, Failure> {
        (self.send)(request).await
    }
}

impl Transport {
    /// Returns a server of this transport. The actix-web transport runs on
    /// the actix runtime only.
    pub(crate) async fn serve<U, G>(self, service: ScimService<U, G>) -> Server
    where
        U: ScimUserStore + Clone + Send + Sync + 'static,
        G: ScimGroupStore + Clone + Send + Sync + 'static,
    {
        match self {
            Self::Direct => Server::direct(service),
            Self::Axum => Server::axum(service),
            Self::ActixWeb => Server::actix_web(service).await,
            Self::Warp => Server::warp(service),
        }
    }
}

// Returns the request with the prefix of the mount in its path.
fn prefixed(request: Request<Bytes>) -> Result<Request<Bytes>, Failure> {
    let (mut parts, body) = request.into_parts();
    parts.uri = format!("{PREFIX}{}", parts.uri).parse()?;
    Ok(Request::from_parts(parts, body))
}

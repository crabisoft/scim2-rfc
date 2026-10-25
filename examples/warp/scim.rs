//! Serves a `ScimService` with warp.

use std::sync::Arc;

use futures_util::{Stream, StreamExt};
use scim2_rfc::bytes::{Buf, Bytes, BytesMut};
use scim2_rfc::{ScimGroupStore, ScimService, ScimUserStore, http};
use warp::Filter;
use warp::filters::path::FullPath;

/// Returns a filter that serves `service` under `prefix`, such as
/// `/scim/v2`.
pub(crate) fn scim_filter<U, G>(
    prefix: &str,
    service: ScimService<U, G>,
) -> impl Filter<Extract = (http::Response<Bytes>,), Error = warp::Rejection> + Clone
where
    U: ScimUserStore + Send + Sync + 'static,
    G: ScimGroupStore + Send + Sync + 'static,
{
    let service = Arc::new(service);
    let prefix: Arc<str> = Arc::from(prefix);
    let query = warp::query::raw().or(warp::any().map(String::new)).unify();
    warp::method()
        .and(warp::path::full())
        .and(query)
        .and(warp::header::headers_cloned())
        .and(warp::body::stream())
        .and_then(
            move |method, path: FullPath, query: String, headers, body| {
                let service = Arc::clone(&service);
                let prefix = Arc::clone(&prefix);
                async move {
                    let Some(path) = path.as_str().strip_prefix(&*prefix) else {
                        return Err(warp::reject::not_found());
                    };
                    let uri = match query.as_str() {
                        "" => path.to_owned(),
                        query => format!("{path}?{query}"),
                    };
                    let body = read(body, service.body_limit()).await;
                    let mut request = http::Request::builder().method(method).uri(uri);
                    if let Some(request_headers) = request.headers_mut() {
                        *request_headers = headers;
                    }
                    match (body, request) {
                        (Some(body), request) => match request.body(body) {
                            Ok(request) => Ok(service.handle(request).await),
                            Err(_) => Ok(bad_request()),
                        },
                        (None, _) => Ok(bad_request()),
                    }
                }
            },
        )
}

// Reads the body, up to one byte over the limit of the service: the service
// then answers a SCIM error 413 for a body over its limit.
async fn read(
    body: impl Stream<Item = Result<impl Buf, warp::Error>>,
    limit: usize,
) -> Option<Bytes> {
    let limit = limit.saturating_add(1);
    let mut body = std::pin::pin!(body);
    let mut read = BytesMut::new();
    while let Some(chunk) = body.next().await {
        let mut chunk = chunk.ok()?;
        while chunk.has_remaining() && read.len() < limit {
            let piece = chunk.chunk();
            let taken = piece.len().min(limit - read.len());
            read.extend_from_slice(piece.get(..taken)?);
            chunk.advance(taken);
        }
        if read.len() >= limit {
            break;
        }
    }
    Some(read.freeze())
}

fn bad_request() -> http::Response<Bytes> {
    let mut response = http::Response::new(Bytes::new());
    *response.status_mut() = http::StatusCode::BAD_REQUEST;
    response
}

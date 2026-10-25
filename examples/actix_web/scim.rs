//! Serves a `ScimService` with actix-web.
//!
//! actix-web 4 has its own HTTP types: the request is copied to the types of
//! the `http` crate, and the response is copied back.

use actix_web::http::StatusCode;
use actix_web::http::header::{HeaderName, HeaderValue};
use actix_web::{HttpRequest, HttpResponse, web};
use futures_util::StreamExt;
use scim2_rfc::bytes::{Bytes, BytesMut};
use scim2_rfc::{ScimGroupStore, ScimService, ScimUserStore, http};

// The service, and the path prefix under which the scope serves it.
struct Mounted<U, G> {
    prefix: String,
    service: ScimService<U, G>,
}

/// Returns a scope that serves `service` under `prefix`, such as `/scim/v2`.
pub(crate) fn scim_scope<U, G>(prefix: &str, service: ScimService<U, G>) -> actix_web::Scope
where
    U: ScimUserStore + 'static,
    G: ScimGroupStore + 'static,
{
    let mounted = Mounted {
        prefix: prefix.to_owned(),
        service,
    };
    web::scope(prefix)
        .app_data(web::Data::new(mounted))
        .default_service(web::to(serve::<U, G>))
}

async fn serve<U, G>(
    request: HttpRequest,
    payload: web::Payload,
    mounted: web::Data<Mounted<U, G>>,
) -> HttpResponse
where
    U: ScimUserStore + 'static,
    G: ScimGroupStore + 'static,
{
    let Ok(request) = to_http(
        &request,
        &mounted.prefix,
        read(payload, &mounted.service).await,
    ) else {
        return HttpResponse::BadRequest().finish();
    };
    from_http(mounted.service.handle(request).await)
}

// Reads the body, up to one byte over the limit of the service: the service
// then answers a SCIM error 413 for a body over its limit.
async fn read<U, G>(mut payload: web::Payload, service: &ScimService<U, G>) -> Option<Bytes> {
    let limit = service.body_limit().saturating_add(1);
    let mut body = BytesMut::new();
    while let Some(chunk) = payload.next().await {
        let chunk = chunk.ok()?;
        let room = limit.saturating_sub(body.len());
        body.extend_from_slice(chunk.get(..room.min(chunk.len()))?);
        if body.len() >= limit {
            break;
        }
    }
    Some(body.freeze())
}

fn to_http(
    request: &HttpRequest,
    prefix: &str,
    body: Option<Bytes>,
) -> Result<http::Request<Bytes>, Box<dyn std::error::Error>> {
    let body = body.ok_or("the body cannot be read")?;
    let path = request.path().strip_prefix(prefix).unwrap_or_default();
    let uri = match request.query_string() {
        "" => path.to_owned(),
        query => format!("{path}?{query}"),
    };
    let mut builder = http::Request::builder()
        .method(request.method().as_str())
        .uri(uri);
    for (name, value) in request.headers() {
        builder = builder.header(name.as_str(), value.as_bytes());
    }
    Ok(builder.body(body)?)
}

fn from_http(response: http::Response<Bytes>) -> HttpResponse {
    let (parts, body) = response.into_parts();
    let status =
        StatusCode::from_u16(parts.status.as_u16()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut answer = HttpResponse::build(status);
    for (name, value) in &parts.headers {
        let name = HeaderName::from_bytes(name.as_str().as_bytes());
        let value = HeaderValue::from_bytes(value.as_bytes());
        if let (Ok(name), Ok(value)) = (name, value) {
            answer.append_header((name, value));
        }
    }
    answer.body(body)
}

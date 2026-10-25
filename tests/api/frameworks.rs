//! The frameworks of the examples serve the service as it answers without
//! HTTP: the body limit gives the SCIM error 413 through each of them.

use scim2_rfc::ScimService;
use scim2_rfc::bytes::Bytes;
use scim2_rfc::http::{Method, Request, StatusCode, header};
use serde_json::Value;

use crate::support::{Groups, Users};
use crate::transport::{Server, Transport};

// `{"userName":"a"}` has 16 bytes.
const LIMIT: usize = 16;

async fn create(
    server: &Server,
    body: &str,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/Users")
        .header(header::CONTENT_TYPE, "application/scim+json")
        .body(Bytes::from(body.to_owned()))?;
    let response = server.send(request).await?;
    let status = response.status();
    Ok((status, serde_json::from_slice(response.body())?))
}

// Returns why the body limit does not hold through `transport`, if it does
// not.
async fn limit_failures(transport: Transport) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let service = ScimService::new(
        Users::default(),
        Groups::default(),
        "https://example.com/scim/v2",
    )
    .max_body_bytes(LIMIT);
    let server = transport.serve(service).await;
    let mut failures = Vec::new();

    let (at_limit, _) = create(&server, r#"{"userName":"a"}"#).await?;
    let (over_limit, error) = create(&server, r#"{"userName":"ab"}"#).await?;

    if at_limit != StatusCode::CREATED {
        failures.push(format!(
            "{}: a body at the limit gives {at_limit}",
            server.name()
        ));
    }
    // RFC 7644 §3.12: the error is a SCIM error, with its status.
    if over_limit != StatusCode::PAYLOAD_TOO_LARGE || error.get("status") != Some(&"413".into()) {
        failures.push(format!(
            "{}: a body over the limit gives {over_limit}: {error}",
            server.name()
        ));
    }
    Ok(failures)
}

#[tokio::test]
async fn answers_a_scim_error_413_through_each_framework() -> Result<(), Box<dyn std::error::Error>>
{
    let mut failures = Vec::new();
    for transport in [Transport::Direct, Transport::Axum, Transport::Warp] {
        failures.append(&mut limit_failures(transport).await?);
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

// actix-web runs its services on its own runtime.
#[actix_web::test]
async fn answers_a_scim_error_413_through_actix_web() -> Result<(), Box<dyn std::error::Error>> {
    let failures = limit_failures(Transport::ActixWeb).await?;

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[tokio::test]
async fn stops_reading_an_endless_body_at_the_limit_as_a_tower_service()
-> Result<(), Box<dyn std::error::Error>> {
    use futures_util::stream;
    use http_body_util::{BodyExt, StreamBody};
    use scim2_rfc::http_body::Frame;
    use tower::ServiceExt;

    let service = ScimService::new(
        Users::default(),
        Groups::default(),
        "https://example.com/scim/v2",
    )
    .max_body_bytes(LIMIT);
    let endless =
        stream::repeat_with(|| Ok::<_, std::io::Error>(Frame::data(Bytes::from_static(b" "))));
    let request = Request::builder()
        .method(Method::POST)
        .uri("/Users")
        .body(StreamBody::new(endless))?;

    let response = service.oneshot(request).await?;

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let error: Value = serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
    assert_eq!(error.get("status"), Some(&"413".into()));
    Ok(())
}

#[tokio::test]
async fn answers_a_scim_error_400_to_a_body_that_fails_as_a_tower_service()
-> Result<(), Box<dyn std::error::Error>> {
    use futures_util::stream;
    use http_body_util::{BodyExt, StreamBody};
    use scim2_rfc::http_body::Frame;
    use tower::ServiceExt;

    let service = ScimService::new(
        Users::default(),
        Groups::default(),
        "https://example.com/scim/v2",
    );
    let failing = stream::iter([Err::<Frame<Bytes>, _>(std::io::Error::other(
        "the connection is closed",
    ))]);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/Users")
        .body(StreamBody::new(failing))?;

    let response = service.oneshot(request).await?;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
    assert_eq!(error.get("scimType"), Some(&"invalidSyntax".into()));
    Ok(())
}

#[tokio::test]
async fn gives_the_exact_size_and_the_end_of_the_body_as_a_tower_service()
-> Result<(), Box<dyn std::error::Error>> {
    use http_body_util::BodyExt;
    use scim2_rfc::http_body::Body;
    use tower::ServiceExt;

    let service = ScimService::new(
        Users::default(),
        Groups::default(),
        "https://example.com/scim/v2",
    );
    let request = Request::builder()
        .uri("/ServiceProviderConfig")
        .body(http_body_util::Empty::<Bytes>::new())?;

    let mut body = service.oneshot(request).await?.into_body();
    let size = body.size_hint().exact();
    let ended_before = body.is_end_stream();
    let frame = body.frame().await.ok_or("no frame")??;
    let read = frame.into_data().map_err(|_| "not data")?.len() as u64;

    assert!(read > 0);
    assert_eq!(size, Some(read));
    assert!(!ended_before);
    assert!(body.is_end_stream());
    Ok(())
}

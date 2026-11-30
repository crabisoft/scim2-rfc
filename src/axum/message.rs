use ::axum::body::Bytes;
use ::axum::extract::rejection::BytesRejection;
use ::axum::http::{HeaderName, HeaderValue, StatusCode, header};
use ::axum::response::{IntoResponse, Response};
use serde_json::Value;

use std::collections::HashMap;

use crate::{
    Error, ListQuery, PageQuery, PageSizes, Projection, ResourceDefinition, ScimErrorResponse,
    UserNameComparison,
};

// Returns a SCIM response with the location of its resource in `header`:
// "Location" for a creation (RFC 7644 §3.3), "Content-Location" otherwise
// (RFC 7643 §3.1).
pub(super) fn located(
    status: StatusCode,
    resource: &Value,
    location: &str,
    header: HeaderName,
) -> Response {
    let mut response = scim_json(status, resource);
    // Not in RFC 7644, which asks to percent-encode URLs (§1.2): the location
    // holds the id as the store issues it, without encoding, and an id with
    // a character outside visible ASCII gives no location header
    // (conformance: create-with-an-id-to-encode).
    if let Ok(location) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header, location);
    }
    response
}

// Reads a request body as JSON. A body over the limit gives
// PayloadTooLarge, with the limit: RFC 7644 §3.7.4 asks for it in the body
// of a 413 response.
pub(super) fn read_json(body: Result<Bytes, BytesRejection>, limit: usize) -> Result<Value, Error> {
    let body = body.map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Error::PayloadTooLarge(format!("the body exceeds the limit of {limit} bytes"))
        } else {
            Error::InvalidSyntax(rejection.body_text())
        }
    })?;
    serde_json::from_slice(&body).map_err(|error| Error::InvalidSyntax(error.to_string()))
}

/// The media type of SCIM messages ([RFC 7644 §8.1]).
///
/// [RFC 7644 §8.1]: https://www.rfc-editor.org/rfc/rfc7644#section-8.1
const SCIM_JSON: &str = "application/scim+json";

// Returns a SCIM response with a JSON body.
pub(super) fn scim_json(status: StatusCode, body: &impl serde::Serialize) -> Response {
    match serde_json::to_vec(body) {
        Ok(bytes) => (status, [(header::CONTENT_TYPE, SCIM_JSON)], bytes).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(header::CONTENT_TYPE, SCIM_JSON)],
        )
            .into_response(),
    }
}

// Returns the SCIM error response of an error (RFC 7644 §3.12).
pub(super) fn scim_error(error: &Error) -> Response {
    let body = ScimErrorResponse::from(error);
    let status = StatusCode::from_u16(body.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    scim_json(status, &body)
}

// Reads the query parameters of a list request (RFC 7644 §3.4.2).
pub(super) fn list_query(
    parameters: &HashMap<String, String>,
    page_sizes: PageSizes,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<ListQuery, Error> {
    let parameter = |name: &str| parameters.get(name).map(String::as_str);
    let number = |name: &str| {
        parameter(name)
            .map(|text| {
                text.parse::<i64>()
                    .map_err(|_| Error::InvalidValue(format!("{name} is not an integer")))
            })
            .transpose()
    };
    let page = PageQuery::new(number("startIndex")?, number("count")?, page_sizes);
    ListQuery::new(
        parameter("filter"),
        parameter("sortBy"),
        parameter("sortOrder"),
        page,
        definition,
        comparison,
    )
}

pub(super) async fn not_implemented() -> Response {
    let error = ScimErrorResponse::new(501, None, "the service provider does not serve this path");
    scim_json(StatusCode::NOT_IMPLEMENTED, &error)
}

pub(super) async fn not_found() -> Response {
    let error = ScimErrorResponse::new(404, None, "no endpoint has this path");
    scim_json(StatusCode::NOT_FOUND, &error)
}

// Gives a SCIM error body to the 405 answer of a path that does not accept
// the method, and keeps its "Allow" header.
pub(super) async fn method_not_allowed(response: Response) -> Response {
    if response.status() != StatusCode::METHOD_NOT_ALLOWED {
        return response;
    }
    let error = ScimErrorResponse::new(405, None, "the path does not accept this method");
    let mut answer = scim_json(StatusCode::METHOD_NOT_ALLOWED, &error);
    if let Some(allow) = response.headers().get(header::ALLOW) {
        answer.headers_mut().insert(header::ALLOW, allow.clone());
    }
    answer
}

// Reads the "attributes" and "excludedAttributes" parameters (RFC 7644 §3.9).
pub(super) fn projection(parameters: &HashMap<String, String>) -> Result<Projection, Error> {
    Projection::new(
        parameters.get("attributes").map(String::as_str),
        parameters.get("excludedAttributes").map(String::as_str),
    )
}

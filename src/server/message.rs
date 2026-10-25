use std::collections::HashMap;

use bytes::Bytes;
use http::header::{self, HeaderName, HeaderValue};
use http::{Method, Response, StatusCode};
use serde_json::Value;

use crate::{
    Error, ListQuery, PageQuery, PageSizes, Projection, ResourceDefinition, ScimErrorResponse,
    UserNameComparison,
};

/// The media type of SCIM messages ([RFC 7644 §8.1]).
///
/// [RFC 7644 §8.1]: https://www.rfc-editor.org/rfc/rfc7644#section-8.1
const SCIM_JSON: &str = "application/scim+json";

// The query parameters of a request, by name. A parameter given twice keeps
// its last value.
pub(super) type Parameters = HashMap<String, String>;

// Reads the query parameters of a request URI.
pub(super) fn parameters(query: Option<&str>) -> Parameters {
    form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .into_owned()
        .collect()
}

// Returns a response with a status and a body.
pub(super) fn response(status: StatusCode, body: Bytes) -> Response<Bytes> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
}

// Returns a SCIM response with a JSON body.
pub(super) fn scim_json(status: StatusCode, body: &impl serde::Serialize) -> Response<Bytes> {
    let (status, body) = match serde_json::to_vec(body) {
        Ok(bytes) => (status, Bytes::from(bytes)),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Bytes::new()),
    };
    let mut response = response(status, body);
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(SCIM_JSON));
    response
}

// Returns a SCIM response with the location of its resource in `header`:
// "Location" for a creation (RFC 7644 §3.3), "Content-Location" otherwise
// (RFC 7643 §3.1).
pub(super) fn located(
    status: StatusCode,
    resource: &Value,
    location: &str,
    header: HeaderName,
) -> Response<Bytes> {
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

// Returns the SCIM error response of an error (RFC 7644 §3.12).
pub(super) fn scim_error(error: &Error) -> Response<Bytes> {
    let body = ScimErrorResponse::from(error);
    let status = StatusCode::from_u16(body.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    scim_json(status, &body)
}

// Reads a request body as JSON. A body over the limit gives
// PayloadTooLarge, with the limit: RFC 7644 §3.7.4 asks for it in the body
// of a 413 response.
pub(super) fn read_json(body: &[u8], limit: usize) -> Result<Value, Error> {
    if body.len() > limit {
        return Err(Error::PayloadTooLarge(format!(
            "the body exceeds the limit of {limit} bytes"
        )));
    }
    serde_json::from_slice(body).map_err(|error| Error::InvalidSyntax(error.to_string()))
}

// Reads the query parameters of a list request (RFC 7644 §3.4.2).
pub(super) fn list_query(
    parameters: &Parameters,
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

// Reads the "attributes" and "excludedAttributes" parameters (RFC 7644 §3.9).
pub(super) fn projection(parameters: &Parameters) -> Result<Projection, Error> {
    Projection::new(
        parameters.get("attributes").map(String::as_str),
        parameters.get("excludedAttributes").map(String::as_str),
    )
}

// RFC 7644 §3.11 and Table 9 of §3.12: 501 for a feature that the service
// does not serve.
pub(super) fn not_implemented() -> Response<Bytes> {
    let error = ScimErrorResponse::new(501, None, "the service provider does not serve this path");
    scim_json(StatusCode::NOT_IMPLEMENTED, &error)
}

pub(super) fn not_found() -> Response<Bytes> {
    let error = ScimErrorResponse::new(404, None, "no endpoint has this path");
    scim_json(StatusCode::NOT_FOUND, &error)
}

// Returns the 405 answer of a path that does not accept the method, with the
// methods that it accepts in its "Allow" header.
pub(super) fn method_not_allowed(allowed: &[Method]) -> Response<Bytes> {
    let error = ScimErrorResponse::new(405, None, "the path does not accept this method");
    let mut response = scim_json(StatusCode::METHOD_NOT_ALLOWED, &error);
    let allowed: Vec<&str> = allowed.iter().map(Method::as_str).collect();
    if let Ok(allow) = HeaderValue::from_str(&allowed.join(", ")) {
        response.headers_mut().insert(header::ALLOW, allow);
    }
    response
}

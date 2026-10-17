use std::sync::Mutex;

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, Error, Group, ListQuery, Listed, NfcLowercase,
    PageSizes, PreparedUser, ResourceDefinition, ResourceId, ResourceType, Schema, SchemaAttribute,
    SchemaExtension, ScimGroupStore, ScimRouter, ScimUser, ScimUserStore, ServiceProviderConfig,
    UserNameKey,
};
use serde_json::{Value, json};
use tower::ServiceExt;

const BASE_URL: &str = "https://example.com/scim/v2";
const SCIM_JSON: &str = "application/scim+json";

// The stores of an application, written with the public API only.
#[derive(Default)]
struct Users(Mutex<Vec<(ScimUser, UserNameKey)>>);

impl ScimUserStore for Users {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(users
            .iter()
            .find(|(user, _)| user.id.as_ref() == Some(id))
            .map(|(user, _)| user.clone()))
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(Listed::All(
            users.iter().map(|(user, _)| user.clone()).collect(),
        ))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut user = prepared.user;
        user.id = Some(ResourceId::parse(&format!("user-{}", users.len() + 1))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let Some((stored, key)) = users
            .iter_mut()
            .find(|(user, _)| user.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        let mut user = prepared.user;
        user.id = stored.id.take();
        *stored = user.clone();
        *key = prepared.user_name_key;
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Groups(Mutex<Vec<Group>>);

impl ScimGroupStore for Groups {
    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(groups
            .iter()
            .find(|group| group.id.as_ref() == Some(id))
            .cloned())
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        let groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(Listed::All(groups.clone()))
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        group.id = Some(ResourceId::parse(&format!("group-{}", groups.len() + 1))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let Some(stored) = groups
            .iter_mut()
            .find(|group| group.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        group.id = stored.id.take();
        *stored = group.clone();
        Ok(group)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

// The answer of the router to one request.
struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

// Sends a request without network, as a client would.
async fn send(
    router: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> Result<Answer, Box<dyn std::error::Error>> {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(body) => request
            .header(header::CONTENT_TYPE, SCIM_JSON)
            .body(Body::from(body.to_string()))?,
        None => request.body(Body::empty())?,
    };
    let response = router.clone().oneshot(request).await?;
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await?.to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok(Answer {
        status,
        headers,
        body,
    })
}

#[tokio::test]
async fn serves_the_service_provider_config() -> Result<(), Box<dyn std::error::Error>> {
    let config = ServiceProviderConfig::new(
        vec![AuthenticationScheme::new(
            AuthenticationSchemeType::OAuthBearerToken,
            "OAuth Bearer Token",
            "Authentication scheme using the OAuth Bearer Token Standard",
        )],
        PageSizes::new(20, 100),
    );
    let router = ScimRouter::new(Users::default(), Groups::default(), BASE_URL)
        .service_provider_config(config.clone())
        .into_router();

    let answer = send(&router, Method::GET, "/ServiceProviderConfig", None).await?;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(
        answer
            .headers
            .get(header::CONTENT_TYPE)
            .map(|value| value.as_bytes()),
        Some(SCIM_JSON.as_bytes())
    );
    assert_eq!(answer.body, serde_json::to_value(config)?);
    Ok(())
}

fn a_router() -> axum::Router {
    ScimRouter::new(Users::default(), Groups::default(), BASE_URL).into_router()
}

#[tokio::test]
async fn creates_a_user_and_gives_its_location() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();

    let answer = send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "bjensen" })),
    )
    .await?;

    // RFC 7644 §3.3: 201, with the URI of the resource in "Location" and in
    // "meta.location".
    let location = format!("{BASE_URL}/Users/user-1");
    assert_eq!(answer.status, StatusCode::CREATED);
    assert_eq!(
        answer
            .headers
            .get(header::LOCATION)
            .map(|value| value.as_bytes()),
        Some(location.as_bytes())
    );
    assert_eq!(answer.body.pointer("/userName"), Some(&json!("bjensen")));
    assert_eq!(
        answer.body.pointer("/meta"),
        Some(&json!({ "resourceType": "User", "location": location }))
    );
    Ok(())
}

// Sends a request whose body is a raw text.
async fn send_text(
    router: &axum::Router,
    method: Method,
    uri: &str,
    content_type: &str,
    body: String,
) -> Result<Answer, Box<dyn std::error::Error>> {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))?;
    let response = router.clone().oneshot(request).await?;
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await?.to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Ok(Answer {
        status,
        headers,
        body,
    })
}

#[track_caller]
fn assert_scim_error(answer: &Answer, status: StatusCode, scim_type: Option<&str>) {
    assert_eq!(answer.status, status);
    assert_eq!(
        answer
            .headers
            .get(header::CONTENT_TYPE)
            .map(|value| value.as_bytes()),
        Some(SCIM_JSON.as_bytes())
    );
    assert_eq!(answer.body.get("status"), Some(&json!(status.as_str())));
    assert_eq!(
        answer.body.get("scimType").and_then(Value::as_str),
        scim_type
    );
}

#[tokio::test]
async fn answers_a_scim_error_for_a_duplicate_or_a_body_that_is_not_json()
-> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "bjensen" })),
    )
    .await?;

    let duplicate = send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "BJensen" })),
    )
    .await?;
    let not_json = send_text(
        &router,
        Method::POST,
        "/Users",
        SCIM_JSON,
        "{ userName".to_owned(),
    )
    .await?;

    assert_scim_error(&duplicate, StatusCode::CONFLICT, Some("uniqueness"));
    assert_scim_error(&not_json, StatusCode::BAD_REQUEST, Some("invalidSyntax"));
    Ok(())
}

#[tokio::test]
async fn accepts_application_scim_json_and_application_json()
-> Result<(), Box<dyn std::error::Error>> {
    // RFC 7644 §3.8: "Servers MUST accept requests" in JSON.
    let router = a_router();
    let body = |user_name: &str| json!({ "userName": user_name }).to_string();

    let scim = send_text(&router, Method::POST, "/Users", SCIM_JSON, body("bjensen")).await?;
    let json = send_text(
        &router,
        Method::POST,
        "/Users",
        "application/json",
        body("jsmith"),
    )
    .await?;

    assert_eq!(scim.status, StatusCode::CREATED);
    assert_eq!(json.status, StatusCode::CREATED);
    Ok(())
}

#[tokio::test]
async fn refuses_a_body_over_the_limit_with_a_scim_error() -> Result<(), Box<dyn std::error::Error>>
{
    let small = ScimRouter::new(Users::default(), Groups::default(), BASE_URL)
        .max_body_bytes(100)
        .into_router();
    let padding =
        |bytes: usize| json!({ "userName": "bjensen", "title": "x".repeat(bytes) }).to_string();

    let over_small = send_text(&small, Method::POST, "/Users", SCIM_JSON, padding(200)).await?;
    let over_default = send_text(
        &a_router(),
        Method::POST,
        "/Users",
        SCIM_JSON,
        padding(1_048_576),
    )
    .await?;

    assert_scim_error(&over_small, StatusCode::PAYLOAD_TOO_LARGE, None);
    assert_scim_error(&over_default, StatusCode::PAYLOAD_TOO_LARGE, None);
    // RFC 7644 §3.7.4: the response "MUST specify the limit exceeded".
    let detail = over_small
        .body
        .get("detail")
        .and_then(Value::as_str)
        .unwrap_or_default();
    assert!(detail.contains("100"), "{detail}");
    Ok(())
}

#[tokio::test]
async fn gets_a_user_with_its_location_or_answers_404() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "bjensen" })),
    )
    .await?;

    let found = send(&router, Method::GET, "/Users/user-1", None).await?;
    let missing = send(&router, Method::GET, "/Users/user-9", None).await?;

    // RFC 7643 §3.1: "meta.location" is the same as "Content-Location".
    let location = format!("{BASE_URL}/Users/user-1");
    assert_eq!(found.status, StatusCode::OK);
    assert_eq!(
        found
            .headers
            .get(header::CONTENT_LOCATION)
            .map(|value| value.as_bytes()),
        Some(location.as_bytes())
    );
    assert_eq!(found.body.pointer("/meta/location"), Some(&json!(location)));
    assert_scim_error(&missing, StatusCode::NOT_FOUND, None);
    Ok(())
}

#[tokio::test]
async fn replaces_patches_and_deletes_a_user() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "bjensen" })),
    )
    .await?;

    let replaced = send(
        &router,
        Method::PUT,
        "/Users/user-1",
        Some(json!({ "userName": "bjensen", "title": "Tour Guide" })),
    )
    .await?;
    let patched = send(
        &router,
        Method::PATCH,
        "/Users/user-1",
        Some(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "replace", "path": "displayName", "value": "Babs" }],
        })),
    )
    .await?;
    let deleted = send(&router, Method::DELETE, "/Users/user-1", None).await?;
    let after = send(&router, Method::GET, "/Users/user-1", None).await?;

    assert_eq!(replaced.status, StatusCode::OK);
    assert_eq!(replaced.body.get("title"), Some(&json!("Tour Guide")));
    assert_eq!(patched.status, StatusCode::OK);
    assert_eq!(patched.body.get("displayName"), Some(&json!("Babs")));
    assert_eq!(patched.body.get("title"), Some(&json!("Tour Guide")));
    // RFC 7644 §3.6: a deletion answers 204, without a body.
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(deleted.body, Value::Null);
    assert_scim_error(&after, StatusCode::NOT_FOUND, None);
    Ok(())
}

#[tokio::test]
async fn lists_the_users_that_match_a_query() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    for user_name in ["jsmith", "bjensen", "alice"] {
        send(
            &router,
            Method::POST,
            "/Users",
            Some(json!({ "userName": user_name, "title": "Guide" })),
        )
        .await?;
    }

    let page = send(
        &router,
        Method::GET,
        "/Users?filter=title%20eq%20%22guide%22&sortBy=userName&startIndex=2&count=1",
        None,
    )
    .await?;
    let bad = send(&router, Method::GET, "/Users?filter=title%20eq", None).await?;

    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.body.get("totalResults"), Some(&json!(3)));
    assert_eq!(
        page.body.pointer("/Resources/0/userName"),
        Some(&json!("bjensen"))
    );
    assert_eq!(
        page.body.pointer("/Resources/0/meta/location"),
        Some(&json!(format!("{BASE_URL}/Users/user-2")))
    );
    assert_scim_error(&bad, StatusCode::BAD_REQUEST, Some("invalidFilter"));
    Ok(())
}

#[tokio::test]
async fn pages_the_users_with_the_page_sizes_of_the_config()
-> Result<(), Box<dyn std::error::Error>> {
    let config = ServiceProviderConfig::new(Vec::new(), PageSizes::new(1, 2));
    let router = ScimRouter::new(Users::default(), Groups::default(), BASE_URL)
        .service_provider_config(config)
        .into_router();
    for user_name in ["jsmith", "bjensen", "alice"] {
        send(
            &router,
            Method::POST,
            "/Users",
            Some(json!({ "userName": user_name })),
        )
        .await?;
    }

    let default_page = send(&router, Method::GET, "/Users", None).await?;
    let largest_page = send(&router, Method::GET, "/Users?count=50", None).await?;

    assert_eq!(default_page.body.get("itemsPerPage"), Some(&json!(1)));
    assert_eq!(largest_page.body.get("itemsPerPage"), Some(&json!(2)));
    Ok(())
}

#[tokio::test]
async fn replaces_a_group_with_put_and_never_creates_one() -> Result<(), Box<dyn std::error::Error>>
{
    let router = a_router();
    let created = send(
        &router,
        Method::POST,
        "/Groups",
        Some(json!({ "displayName": "Tour Guides", "members": [{ "value": "user-1" }] })),
    )
    .await?;

    let replaced = send(
        &router,
        Method::PUT,
        "/Groups/group-1",
        Some(json!({ "displayName": "Tour Guides", "members": [{ "value": "user-2" }, { "value": "user-3" }] })),
    )
    .await?;
    // RFC 7644 §3.5.1: "HTTP PUT MUST NOT be used to create new resources."
    let missing = send(
        &router,
        Method::PUT,
        "/Groups/group-9",
        Some(json!({ "displayName": "New" })),
    )
    .await?;

    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(replaced.status, StatusCode::OK);
    assert_eq!(
        replaced.body.get("members"),
        Some(&json!([{ "value": "user-2" }, { "value": "user-3" }]))
    );
    assert_eq!(
        replaced.body.pointer("/meta/resourceType"),
        Some(&json!("Group"))
    );
    assert_scim_error(&missing, StatusCode::NOT_FOUND, None);
    Ok(())
}

#[tokio::test]
async fn lists_gets_patches_and_deletes_a_group() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    send(
        &router,
        Method::POST,
        "/Groups",
        Some(json!({ "displayName": "Tour Guides" })),
    )
    .await?;

    let listed = send(
        &router,
        Method::GET,
        "/Groups?filter=displayName%20co%20%22guide%22",
        None,
    )
    .await?;
    let patched = send(
        &router,
        Method::PATCH,
        "/Groups/group-1",
        Some(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "add", "path": "members", "value": [{ "value": "user-1" }] }],
        })),
    )
    .await?;
    let found = send(&router, Method::GET, "/Groups/group-1", None).await?;
    let deleted = send(&router, Method::DELETE, "/Groups/group-1", None).await?;
    let after = send(&router, Method::GET, "/Groups/group-1", None).await?;

    assert_eq!(listed.body.get("totalResults"), Some(&json!(1)));
    assert_eq!(
        patched.body.get("members"),
        Some(&json!([{ "value": "user-1" }]))
    );
    assert_eq!(
        found
            .headers
            .get(header::CONTENT_LOCATION)
            .map(|value| value.as_bytes()),
        Some(format!("{BASE_URL}/Groups/group-1").as_bytes())
    );
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_scim_error(&after, StatusCode::NOT_FOUND, None);
    Ok(())
}

#[tokio::test]
async fn serves_the_resource_types_and_the_schemas() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    let user_schema = "urn:ietf:params:scim:schemas:core:2.0:User";

    let types = send(&router, Method::GET, "/ResourceTypes", None).await?;
    let user_type = send(&router, Method::GET, "/ResourceTypes/User", None).await?;
    let schemas = send(&router, Method::GET, "/Schemas", None).await?;
    let user = send(
        &router,
        Method::GET,
        &format!("/Schemas/{user_schema}"),
        None,
    )
    .await?;
    let missing = send(&router, Method::GET, "/Schemas/urn:example:missing", None).await?;
    let filtered = send(&router, Method::GET, "/Schemas?filter=id%20pr", None).await?;

    assert_eq!(types.body.get("totalResults"), Some(&json!(2)));
    assert_eq!(types.body.pointer("/Resources/0/id"), Some(&json!("User")));
    assert_eq!(
        user_type.body.pointer("/meta/location"),
        Some(&json!(format!("{BASE_URL}/ResourceTypes/User")))
    );
    assert_eq!(schemas.body.get("totalResults"), Some(&json!(3)));
    assert_eq!(user.body.get("id"), Some(&json!(user_schema)));
    assert_eq!(
        user.headers
            .get(header::CONTENT_LOCATION)
            .map(|value| value.as_bytes()),
        Some(format!("{BASE_URL}/Schemas/{user_schema}").as_bytes())
    );
    assert_scim_error(&missing, StatusCode::NOT_FOUND, None);
    // RFC 7644 §4: with a filter, the service provider "SHOULD respond with
    // HTTP status code 403".
    assert_scim_error(&filtered, StatusCode::FORBIDDEN, None);
    Ok(())
}

#[tokio::test]
async fn answers_501_404_or_405_with_a_scim_error_for_what_it_does_not_serve()
-> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    let unserved = [
        (Method::GET, "/Me"),
        (Method::POST, "/Bulk"),
        (Method::POST, "/.search"),
        (Method::POST, "/Users/.search"),
        (Method::POST, "/Groups/.search"),
    ];

    for (method, path) in unserved {
        // RFC 7644 §3.11 and Table 9: 501 for a feature that the service
        // provider does not support.
        let answer = send(&router, method, path, Some(json!({}))).await?;
        assert_scim_error(&answer, StatusCode::NOT_IMPLEMENTED, None);
    }
    let unknown = send(&router, Method::GET, "/Devices", None).await?;
    let not_allowed = send(&router, Method::DELETE, "/Schemas", None).await?;

    assert_scim_error(&unknown, StatusCode::NOT_FOUND, None);
    assert_scim_error(&not_allowed, StatusCode::METHOD_NOT_ALLOWED, None);
    assert!(not_allowed.headers.contains_key(header::ALLOW));
    Ok(())
}

#[tokio::test]
async fn projects_the_attributes_of_the_answers() -> Result<(), Box<dyn std::error::Error>> {
    let router = a_router();
    let body = json!({ "userName": "bjensen", "title": "Tour Guide", "displayName": "Babs" });

    let created = send(
        &router,
        Method::POST,
        "/Users?attributes=userName",
        Some(body),
    )
    .await?;
    let found = send(
        &router,
        Method::GET,
        "/Users/user-1?excludedAttributes=title",
        None,
    )
    .await?;
    let listed = send(&router, Method::GET, "/Users?attributes=title", None).await?;
    let conflicting = send(
        &router,
        Method::GET,
        "/Users/user-1?attributes=title&excludedAttributes=title",
        None,
    )
    .await?;

    // RFC 7644 §3.9: "id" and "schemas" are always returned.
    assert_eq!(
        created.body,
        json!({ "id": "user-1", "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"], "userName": "bjensen" })
    );
    assert_eq!(found.body.get("title"), None);
    assert_eq!(found.body.get("displayName"), Some(&json!("Babs")));
    assert_eq!(listed.body.pointer("/Resources/0/userName"), None);
    assert_eq!(
        listed.body.pointer("/Resources/0/title"),
        Some(&json!("Tour Guide"))
    );
    assert_scim_error(&conflicting, StatusCode::BAD_REQUEST, Some("invalidValue"));
    Ok(())
}

#[tokio::test]
async fn answers_in_application_scim_json_whatever_the_status()
-> Result<(), Box<dyn std::error::Error>> {
    let router = ScimRouter::new(Users::default(), Groups::default(), BASE_URL)
        .max_body_bytes(200)
        .into_router();
    let user = || Some(json!({ "userName": "bjensen" }));

    let answers = [
        send(&router, Method::POST, "/Users", user()).await?,
        send(&router, Method::GET, "/Users/user-1", None).await?,
        send(&router, Method::POST, "/Users", Some(json!({}))).await?,
        send(&router, Method::GET, "/Users/user-9", None).await?,
        send(&router, Method::POST, "/Users", user()).await?,
        send_text(&router, Method::POST, "/Users", SCIM_JSON, "x".repeat(300)).await?,
    ];

    let statuses: Vec<u16> = answers
        .iter()
        .map(|answer| answer.status.as_u16())
        .collect();
    assert_eq!(statuses, [201, 200, 400, 404, 409, 413]);
    for answer in &answers {
        assert_eq!(
            answer
                .headers
                .get(header::CONTENT_TYPE)
                .map(|value| value.as_bytes()),
            Some(SCIM_JSON.as_bytes()),
            "{}",
            answer.status
        );
    }
    Ok(())
}

#[tokio::test]
async fn serves_the_comparison_and_the_definitions_of_the_application()
-> Result<(), Box<dyn std::error::Error>> {
    let badge = "urn:example:params:scim:schemas:extension:badge:2.0:User";
    let mut resource_type = ResourceType::user();
    resource_type.schema_extensions = vec![SchemaExtension::new(badge, true)];
    let users = ResourceDefinition::new(
        resource_type,
        &[
            Schema::user(),
            Schema::new(badge, vec![SchemaAttribute::string("code", "The code.")]),
        ],
    )?;
    let router = ScimRouter::new(Users::default(), Groups::default(), BASE_URL)
        .comparison(NfcLowercase)
        .user_definition(users)
        .into_router();

    // NfcLowercase accepts a user name with a space, which PRECIS refuses.
    let created = send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "b jensen", badge: { "code": "B-17" } })),
    )
    .await?;
    let without_badge = send(
        &router,
        Method::POST,
        "/Users",
        Some(json!({ "userName": "jsmith" })),
    )
    .await?;
    let schema = send(&router, Method::GET, &format!("/Schemas/{badge}"), None).await?;

    assert_eq!(created.status, StatusCode::CREATED);
    assert_scim_error(
        &without_badge,
        StatusCode::BAD_REQUEST,
        Some("invalidValue"),
    );
    assert_eq!(schema.status, StatusCode::OK);
    Ok(())
}

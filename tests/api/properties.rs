//! Properties that hold for any input: a round trip keeps a user, and no
//! filter or PATCH request makes the crate panic.

use proptest::prelude::*;
use scim2_rfc::{Filter, PatchRequest, Schema, ScimUser};
use serde_json::{Value, json};

const ENTERPRISE: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

// Any JSON value, a few levels deep.
fn json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        any::<f64>().prop_map(|number| json!(number)),
        ".{0,12}".prop_map(Value::String),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::btree_map(attribute_name(), inner, 0..4)
                .prop_map(|members| Value::Object(members.into_iter().collect())),
        ]
    })
}

// The names that the user schema defines, with some that it does not.
fn attribute_name() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("userName".to_owned()),
        Just("displayName".to_owned()),
        Just("title".to_owned()),
        Just("active".to_owned()),
        Just("emails".to_owned()),
        Just("name".to_owned()),
        Just("members".to_owned()),
        Just("value".to_owned()),
        Just("primary".to_owned()),
        Just("type".to_owned()),
        Just(ENTERPRISE.to_owned()),
        "[a-zA-Z][a-zA-Z0-9]{0,8}",
    ]
}

// A user as a client sends it, with the attributes that the crate models.
fn user() -> impl Strategy<Value = Value> {
    (
        "[a-zA-Z0-9@.]{1,16}",
        prop::option::of(".{0,16}"),
        prop::option::of(any::<bool>()),
        prop::collection::vec(("[a-z]{1,6}@example\\.com", prop::option::of("work|home|other|x"), prop::option::of(any::<bool>())), 0..3),
        prop::option::of(("[A-Za-z]{0,8}", "[A-Za-z]{0,8}")),
        prop::option::of("[A-Za-z ]{0,12}"),
        prop::option::of(json_value()),
    )
        .prop_map(|(user_name, display_name, active, emails, name, department, unknown)| {
            let mut user = json!({ "userName": user_name });
            let members = user.as_object_mut();
            if let Some(members) = members {
                if let Some(display_name) = display_name {
                    members.insert("displayName".into(), json!(display_name));
                }
                if let Some(active) = active {
                    members.insert("active".into(), json!(active));
                }
                let emails: Vec<Value> = emails
                    .into_iter()
                    .map(|(value, kind, primary)| json!({ "value": value, "type": kind, "primary": primary }))
                    .collect();
                if !emails.is_empty() {
                    members.insert("emails".into(), Value::Array(emails));
                }
                if let Some((given, family)) = name {
                    members.insert("name".into(), json!({ "givenName": given, "familyName": family }));
                }
                if let Some(department) = department {
                    members.insert(ENTERPRISE.into(), json!({ "department": department }));
                }
                if let Some(unknown) = unknown {
                    members.insert("x-unknown".into(), unknown);
                }
            }
            user
        })
}

// A text made of pieces of the filter grammar, valid or not.
fn filter_text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        attribute_name(),
        Just("emails.value".to_owned()),
        Just(format!("{ENTERPRISE}:department")),
        Just("eq".to_owned()),
        Just("ne".to_owned()),
        Just("co".to_owned()),
        Just("sw".to_owned()),
        Just("ew".to_owned()),
        Just("gt".to_owned()),
        Just("ge".to_owned()),
        Just("lt".to_owned()),
        Just("le".to_owned()),
        Just("pr".to_owned()),
        Just("and".to_owned()),
        Just("or".to_owned()),
        Just("not".to_owned()),
        Just("(".to_owned()),
        Just(")".to_owned()),
        Just("[".to_owned()),
        Just("]".to_owned()),
        Just("true".to_owned()),
        Just("null".to_owned()),
        Just("12.5".to_owned()),
        Just("\"2011-05-13T04:42:34Z\"".to_owned()),
        "\"[^\"]{0,6}\"",
        ".{0,3}",
    ];
    prop::collection::vec(piece, 0..12).prop_map(|pieces| pieces.join(" "))
}

proptest! {
    #[test]
    fn writes_a_user_that_reads_back_the_same(input in user()) {
        let user: ScimUser = serde_json::from_value(input.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let written = serde_json::to_value(&user).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let again: ScimUser = serde_json::from_value(written.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;

        prop_assert_eq!(serde_json::to_value(&again).map_err(|error| TestCaseError::fail(error.to_string()))?, written.clone());
        prop_assert_eq!(written.get("userName"), input.get("userName"));
        // Nothing that the client sent is lost, unknown members included.
        if let Some(members) = input.as_object() {
            for (name, value) in members.iter().filter(|(_, value)| !value.is_null()) {
                prop_assert!(written.get(name).is_some(), "{} is lost: {}", name, value);
            }
        }
    }

    #[test]
    fn parses_any_text_as_a_filter_without_panic(text in prop_oneof![filter_text(), ".{0,40}"]) {
        let _ = Filter::parse(&text);
    }

    #[test]
    fn checks_and_evaluates_any_filter_on_any_user_without_panic(
        text in filter_text(),
        resource in prop_oneof![user(), json_value()],
    ) {
        let (core, extensions) = (Schema::user(), [Schema::enterprise_user()]);
        if let Ok(filter) = Filter::parse(&text) {
            let _ = filter.matches(&resource, &core, &extensions);
            let _ = filter.clone().check(&core, &extensions);
            let _ = filter.check_strict(&core, &extensions);
        }
    }

    #[test]
    fn reads_and_applies_any_patch_request_without_panic(
        resource in user(),
        operations in prop::collection::vec(
            (
                prop_oneof![Just("add"), Just("remove"), Just("replace"), Just("Replace"), Just("move")],
                prop::option::of(prop_oneof![filter_text(), attribute_name(), Just("emails[type eq \"work\"].value".to_owned())]),
                prop::option::of(json_value()),
            ),
            0..4,
        ),
        body in json_value(),
    ) {
        let (core, extensions) = (Schema::user(), [Schema::enterprise_user()]);
        let operations: Vec<Value> = operations
            .into_iter()
            .map(|(op, path, value)| json!({ "op": op, "path": path, "value": value }))
            .collect();
        let message = json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": operations,
        });
        for candidate in [message, body] {
            if let Ok(request) = PatchRequest::try_from(candidate) {
                let _ = request.apply(&resource, &core, &extensions);
            }
        }
    }
}

// A query string made of the parameters of RFC 7644 §3.4.2, with any value.
fn query_string() -> impl Strategy<Value = String> {
    let parameter = prop_oneof![
        Just("filter"),
        Just("sortBy"),
        Just("sortOrder"),
        Just("startIndex"),
        Just("count"),
        Just("attributes"),
        Just("excludedAttributes"),
    ];
    let value = prop_oneof![filter_text(), attribute_name(), "-?[0-9]{1,3}", ".{0,6}"];
    prop::collection::vec((parameter, value), 0..4).prop_map(|parameters| {
        parameters
            .into_iter()
            .map(|(name, value)| {
                let value: String = value.bytes().map(|byte| format!("%{byte:02X}")).collect();
                format!("{name}={value}")
            })
            .collect::<Vec<_>>()
            .join("&")
    })
}

proptest! {
    #[test]
    fn answers_any_request_without_a_server_error(
        method in prop_oneof![Just("GET"), Just("POST"), Just("PUT"), Just("PATCH"), Just("DELETE")],
        path in prop_oneof![Just("/Users"), Just("/Users/user-1"), Just("/Groups"), Just("/Groups/group-1"), Just("/Schemas"), Just("/ResourceTypes")],
        query in query_string(),
        body in prop_oneof![user(), json_value()],
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let status = runtime
            .block_on(async {
                use tower::ServiceExt;
                let router = scim2_rfc::ScimRouter::new(
                    crate::support::Users::default(),
                    crate::support::Groups::default(),
                    "https://example.com/scim/v2",
                )
                .into_router();
                let seed = axum::http::Request::builder()
                    .method("POST")
                    .uri("/Users")
                    .body(axum::body::Body::from(json!({ "userName": "bjensen" }).to_string()))?;
                router.clone().oneshot(seed).await?;
                let request = axum::http::Request::builder()
                    .method(method)
                    .uri(format!("{path}?{query}"))
                    .body(axum::body::Body::from(body.to_string()))?;
                let response = router.oneshot(request).await?;
                Ok::<_, Box<dyn std::error::Error>>(response.status())
            })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        prop_assert!(!status.is_server_error(), "{} {}?{}: {}", method, path, query, status);
    }
}

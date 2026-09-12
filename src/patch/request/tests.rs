use serde_json::{Value, json};

use super::*;
use crate::{AttributePath, Filter};

const PATCH_OP: &str = "urn:ietf:params:scim:api:messages:2.0:PatchOp";

fn request(operations: Value) -> Result<PatchRequest, Error> {
    PatchRequest::try_from(json!({ "schemas": [PATCH_OP], "Operations": operations }))
}

fn attribute(path: &str) -> Option<PatchPath> {
    Some(PatchPath::Attribute(AttributePath::parse(path).unwrap()))
}

#[test]
fn reads_the_operations_of_a_patch_request() {
    let parsed = request(json!([{ "op": "add", "path": "nickName", "value": "Babs" }]));

    assert_eq!(
        parsed.ok().map(|request| request.operations),
        Some(vec![PatchOperation {
            verb: PatchVerb::Add,
            path: attribute("nickName"),
            value: Some(json!("Babs")),
        }])
    );
}

#[test]
fn reads_each_verb_whatever_its_case() {
    let verbs = [
        ("add", PatchVerb::Add),
        ("Replace", PatchVerb::Replace),
        ("REMOVE", PatchVerb::Remove),
        ("rEpLaCe", PatchVerb::Replace),
    ];

    for (op, verb) in verbs {
        let parsed = request(json!([{ "op": op, "path": "nickName" }]));

        assert_eq!(
            parsed
                .ok()
                .and_then(|request| request.operations.first().map(|o| o.verb)),
            Some(verb),
            "{op}"
        );
    }
}

#[test]
fn rejects_a_request_that_breaks_the_message_schema() {
    let operation = json!({ "op": "add", "path": "nickName", "value": "Babs" });
    let invalid_syntax = [
        json!({ "Operations": [operation] }),
        json!({ "schemas": ["urn:example"], "Operations": [operation] }),
        json!({ "schemas": PATCH_OP, "Operations": [operation] }),
        json!({ "schemas": [PATCH_OP], "Operations": [{ "op": "upsert", "path": "x" }] }),
        json!({ "schemas": [PATCH_OP], "Operations": [{ "path": "nickName" }] }),
        json!({ "schemas": [PATCH_OP], "Operations": [{ "op": 1, "path": "nickName" }] }),
        json!({ "schemas": [PATCH_OP], "Operations": operation }),
        json!({ "schemas": [PATCH_OP], "Operations": ["add"] }),
        json!([operation]),
    ];
    for body in invalid_syntax {
        assert!(
            matches!(
                PatchRequest::try_from(body.clone()),
                Err(Error::InvalidPatch(_))
            ),
            "{body}"
        );
    }

    for body in [
        json!({ "schemas": [PATCH_OP] }),
        json!({ "schemas": [PATCH_OP], "Operations": [] }),
    ] {
        assert!(
            matches!(
                PatchRequest::try_from(body.clone()),
                Err(Error::InvalidValue(_))
            ),
            "{body}"
        );
    }
}

#[test]
fn reads_the_keys_of_the_message_whatever_their_case() {
    let parsed = PatchRequest::try_from(json!({
        "SCHEMAS": [PATCH_OP],
        "operations": [{ "OP": "add", "Path": "nickName", "VALUE": "Babs" }],
    }));

    assert_eq!(
        parsed.ok(),
        request(json!([{ "op": "add", "path": "nickName", "value": "Babs" }])).ok()
    );
}

fn path_of(path: &str) -> Option<PatchPath> {
    request(json!([{ "op": "remove", "path": path }]))
        .ok()
        .and_then(|request| request.operations.into_iter().next())
        .and_then(|operation| operation.path)
}

#[test]
fn reads_a_path_that_selects_values_of_a_multi_valued_attribute() {
    assert_eq!(
        path_of(r#"addresses[type eq "work"]"#),
        Some(PatchPath::Values {
            path: AttributePath::parse("addresses").unwrap(),
            filter: Filter::parse(r#"type eq "work""#).unwrap(),
            sub_attribute: None,
        })
    );
}

#[test]
fn reads_the_sub_attribute_after_the_selected_values() {
    assert_eq!(
        path_of(r#"members[value eq "2819c223"].displayName"#),
        Some(PatchPath::Values {
            path: AttributePath::parse("members").unwrap(),
            filter: Filter::parse(r#"value eq "2819c223""#).unwrap(),
            sub_attribute: Some("displayName".into()),
        })
    );
}

#[test]
fn reads_a_path_that_is_a_comparison() {
    // Erratum 7122 of RFC 7644 adds attrExp to the PATH rule.
    assert_eq!(
        path_of(r#"emails eq "b@example.com""#),
        Some(PatchPath::Expression(
            Filter::parse(r#"emails eq "b@example.com""#).unwrap()
        ))
    );
}

#[test]
fn rejects_a_path_that_breaks_the_grammar() {
    let invalid = [
        "",
        "members[",
        "user name",
        r#"members[value eq "x"].a.b"#,
        r#"members[value eq "x"]."#,
        "members.value[display pr]",
        r#"members[value eq "x" and x[y pr]]"#,
        r#"members[value eq "x"] extra"#,
    ];

    for path in invalid {
        let parsed = request(json!([{ "op": "remove", "path": path }]));

        assert!(matches!(parsed, Err(Error::InvalidPath(_))), "{path}");
    }
}

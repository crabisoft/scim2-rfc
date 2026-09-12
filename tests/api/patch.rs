use scim2_rfc::PatchRequest;

#[test]
fn reads_every_example_path_of_rfc_7644() {
    // RFC 7644 §3.5.2, Figure 8. The examples on two lines are joined with
    // one space.
    let examples = [
        "members",
        "name.familyName",
        r#"addresses[type eq "work"]"#,
        r#"members[value eq "2819c223-7f76-453a-919d-413861904646"]"#,
        r#"members[value eq "2819c223-7f76-453a-919d-413861904646"].displayName"#,
    ];

    for path in examples {
        let body = serde_json::json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "remove", "path": path }],
        });

        assert!(PatchRequest::try_from(body).is_ok(), "{path}");
    }
}

#[test]
fn reads_the_example_requests_of_rfc_7644() {
    let examples = [
        // RFC 7644 §3.5.2, Figure 6, without its "additional operations".
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{
                "op": "add",
                "path": "members",
                "value": [{
                    "display": "Babs Jensen",
                    "$ref": "https://example.com/v2/Users/2819c223...413861904646",
                    "value": "2819c223-7f76-453a-919d-413861904646"
                }]
            }]
        }),
        // RFC 7644 §3.5.2.1, as erratum 8096 corrects it.
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{
                "op": "add",
                "value": {
                    "emails": [{ "value": "babs@jensen.org", "type": "home" }],
                    "nickname": "Babs"
                }
            }]
        }),
    ];

    for example in examples {
        assert!(PatchRequest::try_from(example.clone()).is_ok(), "{example}");
    }
}

use serde_json::json;

use super::*;

fn a_config() -> ServiceProviderConfig {
    ServiceProviderConfig::new(Vec::new(), PageSizes::new(20, 100))
}

#[test]
fn announces_no_capability_by_default() {
    let json = serde_json::to_value(a_config()).unwrap();

    assert_eq!(
        json.get("schemas"),
        Some(&json!([
            "urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig"
        ]))
    );
    for capability in ["patch", "changePassword", "sort", "etag"] {
        assert_eq!(
            json.get(capability),
            Some(&json!({ "supported": false })),
            "{capability}"
        );
    }
    assert_eq!(
        json.get("bulk"),
        Some(&json!({ "supported": false, "maxOperations": 0, "maxPayloadSize": 0 }))
    );
    assert_eq!(
        json.get("filter"),
        Some(&json!({ "supported": false, "maxResults": 100 }))
    );
    assert_eq!(json.get("authenticationSchemes"), Some(&json!([])));
}

#[test]
fn advertises_the_page_sizes() {
    let json = serde_json::to_value(a_config()).unwrap();

    assert_eq!(
        json.get("pagination"),
        Some(&json!({
            "cursor": false,
            "index": true,
            "defaultPageSize": 20,
            "maxPageSize": 100,
        }))
    );
}

#[test]
fn serializes_an_authentication_scheme() {
    let scheme = AuthenticationScheme::new(
        AuthenticationSchemeType::OAuthBearerToken,
        "OAuth Bearer Token",
        "Authentication scheme using the OAuth Bearer Token Standard",
    );

    assert_eq!(
        serde_json::to_value(scheme).unwrap(),
        json!({
            "type": "oauthbearertoken",
            "name": "OAuth Bearer Token",
            "description": "Authentication scheme using the OAuth Bearer Token Standard",
        })
    );
}

#[test]
fn maps_each_canonical_authentication_scheme_type_both_ways() {
    let canonical = [
        ("oauth", AuthenticationSchemeType::OAuth),
        ("oauth2", AuthenticationSchemeType::OAuth2),
        (
            "oauthbearertoken",
            AuthenticationSchemeType::OAuthBearerToken,
        ),
        ("httpbasic", AuthenticationSchemeType::HttpBasic),
        ("httpdigest", AuthenticationSchemeType::HttpDigest),
    ];

    for (text, scheme_type) in canonical {
        assert_eq!(AuthenticationSchemeType::from(text.to_owned()), scheme_type);
        assert_eq!(String::from(scheme_type), text);
    }
}

#[test]
fn keeps_an_authentication_scheme_type_outside_the_canonical_values() {
    let scheme_type = AuthenticationSchemeType::from("mutualtls".to_owned());

    assert_eq!(
        scheme_type,
        AuthenticationSchemeType::Custom("mutualtls".into())
    );
    assert_eq!(String::from(scheme_type), "mutualtls");
}

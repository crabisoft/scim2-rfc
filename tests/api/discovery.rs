use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, Meta, PageSizes, ResourceType, Schema,
    ServiceProviderConfig,
};

#[test]
fn reproduces_the_service_provider_config_example_of_rfc_7643() {
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/rfc7643_service_provider_config.json"
    ))
    .unwrap();
    let mut oauth = AuthenticationScheme::new(
        AuthenticationSchemeType::OAuthBearerToken,
        "OAuth Bearer Token",
        "Authentication scheme using the OAuth Bearer Token Standard",
    );
    oauth.spec_uri = Some("http://www.rfc-editor.org/info/rfc6750".into());
    oauth.documentation_uri = Some("http://example.com/help/oauth.html".into());
    oauth.primary = Some(true);
    let mut basic = AuthenticationScheme::new(
        AuthenticationSchemeType::HttpBasic,
        "HTTP Basic",
        "Authentication scheme using the HTTP Basic Standard",
    );
    basic.spec_uri = Some("http://www.rfc-editor.org/info/rfc2617".into());
    basic.documentation_uri = Some("http://example.com/help/httpBasic.html".into());
    let mut meta = Meta::default();
    meta.location = Some("https://example.com/v2/ServiceProviderConfig".into());
    meta.resource_type = Some("ServiceProviderConfig".into());
    meta.created = Some("2010-01-23T04:56:22Z".into());
    meta.last_modified = Some("2011-05-13T04:42:34Z".into());
    meta.version = Some("W/\"3694e05e9dff594\"".into());

    let mut config = ServiceProviderConfig::new(vec![oauth, basic], PageSizes::new(100, 200));
    config.documentation_uri = Some("http://example.com/help/scim.html".into());
    config.patch.supported = true;
    config.bulk.supported = true;
    config.bulk.max_operations = 1000;
    config.bulk.max_payload_size = 1_048_576;
    config.filter.supported = true;
    config.change_password.supported = true;
    config.sort.supported = true;
    config.etag.supported = true;
    config.pagination = None;
    config.meta = Some(meta);

    assert_eq!(serde_json::to_value(&config).unwrap(), expected);
}

#[test]
fn reproduces_the_resource_type_example_of_rfc_7643() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_resource_types.json")).unwrap();
    let mut user = ResourceType::user();
    if let Some(enterprise) = user.schema_extensions.first_mut() {
        enterprise.required = true;
    }
    user.meta = Some(resource_type_meta(
        "https://example.com/v2/ResourceTypes/User",
    ));
    let mut group = ResourceType::group();
    group.meta = Some(resource_type_meta(
        "https://example.com/v2/ResourceTypes/Group",
    ));

    assert_eq!(serde_json::to_value([user, group]).unwrap(), expected);
}

fn resource_type_meta(location: &str) -> Meta {
    let mut meta = Meta::default();
    meta.location = Some(location.into());
    meta.resource_type = Some("ResourceType".into());
    meta
}

#[test]
fn reproduces_the_schema_example_of_rfc_7643() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_schemas.json")).unwrap();

    let schemas = [Schema::user(), Schema::group(), Schema::enterprise_user()].map(|mut schema| {
        let mut meta = Meta::default();
        meta.resource_type = Some("Schema".into());
        meta.location = Some(format!("/v2/Schemas/{}", schema.id));
        schema.meta = Some(meta);
        schema
    });

    assert_eq!(serde_json::to_value(schemas).unwrap(), expected);
}

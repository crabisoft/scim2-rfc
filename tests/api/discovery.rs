use scim2_rfc::{
    AuthenticationScheme, AuthenticationSchemeType, Meta, PageSizes, ResourceType, Schema,
    SchemaAttribute, SchemaExtension, ServiceProviderConfig,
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
fn reproduces_the_schema_example_of_rfc_7643_with_the_display_of_the_members() {
    let mut expected: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_schemas.json")).unwrap();
    // RFC 7643 §8.7.1 does not list "display" for the members of a group;
    // §2.4 and the group of §8.4 do.
    let members = expected
        .pointer_mut("/1/attributes")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|attributes| {
            attributes
                .iter_mut()
                .find(|attribute| attribute.get("name") == Some(&"members".into()))
        })
        .and_then(|members| members.get_mut("subAttributes"))
        .and_then(serde_json::Value::as_array_mut)
        .unwrap();
    members.insert(
        1,
        serde_json::json!({
            "name": "display",
            "type": "string",
            "multiValued": false,
            "description": "A human-readable name, primarily used for display purposes.",
            "required": false,
            "caseExact": false,
            "mutability": "immutable",
            "returned": "default",
            "uniqueness": "none"
        }),
    );

    let schemas = [Schema::user(), Schema::group(), Schema::enterprise_user()].map(|mut schema| {
        let mut meta = Meta::default();
        meta.resource_type = Some("Schema".into());
        meta.location = Some(format!("/v2/Schemas/{}", schema.id));
        schema.meta = Some(meta);
        schema
    });

    assert_eq!(serde_json::to_value(schemas).unwrap(), expected);
}

#[test]
fn reads_the_service_provider_config_example_of_rfc_7643() {
    let input: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/rfc7643_service_provider_config.json"
    ))
    .unwrap();

    let config: ServiceProviderConfig = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(serde_json::to_value(&config).unwrap(), input);
}

#[test]
fn reads_the_resource_type_example_of_rfc_7643() {
    let input: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_resource_types.json")).unwrap();

    let resource_types: Vec<ResourceType> = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(serde_json::to_value(&resource_types).unwrap(), input);
}

#[test]
fn reads_the_schema_example_of_rfc_7643() {
    let input: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_schemas.json")).unwrap();

    let schemas: Vec<Schema> = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(serde_json::to_value(&schemas).unwrap(), input);
}

// RFC 7643 §5, §6 and §7 mark these attributes REQUIRED.
#[test]
fn rejects_a_discovery_resource_without_a_required_attribute() -> serde_json::Result<()> {
    let config: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/rfc7643_service_provider_config.json"
    ))?;
    let resource_types: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_resource_types.json"))?;
    let schemas: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_schemas.json"))?;

    for (pointer, attribute) in [
        ("/patch", "patch"),
        ("/bulk/maxOperations", "maxOperations"),
        ("/filter/maxResults", "maxResults"),
        ("/etag", "etag"),
        ("/authenticationSchemes", "authenticationSchemes"),
        ("/authenticationSchemes/0/name", "name"),
    ] {
        let error = read_without::<ServiceProviderConfig>(&config, pointer);
        assert!(
            error.contains(&format!("missing field `{attribute}`")),
            "{pointer}: {error}"
        );
    }
    for (pointer, attribute) in [
        ("/0/name", "name"),
        ("/0/endpoint", "endpoint"),
        ("/0/schema", "schema"),
        ("/0/schemaExtensions/0/required", "required"),
    ] {
        let error = read_without::<Vec<ResourceType>>(&resource_types, pointer);
        assert!(
            error.contains(&format!("missing field `{attribute}`")),
            "{pointer}: {error}"
        );
    }
    let error = read_without::<Vec<Schema>>(&schemas, "/0/id");
    assert!(error.contains("missing field `id`"), "{error}");
    Ok(())
}

// Returns the error of reading `document` without the member at `pointer`.
fn read_without<T: serde::de::DeserializeOwned>(
    document: &serde_json::Value,
    pointer: &str,
) -> String {
    let mut document = document.clone();
    let (parent, name) = pointer.rsplit_once('/').unwrap_or(("", pointer));
    if let Some(parent) = document
        .pointer_mut(parent)
        .and_then(|parent| parent.as_object_mut())
    {
        parent.remove(name);
    }
    match serde_json::from_value::<T>(document) {
        Ok(_) => format!("{pointer} was read"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn rejects_a_discovery_resource_whose_schemas_miss_its_core_schema() -> serde_json::Result<()> {
    let user_schemas = serde_json::json!(["urn:ietf:params:scim:schemas:core:2.0:User"]);
    let config = read_with(
        include_str!("../fixtures/rfc7643_service_provider_config.json"),
        "/schemas",
        &user_schemas,
    )?;
    let resource_type = read_with(
        include_str!("../fixtures/rfc7643_resource_types.json"),
        "/0/schemas",
        &user_schemas,
    )?;
    let schema = read_with(
        include_str!("../fixtures/rfc7643_schemas.json"),
        "/0/schemas",
        &user_schemas,
    )?;

    let errors = [
        serde_json::from_value::<ServiceProviderConfig>(config).err(),
        serde_json::from_value::<Vec<ResourceType>>(resource_type).err(),
        serde_json::from_value::<Vec<Schema>>(schema).err(),
    ];

    let [config, resource_type, schema] = errors.map(|error| error.map(|error| error.to_string()));
    for (error, core) in [
        (config, "ServiceProviderConfig"),
        (resource_type, "ResourceType"),
        (schema, "Schema"),
    ] {
        let expected = format!("schemas must list urn:ietf:params:scim:schemas:core:2.0:{core}");
        assert!(
            error
                .as_ref()
                .is_some_and(|error| error.contains(&expected)),
            "{core}: {error:?}"
        );
    }
    Ok(())
}

// Returns the JSON `document` with `value` at `pointer`.
fn read_with(
    document: &str,
    pointer: &str,
    value: &serde_json::Value,
) -> serde_json::Result<serde_json::Value> {
    let mut document: serde_json::Value = serde_json::from_str(document)?;
    if let Some(member) = document.pointer_mut(pointer) {
        *member = value.clone();
    }
    Ok(document)
}

#[test]
fn reads_a_discovery_resource_without_schemas() -> serde_json::Result<()> {
    let config = without_schemas(include_str!(
        "../fixtures/rfc7643_service_provider_config.json"
    ))?;
    let resource_type = without_schemas(include_str!("../fixtures/rfc7643_resource_types.json"))?;
    let schema = without_schemas(include_str!("../fixtures/rfc7643_schemas.json"))?;

    let written = [
        serde_json::to_value(serde_json::from_value::<ServiceProviderConfig>(config.0)?)?,
        serde_json::to_value(serde_json::from_value::<Vec<ResourceType>>(
            resource_type.0,
        )?)?,
        serde_json::to_value(serde_json::from_value::<Vec<Schema>>(schema.0)?)?,
    ];

    let schemas = [config.1, resource_type.1, schema.1];
    for (written, schemas) in written.iter().zip(&schemas) {
        let written = written
            .pointer("/schemas")
            .or_else(|| written.pointer("/0/schemas"));
        assert_eq!(written, schemas.as_ref());
    }
    Ok(())
}

// Returns the JSON `document`, or its first item, without "schemas", and
// the "schemas" removed.
fn without_schemas(
    document: &str,
) -> serde_json::Result<(serde_json::Value, Option<serde_json::Value>)> {
    let mut document: serde_json::Value = serde_json::from_str(document)?;
    let object = match document.as_array_mut() {
        Some(items) => items.first_mut(),
        None => Some(&mut document),
    };
    let schemas = object
        .and_then(|object| object.as_object_mut())
        .and_then(|object| object.remove("schemas"));
    Ok((document, schemas))
}

#[test]
fn keeps_an_unknown_member_of_a_discovery_resource_on_roundtrip() -> serde_json::Result<()> {
    let vendor = serde_json::json!({ "tier": "gold" });
    let config: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/rfc7643_service_provider_config.json"
    ))?;
    let resource_types: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_resource_types.json"))?;
    let schemas: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/rfc7643_schemas.json"))?;
    let documents = [
        (with_member(config, "", &vendor), "ServiceProviderConfig"),
        (with_member(resource_types, "/0", &vendor), "ResourceType"),
        (with_member(schemas.clone(), "/0", &vendor), "Schema"),
        (
            with_member(schemas, "/0/attributes/0", &vendor),
            "attribute",
        ),
    ];

    for (document, kind) in documents {
        let written = match kind {
            "ServiceProviderConfig" => serde_json::to_value(serde_json::from_value::<
                ServiceProviderConfig,
            >(document.clone())?)?,
            "ResourceType" => serde_json::to_value(serde_json::from_value::<Vec<ResourceType>>(
                document.clone(),
            )?)?,
            _ => serde_json::to_value(serde_json::from_value::<Vec<Schema>>(document.clone())?)?,
        };
        assert_eq!(written, document, "{kind}");
    }
    Ok(())
}

// Returns `document` with the member "x-vendor" in the object at `pointer`.
fn with_member(
    mut document: serde_json::Value,
    pointer: &str,
    value: &serde_json::Value,
) -> serde_json::Value {
    if let Some(object) = document
        .pointer_mut(pointer)
        .and_then(|object| object.as_object_mut())
    {
        object.insert("x-vendor".into(), value.clone());
    }
    document
}

#[test]
fn keeps_an_authentication_scheme_type_outside_the_canonical_values() -> serde_json::Result<()> {
    let config = read_with(
        include_str!("../fixtures/rfc7643_service_provider_config.json"),
        "/authenticationSchemes/0/type",
        &serde_json::json!("bearer"),
    )?;

    let config: ServiceProviderConfig = serde_json::from_value(config)?;

    let scheme_type = config
        .authentication_schemes
        .first()
        .map(|scheme| &scheme.r#type);
    assert_eq!(
        scheme_type,
        Some(&AuthenticationSchemeType::Custom("bearer".into()))
    );
    Ok(())
}

#[test]
fn builds_a_schema_of_the_service_provider() -> serde_json::Result<()> {
    let schema = Schema::new(
        "urn:example:params:scim:schemas:core:2.0:Badge",
        vec![SchemaAttribute::string("code", "The code of the badge.")],
    );

    assert_eq!(
        serde_json::to_value(&schema)?,
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Schema"],
            "id": "urn:example:params:scim:schemas:core:2.0:Badge",
            "attributes": [{
                "name": "code",
                "type": "string",
                "multiValued": false,
                "description": "The code of the badge.",
                "required": false,
                "caseExact": false,
                "mutability": "readWrite",
                "returned": "default",
                "uniqueness": "none",
            }],
        })
    );
    Ok(())
}

#[test]
fn builds_a_resource_type_of_the_service_provider() -> serde_json::Result<()> {
    let mut resource_type = ResourceType::new(
        "Badge",
        "/Badges",
        "urn:example:params:scim:schemas:core:2.0:Badge",
    );
    resource_type.schema_extensions.push(SchemaExtension::new(
        "urn:example:params:scim:schemas:extension:access:2.0:Badge",
        true,
    ));

    assert_eq!(
        serde_json::to_value(&resource_type)?,
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
            "id": "Badge",
            "name": "Badge",
            "endpoint": "/Badges",
            "schema": "urn:example:params:scim:schemas:core:2.0:Badge",
            "schemaExtensions": [{
                "schema": "urn:example:params:scim:schemas:extension:access:2.0:Badge",
                "required": true,
            }],
        })
    );
    Ok(())
}

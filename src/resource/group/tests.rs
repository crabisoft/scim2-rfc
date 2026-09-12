use super::*;

#[test]
fn deserializes_group_with_members_and_extensions() {
    let input = serde_json::json!({
        "schemas": [
            "urn:ietf:params:scim:schemas:core:2.0:Group",
            "urn:example:params:scim:schemas:extension:team:2.0:Group",
        ],
        "id": "e9e30dba-f08f-4109-8486-d5c6a331660a",
        "displayName": "Engineering",
        "members": [{
            "value": "2819c223-7f76-453a-919d-413861904646",
            "$ref": "https://example.com/v2/Users/2819c223-7f76-453a-919d-413861904646",
            "display": "Babs Jensen"
        }],
        "urn:example:params:scim:schemas:extension:team:2.0:Group": { "costCenter": "4130" },
    });

    let group: Group = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(group.display_name.as_deref(), Some("Engineering"));
    assert_eq!(
        group
            .members
            .first()
            .and_then(|member| member.value.as_deref()),
        Some("2819c223-7f76-453a-919d-413861904646")
    );
    assert_eq!(serde_json::to_value(&group).unwrap(), input);
}

#[test]
fn keeps_a_group_without_members_on_roundtrip() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "displayName": "Empty team",
    });

    let group: Group = serde_json::from_value(input.clone()).unwrap();

    assert!(group.members.is_empty());
    assert_eq!(serde_json::to_value(&group).unwrap(), input);
}

#[test]
fn keeps_a_member_with_only_a_value_on_roundtrip() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "displayName": "Engineering",
        "members": [{ "value": "2819c223-7f76-453a-919d-413861904646" }],
    });

    let group: Group = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(serde_json::to_value(&group).unwrap(), input);
}

#[test]
fn redacts_pii_in_group_debug_output() {
    let group: Group = serde_json::from_value(serde_json::json!({
        "displayName": "Engineering",
        "members": [{ "value": "2819c223", "display": "Babs Jensen", "label": "secret-lead" }],
        "urn:example:params:scim:schemas:extension:team:2.0:Group": {
            "owner": "bjensen@example.com"
        },
    }))
    .unwrap();

    let debug = format!("{group:?}");

    assert!(!debug.contains("Babs Jensen"), "{debug}");
    assert!(!debug.contains("bjensen@example.com"), "{debug}");
    assert!(!debug.contains("secret-lead"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn shows_member_ids_in_group_debug_output() {
    let group: Group = serde_json::from_value(serde_json::json!({
        "displayName": "Engineering",
        "members": [{ "value": "2819c223", "display": "Babs Jensen" }],
    }))
    .unwrap();

    let debug = format!("{group:?}");

    assert!(debug.contains("2819c223"), "{debug}");
}

#[test]
fn reads_a_group_without_display_name() {
    // RFC 7644 §3.9: a response to attributes=members has no displayName.
    let group: Result<Group, _> = serde_json::from_value(serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "id": "e9e30dba",
        "members": [],
    }));

    assert_eq!(
        group.ok().map(|group| group.display_name.is_none()),
        Some(true)
    );
}

#[test]
fn reads_the_id_external_id_and_meta_of_a_group() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "id": "e9e30dba-f08f-4109-8486-d5c6a331660a",
        "externalId": "tour-guides",
        "displayName": "Tour Guides",
        "meta": {
            "resourceType": "Group",
            "created": "2010-01-23T04:56:22Z",
            "lastModified": "2011-05-13T04:42:34Z",
            "version": "W/\"3694e05e9dff592\"",
            "location": "https://example.com/v2/Groups/e9e30dba-f08f-4109-8486-d5c6a331660a",
        },
    });

    let group: Group = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(
        group.id.as_ref().map(ResourceId::as_str),
        Some("e9e30dba-f08f-4109-8486-d5c6a331660a")
    );
    assert_eq!(
        group.external_id.as_ref().map(ExternalId::as_str),
        Some("tour-guides")
    );
    let resource_type = group
        .meta
        .as_ref()
        .and_then(|meta| meta.resource_type.as_deref());
    assert_eq!(resource_type, Some("Group"));
    assert_eq!(serde_json::to_value(&group).unwrap(), input);
}

#[test]
fn reads_the_type_of_a_member() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "displayName": "Tour Guides",
        "members": [
            { "value": "2819c223", "type": "User" },
            { "value": "fc348aa8", "type": "Group" },
            { "value": "a1b2c3d4", "type": "Device" },
        ],
    });

    let group: Group = serde_json::from_value(input.clone()).unwrap();

    let types: Vec<_> = group
        .members
        .iter()
        .map(|member| member.r#type.clone())
        .collect();
    assert_eq!(
        types,
        [
            Some(MemberType::User),
            Some(MemberType::Group),
            Some(MemberType::Custom("Device".into())),
        ]
    );
    assert_eq!(serde_json::to_value(&group).unwrap(), input);
}

#[test]
fn maps_each_canonical_member_type_both_ways() {
    let canonical = [("User", MemberType::User), ("Group", MemberType::Group)];

    for (text, member_type) in canonical {
        assert_eq!(MemberType::from(text.to_owned()), member_type);
        assert_eq!(String::from(member_type), text);
    }
}

#[test]
fn rejects_a_group_with_an_empty_id() {
    let Err(error) = serde_json::from_value::<Group>(serde_json::json!({
        "id": "",
        "displayName": "Tour Guides",
    })) else {
        panic!("a group with an empty id must be rejected");
    };

    assert!(
        error.to_string().contains("id must not be empty"),
        "{error}"
    );
}

#[test]
fn rejects_a_group_with_an_empty_external_id() {
    let Err(error) = serde_json::from_value::<Group>(serde_json::json!({
        "externalId": "",
        "displayName": "Tour Guides",
    })) else {
        panic!("a group with an empty externalId must be rejected");
    };

    assert!(
        error.to_string().contains("externalId must not be empty"),
        "{error}"
    );
}

#[test]
fn reads_a_member_without_value() {
    // RFC 7644 §3.9: a response to attributes=members.display has members
    // without value.
    let group: Result<Group, _> = serde_json::from_value(serde_json::json!({
        "id": "e9e30dba",
        "members": [{ "display": "Babs Jensen" }],
    }));

    let value = group
        .ok()
        .and_then(|group| group.members.first().map(|member| member.value.is_none()));
    assert_eq!(value, Some(true));
}

#[test]
fn keeps_an_unknown_sub_attribute_of_a_member_on_roundtrip() {
    let members = serde_json::json!([{ "value": "2819c223", "label": "lead" }]);

    let group: Group = serde_json::from_value(serde_json::json!({
        "displayName": "Engineering",
        "members": members,
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&group).unwrap().get("members"),
        Some(&members)
    );
}

#[test]
fn writes_the_schemas_of_a_group_from_its_attributes() {
    let mut group = Group::new("Engineering");
    group.extensions.insert(
        "urn:example:params:scim:schemas:extension:team:2.0:Group".into(),
        serde_json::json!({ "costCenter": "4130" }),
    );

    assert_eq!(
        serde_json::to_value(&group).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:Group",
            "urn:example:params:scim:schemas:extension:team:2.0:Group",
        ]))
    );
}

#[test]
fn writes_the_schemas_of_a_group_and_not_the_schemas_read() {
    let group: Group = serde_json::from_value(serde_json::json!({
        "schemas": [
            "urn:ietf:params:scim:schemas:core:2.0:Group",
            "urn:example:params:scim:schemas:extension:team:2.0:Group",
        ],
        "displayName": "Engineering",
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&group).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:Group"
        ]))
    );
}

#[test]
fn rejects_schemas_without_the_core_schema_of_a_group() {
    let Err(error) = serde_json::from_value::<Group>(serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "displayName": "Engineering",
    })) else {
        panic!("schemas without the core schema must be rejected");
    };

    assert!(
        error
            .to_string()
            .contains("schemas must list urn:ietf:params:scim:schemas:core:2.0:Group"),
        "{error}"
    );
}

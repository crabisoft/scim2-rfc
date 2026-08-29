use serde_json::json;

use super::*;

#[test]
fn declares_the_user_resource_type() {
    let json = serde_json::to_value(ResourceType::user()).unwrap();

    assert_eq!(
        json,
        json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
            "id": "User",
            "name": "User",
            "endpoint": "/Users",
            "description": "User Account",
            "schema": "urn:ietf:params:scim:schemas:core:2.0:User",
            "schemaExtensions": [{
                "schema": "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User",
                "required": false,
            }],
        })
    );
}

#[test]
fn declares_the_group_resource_type() {
    let json = serde_json::to_value(ResourceType::group()).unwrap();

    assert_eq!(
        json,
        json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
            "id": "Group",
            "name": "Group",
            "endpoint": "/Groups",
            "description": "Group",
            "schema": "urn:ietf:params:scim:schemas:core:2.0:Group",
        })
    );
}

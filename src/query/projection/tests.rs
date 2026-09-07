use serde_json::{Value, json};

use super::*;
use crate::{Returned, Schema, SchemaAttribute};

fn a_user() -> Value {
    json!({
        "schemas": [
            "urn:ietf:params:scim:schemas:core:2.0:User",
            "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User"
        ],
        "id": "2819c223-7f76-453a-919d-413861904646",
        "userName": "bjensen",
        "name": { "givenName": "Barbara", "familyName": "Jensen" },
        "emails": [
            { "value": "bjensen@example.com", "type": "work", "primary": true },
            { "value": "babs@jensen.org", "type": "home" }
        ],
        "password": "t1meMa$heen",
        "meta": { "resourceType": "User", "created": "2010-01-23T04:56:22Z" },
        "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User": {
            "employeeNumber": "701984",
            "department": "Tour Operations"
        }
    })
}

fn project(attributes: Option<&str>, excluded_attributes: Option<&str>) -> Value {
    let core = Schema::user();
    let extensions = [Schema::enterprise_user()];
    Projection::new(attributes, excluded_attributes)
        .unwrap()
        .apply(&a_user(), &core, &extensions)
}

#[test]
fn returns_the_requested_attributes_and_those_always_returned() {
    assert_eq!(
        project(Some("userName"), None),
        json!({
            "schemas": [
                "urn:ietf:params:scim:schemas:core:2.0:User",
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User"
            ],
            "id": "2819c223-7f76-453a-919d-413861904646",
            "userName": "bjensen"
        })
    );
}

#[test]
fn never_returns_an_attribute_that_is_never_returned() {
    let mut expected = a_user();
    expected.as_object_mut().unwrap().remove("password");

    assert_eq!(project(None, None), expected);
}

#[test]
fn removes_the_excluded_attributes_but_not_those_always_returned() {
    let mut expected = a_user();
    let object = expected.as_object_mut().unwrap();
    object.remove("password");
    object.remove("emails");

    assert_eq!(project(None, Some("emails, schemas,id")), expected);
}

#[test]
fn rejects_both_lists_together() {
    assert!(matches!(
        Projection::new(Some("userName"), Some("emails")),
        Err(Error::InvalidValue(_))
    ));
}

#[test]
fn rejects_a_name_that_is_not_an_attribute_path() {
    for names in ["user name", r#"emails[type eq "work"]"#] {
        assert!(
            matches!(
                Projection::new(Some(names), None),
                Err(Error::InvalidPath(_))
            ),
            "{names}"
        );
        assert!(
            matches!(
                Projection::new(None, Some(names)),
                Err(Error::InvalidPath(_))
            ),
            "{names}"
        );
    }
}

#[test]
fn returns_only_the_requested_sub_attributes() {
    let projected = project(Some("emails.value,name.givenName"), None);

    assert_eq!(
        projected.get("emails"),
        Some(&json!([{ "value": "bjensen@example.com" }, { "value": "babs@jensen.org" }]))
    );
    assert_eq!(
        projected.get("name"),
        Some(&json!({ "givenName": "Barbara" }))
    );
}

#[test]
fn removes_the_excluded_sub_attributes() {
    let projected = project(None, Some("emails.type"));

    assert_eq!(
        projected.get("emails"),
        Some(&json!([
            { "value": "bjensen@example.com", "primary": true },
            { "value": "babs@jensen.org" }
        ]))
    );
    assert_eq!(projected.get("userName"), Some(&json!("bjensen")));
}

const ENTERPRISE: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

#[test]
fn selects_an_extension_or_its_attributes_by_their_uri() {
    let extension = |attributes: Option<&str>, excluded: Option<&str>| {
        project(attributes, excluded).get(ENTERPRISE).cloned()
    };
    let department = format!("{ENTERPRISE}:department");
    let employee_number = format!("{ENTERPRISE}:employeeNumber");

    assert_eq!(
        extension(Some(ENTERPRISE), None),
        Some(json!({ "employeeNumber": "701984", "department": "Tour Operations" }))
    );
    assert_eq!(
        extension(Some(&department), None),
        Some(json!({ "department": "Tour Operations" }))
    );
    assert_eq!(
        extension(None, Some(&employee_number)),
        Some(json!({ "department": "Tour Operations" }))
    );
    assert_eq!(extension(None, Some(ENTERPRISE)), None);
    assert_eq!(extension(Some("department"), None), None);
}

#[test]
fn reads_attribute_names_whatever_their_case_and_core_uri() {
    for names in [
        "USERNAME",
        "urn:ietf:params:scim:schemas:core:2.0:User:userName",
        "URN:IETF:PARAMS:SCIM:SCHEMAS:CORE:2.0:USER:userName",
    ] {
        assert_eq!(
            project(Some(names), None).get("userName"),
            Some(&json!("bjensen")),
            "{names}"
        );
    }
}

#[test]
fn selects_a_sub_attribute_of_meta() {
    assert_eq!(
        project(Some("meta.created"), None).get("meta"),
        Some(&json!({ "created": "2010-01-23T04:56:22Z" }))
    );
}

#[test]
fn ignores_an_unknown_attribute_name() {
    assert_eq!(
        project(Some("unknownAttribute"), None),
        json!({
            "schemas": [
                "urn:ietf:params:scim:schemas:core:2.0:User",
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User"
            ],
            "id": "2819c223-7f76-453a-919d-413861904646"
        })
    );
    assert_eq!(project(None, Some("unknownAttribute")), project(None, None));
}

/// Projects a user whose schema has an attribute returned on request only,
/// and a sub-attribute never returned.
fn project_with_request_and_never(attributes: Option<&str>, excluded: Option<&str>) -> Value {
    let mut core = Schema::user();
    core.attributes.push(SchemaAttribute {
        returned: Returned::Request,
        ..SchemaAttribute::string("employeeCode", "A code returned on request.")
    });
    core.attributes.push(SchemaAttribute::complex(
        "badge",
        "A badge.",
        vec![
            SchemaAttribute {
                returned: Returned::Never,
                ..SchemaAttribute::string("code", "A code never returned.")
            },
            SchemaAttribute::string("label", "A label."),
        ],
    ));
    let resource = json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "id": "2819c223",
        "userName": "bjensen",
        "employeeCode": "E-42",
        "badge": { "code": "1234", "label": "Visitor" }
    });
    Projection::new(attributes, excluded)
        .unwrap()
        .apply(&resource, &core, &[])
}

#[test]
fn returns_an_attribute_returned_on_request_only_when_requested() {
    let code = |attributes, excluded| {
        project_with_request_and_never(attributes, excluded)
            .get("employeeCode")
            .cloned()
    };

    assert_eq!(code(None, None), None);
    assert_eq!(code(None, Some("userName")), None);
    assert_eq!(code(Some("employeeCode"), None), Some(json!("E-42")));
}

#[test]
fn never_returns_a_sub_attribute_that_is_never_returned() {
    let badge = |attributes, excluded| {
        project_with_request_and_never(attributes, excluded)
            .get("badge")
            .cloned()
    };

    assert_eq!(badge(None, None), Some(json!({ "label": "Visitor" })));
    assert_eq!(
        badge(Some("badge"), None),
        Some(json!({ "label": "Visitor" }))
    );
    assert_eq!(
        badge(None, Some("userName")),
        Some(json!({ "label": "Visitor" }))
    );
}

#[test]
fn reads_an_empty_list_as_a_missing_parameter() {
    let default = project(None, None);

    for (attributes, excluded) in [
        (Some(""), None),
        (None, Some("")),
        (Some(" , ,"), None),
        (Some(""), Some("")),
    ] {
        assert_eq!(
            project(attributes, excluded),
            default,
            "{attributes:?} {excluded:?}"
        );
    }
    assert_eq!(
        project(Some(""), Some("emails")),
        project(None, Some("emails"))
    );
}

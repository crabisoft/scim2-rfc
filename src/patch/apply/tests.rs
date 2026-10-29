use serde_json::{Value, json};

use super::*;
use crate::{Error, Schema, SchemaAttribute};

fn a_user() -> Value {
    json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "id": "2819c223",
        "userName": "bjensen",
        "title": "Tour Guide",
        "active": true,
        "emails": [
            { "value": "bjensen@example.com", "type": "work", "primary": true },
            { "value": "babs@jensen.org", "type": "home" }
        ]
    })
}

/// Returns `resource` with `key` set to `value`.
fn with(mut resource: Value, key: &str, value: Value) -> Value {
    resource.as_object_mut().unwrap().insert(key.into(), value);
    resource
}

fn patch(resource: &Value, operations: Value) -> Result<Value, Error> {
    let request = PatchRequest::try_from(json!({
        "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
        "Operations": operations,
    }))
    .unwrap();
    request.apply(resource, &Schema::user(), &[Schema::enterprise_user()])
}

#[test]
fn replaces_the_value_of_an_attribute() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "title", "value": "CTO" }]),
    );

    assert_eq!(patched.ok(), Some(with(a_user(), "title", json!("CTO"))));
}

#[test]
fn sets_a_single_valued_attribute_with_add_or_a_missing_one_with_replace() {
    for op in ["add", "replace"] {
        let patched = patch(
            &a_user(),
            json!([{ "op": op, "path": "nickName", "value": "Babs" }]),
        );

        assert_eq!(
            patched.ok(),
            Some(with(a_user(), "nickName", json!("Babs"))),
            "{op}"
        );
    }
}

#[test]
fn rejects_an_add_or_replace_without_value() {
    for op in ["add", "replace"] {
        let patched = patch(&a_user(), json!([{ "op": op, "path": "nickName" }]));

        assert!(matches!(patched, Err(Error::InvalidValue(_))), "{op}");
    }
}

#[test]
fn finds_the_attribute_whatever_the_case_of_the_path() {
    let replaced = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "TITLE", "value": "CTO" }]),
    );
    let added = patch(
        &a_user(),
        json!([{ "op": "add", "path": "NICKNAME", "value": "Babs" }]),
    );

    assert_eq!(replaced.ok(), Some(with(a_user(), "title", json!("CTO"))));
    assert_eq!(added.ok(), Some(with(a_user(), "nickName", json!("Babs"))));
}

#[test]
fn writes_a_sub_attribute_and_creates_its_parent_if_needed() {
    let added = patch(
        &a_user(),
        json!([{ "op": "add", "path": "name.givenName", "value": "Jean" }]),
    );
    let named = with(
        a_user(),
        "name",
        json!({ "givenName": "Barbara", "familyName": "Jensen" }),
    );
    let replaced = patch(
        &named,
        json!([{ "op": "replace", "path": "name.familyName", "value": "Martin" }]),
    );

    assert_eq!(
        added.ok(),
        Some(with(a_user(), "name", json!({ "givenName": "Jean" })))
    );
    assert_eq!(
        replaced.ok(),
        Some(with(
            a_user(),
            "name",
            json!({ "givenName": "Barbara", "familyName": "Martin" })
        ))
    );
}

#[test]
fn appends_to_a_multi_valued_attribute_with_add() {
    let other = json!({ "value": "b@other.org", "type": "other" });
    let emails = |extra: Value| {
        json!([
            { "value": "bjensen@example.com", "type": "work", "primary": true },
            { "value": "babs@jensen.org", "type": "home" },
            extra
        ])
    };

    for value in [json!([other]), other.clone()] {
        let patched = patch(
            &a_user(),
            json!([{ "op": "add", "path": "emails", "value": value }]),
        );

        assert_eq!(
            patched.ok(),
            Some(with(a_user(), "emails", emails(other.clone())))
        );
    }
    let created = patch(
        &a_user(),
        json!([{ "op": "add", "path": "ims", "value": [{ "value": "babs" }] }]),
    );
    assert_eq!(
        created.ok(),
        Some(with(a_user(), "ims", json!([{ "value": "babs" }])))
    );
}

#[test]
fn changes_nothing_when_add_brings_a_value_already_there() {
    let existing = json!({ "value": "babs@jensen.org", "type": "home" });

    let patched = patch(
        &a_user(),
        json!([{ "op": "add", "path": "emails", "value": [existing] }]),
    );

    assert_eq!(patched.ok(), Some(a_user()));
}

#[test]
fn applies_each_key_of_the_value_when_the_path_is_missing() {
    for op in ["add", "replace"] {
        let patched = patch(
            &a_user(),
            json!([{ "op": op, "value": { "active": false, "name.givenName": "Kkom" } }]),
        );

        let expected = with(
            with(a_user(), "active", json!(false)),
            "name",
            json!({ "givenName": "Kkom" }),
        );
        assert_eq!(patched.ok(), Some(expected), "{op}");

        let not_an_object = patch(&a_user(), json!([{ "op": op, "value": "x" }]));
        assert!(matches!(not_an_object, Err(Error::InvalidValue(_))), "{op}");
    }
}

fn without(mut resource: Value, key: &str) -> Value {
    resource.as_object_mut().unwrap().remove(key);
    resource
}

#[test]
fn removes_an_attribute_or_a_sub_attribute() {
    let named = with(
        a_user(),
        "name",
        json!({ "givenName": "Barbara", "familyName": "Jensen" }),
    );
    let cases = [
        ("title", a_user(), without(a_user(), "title")),
        ("emails", a_user(), without(a_user(), "emails")),
        (
            "name.givenName",
            named.clone(),
            with(a_user(), "name", json!({ "familyName": "Jensen" })),
        ),
        (
            "name.givenName",
            with(a_user(), "name", json!({ "givenName": "Barbara" })),
            a_user(),
        ),
    ];

    for (path, resource, expected) in cases {
        let patched = patch(&resource, json!([{ "op": "remove", "path": path }]));

        assert_eq!(patched.ok(), Some(expected), "{path}");
    }
}

#[test]
fn rejects_a_remove_without_path() {
    let patched = patch(&a_user(), json!([{ "op": "remove" }]));

    assert!(matches!(patched, Err(Error::NoTarget(_))));
}

fn a_group() -> Value {
    json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
        "id": "e9e30dba",
        "displayName": "Tour Guides",
        "members": [{ "value": "u1", "display": "Babs" }, { "value": "u2" }]
    })
}

fn patch_group(resource: &Value, operations: Value) -> Result<Value, Error> {
    let request = PatchRequest::try_from(json!({
        "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
        "Operations": operations,
    }))
    .unwrap();
    request.apply(resource, &Schema::group(), &[])
}

#[test]
fn removes_the_values_that_match_the_filter_of_the_path() {
    let remove = |filter: &str| {
        patch_group(
            &a_group(),
            json!([{ "op": "remove", "path": format!("members[{filter}]") }]),
        )
    };

    assert_eq!(
        remove(r#"value eq "u1""#).ok(),
        Some(with(a_group(), "members", json!([{ "value": "u2" }])))
    );
    assert_eq!(remove(r#"value eq "absent""#).ok(), Some(a_group()));
    assert_eq!(remove("value pr").ok(), Some(without(a_group(), "members")));
}

#[test]
fn removes_a_sub_attribute_of_the_selected_values() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "remove", "path": r#"emails[type eq "work"].primary"# }]),
    );

    let emails = json!([
        { "value": "bjensen@example.com", "type": "work" },
        { "value": "babs@jensen.org", "type": "home" }
    ]);
    assert_eq!(patched.ok(), Some(with(a_user(), "emails", emails)));
}

#[test]
fn replaces_the_selected_values_or_their_sub_attribute() {
    let home = json!({ "value": "babs@jensen.org", "type": "home" });
    let whole = patch(
        &a_user(),
        json!([{
            "op": "replace",
            "path": r#"emails[type eq "work"]"#,
            "value": { "value": "new@example.com", "type": "work" }
        }]),
    );
    let sub = patch(
        &a_user(),
        json!([{ "op": "replace", "path": r#"emails[type eq "work"].value"#, "value": "new@example.com" }]),
    );

    assert_eq!(
        whole.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([{ "value": "new@example.com", "type": "work" }, home])
        ))
    );
    assert_eq!(
        sub.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([{ "value": "new@example.com", "type": "work", "primary": true }, home])
        ))
    );
}

#[test]
fn rejects_a_replace_whose_filter_selects_no_value() {
    let cases = [
        (r#"emails[type eq "other"].value"#, json!("x")),
        (r#"ims[type eq "aim"]"#, json!({ "value": "x" })),
    ];
    for (path, value) in cases {
        let patched = patch(
            &a_user(),
            json!([{ "op": "replace", "path": path, "value": value }]),
        );

        assert!(matches!(patched, Err(Error::NoTarget(_))), "{path}");
    }
}

#[test]
fn adds_sub_attributes_to_the_selected_values() {
    let home = json!({ "value": "babs@jensen.org", "type": "home" });
    let work = |extra: (&str, &str)| {
        let mut work = json!({ "value": "bjensen@example.com", "type": "work", "primary": true });
        work.as_object_mut()
            .unwrap()
            .insert(extra.0.into(), json!(extra.1));
        json!([work, home])
    };
    let sub = patch(
        &a_user(),
        json!([{ "op": "add", "path": r#"emails[type eq "work"].display"#, "value": "Work" }]),
    );
    let merged = patch(
        &a_user(),
        json!([{ "op": "add", "path": r#"emails[type eq "work"]"#, "value": { "display": "Work" } }]),
    );
    let unmatched = patch(
        &a_user(),
        json!([{ "op": "add", "path": r#"emails[type eq "other"].value"#, "value": "o@x.org" }]),
    );

    assert_eq!(
        sub.ok(),
        Some(with(a_user(), "emails", work(("display", "Work"))))
    );
    assert_eq!(
        merged.ok(),
        Some(with(a_user(), "emails", work(("display", "Work"))))
    );
    assert!(matches!(unmatched, Err(Error::NoTarget(_))));

    let not_an_object = patch(
        &a_user(),
        json!([{ "op": "add", "path": r#"emails[type eq "work"]"#, "value": "Work" }]),
    );
    assert!(matches!(not_an_object, Err(Error::InvalidValue(_))));
}

#[test]
fn removes_the_simple_values_that_match_a_comparison_path() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let core = "urn:ietf:params:scim:schemas:core:2.0:User";
    let user = with(a_user(), "schemas", json!([core, enterprise]));
    let path = format!(r#"schemas eq "{enterprise}""#);

    let removed = patch(&user, json!([{ "op": "remove", "path": path }]));
    let replaced = patch(
        &user,
        json!([{ "op": "replace", "path": path, "value": "x" }]),
    );

    assert_eq!(removed.ok(), Some(with(a_user(), "schemas", json!([core]))));
    assert!(matches!(replaced, Err(Error::InvalidPath(_))));
}

#[test]
fn removes_only_the_listed_values_when_a_remove_has_a_value() {
    let remove = |value: Value| {
        patch_group(
            &a_group(),
            json!([{ "op": "Remove", "path": "members", "value": value }]),
        )
    };

    assert_eq!(
        remove(json!([{ "value": "u1" }])).ok(),
        Some(with(a_group(), "members", json!([{ "value": "u2" }])))
    );
    assert_eq!(remove(json!([{ "value": "absent" }])).ok(), Some(a_group()));
}

#[test]
fn rejects_a_change_to_a_read_only_or_required_attribute() {
    let user_operations = [
        json!({ "op": "replace", "path": "id", "value": "other" }),
        json!({ "op": "add", "path": "meta.lastModified", "value": "2011-05-13T04:42:34Z" }),
        json!({ "op": "remove", "path": "groups" }),
        json!({ "op": "remove", "path": "userName" }),
        json!({ "op": "replace", "value": { "id": "other" } }),
    ];
    for operation in user_operations {
        let patched = patch(&a_user(), json!([operation]));

        assert!(matches!(patched, Err(Error::Mutability(_))), "{operation}");
    }
    let group_operations = [
        json!({ "op": "remove", "path": "displayName" }),
        json!({ "op": "replace", "path": r#"members[value eq "u1"].value"#, "value": "u3" }),
    ];
    for operation in group_operations {
        let patched = patch_group(&a_group(), json!([operation]));

        assert!(matches!(patched, Err(Error::Mutability(_))), "{operation}");
    }
}

#[test]
fn writes_a_write_only_attribute() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "password", "value": "t1meMa$heen" }]),
    );

    assert_eq!(
        patched.ok(),
        Some(with(a_user(), "password", json!("t1meMa$heen")))
    );
}

#[test]
fn adds_an_immutable_sub_attribute_that_has_no_value() {
    let group = with(a_group(), "members", json!([{ "display": "No id" }]));

    let patched = patch_group(
        &group,
        json!([{ "op": "add", "path": r#"members[display eq "No id"].value"#, "value": "u9" }]),
    );

    assert_eq!(
        patched.ok(),
        Some(with(
            a_group(),
            "members",
            json!([{ "display": "No id", "value": "u9" }])
        ))
    );
}

#[test]
fn keeps_one_primary_value_after_an_add_or_replace() {
    let added = patch(
        &a_user(),
        json!([{ "op": "add", "path": "emails", "value": [{ "value": "n@new.org", "primary": true }] }]),
    );
    let replaced = patch(
        &a_user(),
        json!([{ "op": "replace", "path": r#"emails[type eq "home"].primary"#, "value": true }]),
    );

    assert_eq!(
        added.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([
                { "value": "bjensen@example.com", "type": "work", "primary": false },
                { "value": "babs@jensen.org", "type": "home" },
                { "value": "n@new.org", "primary": true }
            ])
        ))
    );
    assert_eq!(
        replaced.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([
                { "value": "bjensen@example.com", "type": "work", "primary": false },
                { "value": "babs@jensen.org", "type": "home", "primary": true }
            ])
        ))
    );
}

#[test]
fn reads_the_text_true_or_false_as_a_boolean_for_a_boolean_attribute() {
    let deactivated = patch(
        &a_user(),
        json!([{ "op": "Replace", "path": "active", "value": "False" }]),
    );
    let primary = patch(
        &a_user(),
        json!([{ "op": "replace", "path": r#"emails[type eq "work"].primary"#, "value": "TRUE" }]),
    );
    let unknown_text = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "active", "value": "no" }]),
    );
    let title = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "title", "value": "False" }]),
    );

    assert_eq!(
        deactivated.ok(),
        Some(with(a_user(), "active", json!(false)))
    );
    assert_eq!(primary.ok(), Some(a_user()));
    assert!(matches!(unknown_text, Err(Error::InvalidValue(_))));
    assert_eq!(title.ok(), Some(with(a_user(), "title", json!("False"))));
}

const ENTERPRISE: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

#[test]
fn writes_an_extension_attribute_and_adds_the_extension_to_the_schemas() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "add", "path": format!("{ENTERPRISE}:employeeNumber"), "value": "701984" }]),
    );

    let expected = with(
        with(
            a_user(),
            "schemas",
            json!(["urn:ietf:params:scim:schemas:core:2.0:User", ENTERPRISE]),
        ),
        ENTERPRISE,
        json!({ "employeeNumber": "701984" }),
    );
    assert_eq!(patched.ok(), Some(expected.clone()));

    let removed = patch(
        &expected,
        json!([{ "op": "remove", "path": format!("{ENTERPRISE}:employeeNumber") }]),
    );
    assert_eq!(removed.ok(), Some(a_user()));
}

#[test]
fn reads_a_whole_extension_in_the_value_of_an_operation_without_path() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "add", "value": { ENTERPRISE: { "department": "Tour Operations" } } }]),
    );

    let expected = with(
        with(
            a_user(),
            "schemas",
            json!(["urn:ietf:params:scim:schemas:core:2.0:User", ENTERPRISE]),
        ),
        ENTERPRISE,
        json!({ "department": "Tour Operations" }),
    );
    assert_eq!(patched.ok(), Some(expected));
}

#[test]
fn leaves_the_resource_unchanged_when_an_operation_fails() {
    let original = a_user();

    let patched = patch(
        &original,
        json!([
            { "op": "replace", "path": "title", "value": "CTO" },
            { "op": "remove", "path": "userName" }
        ]),
    );

    assert!(matches!(patched, Err(Error::Mutability(_))));
    assert_eq!(original, a_user());
}

#[test]
fn rejects_a_sub_attribute_of_a_multi_valued_attribute_without_filter() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "emails.value", "value": "x" }]),
    );

    assert!(matches!(patched, Err(Error::InvalidPath(_))));
}

#[test]
fn replaces_every_member_of_a_group() {
    let members = json!([{ "value": "u3" }, { "value": "u4" }]);

    let patched = patch_group(
        &a_group(),
        json!([{ "op": "replace", "path": "members", "value": members }]),
    );

    assert_eq!(patched.ok(), Some(with(a_group(), "members", members)));
}

#[test]
fn checks_an_immutable_attribute_against_its_current_value() {
    let mut core = Schema::user();
    core.attributes.push(SchemaAttribute {
        mutability: crate::Mutability::Immutable,
        ..SchemaAttribute::string("badge", "A badge set once.")
    });
    let apply = |resource: &Value, op: &str| {
        PatchRequest::try_from(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": op, "path": "badge", "value": "B-2" }],
        }))
        .unwrap()
        .apply(resource, &core, &[])
    };

    let unassigned = with(a_user(), "badge", Value::Null);
    let assigned = with(a_user(), "badge", json!("B-1"));
    assert_eq!(
        apply(&unassigned, "add").ok(),
        Some(with(a_user(), "badge", json!("B-2")))
    );
    assert!(matches!(apply(&assigned, "add"), Err(Error::Mutability(_))));
    assert!(matches!(
        apply(&unassigned, "replace"),
        Err(Error::Mutability(_))
    ));

    let group = with(a_group(), "members", json!([{ "display": "No id" }]));
    let replaced = patch_group(
        &group,
        json!([{ "op": "replace", "path": r#"members[display eq "No id"].value"#, "value": "u9" }]),
    );
    assert!(matches!(replaced, Err(Error::Mutability(_))));
}

#[test]
fn lists_an_extension_once_in_the_schemas() {
    let user = with(
        with(
            a_user(),
            "schemas",
            json!(["urn:ietf:params:scim:schemas:core:2.0:User", ENTERPRISE]),
        ),
        ENTERPRISE,
        json!({ "employeeNumber": "701984" }),
    );

    let patched = patch(
        &user,
        json!([{ "op": "add", "path": format!("{ENTERPRISE}:department"), "value": "Tour Operations" }]),
    );

    let expected = with(
        user,
        ENTERPRISE,
        json!({ "employeeNumber": "701984", "department": "Tour Operations" }),
    );
    assert_eq!(patched.ok(), Some(expected));
}

#[test]
fn removes_a_listed_simple_value() {
    let core = "urn:ietf:params:scim:schemas:core:2.0:User";
    let user = with(a_user(), "schemas", json!([core, ENTERPRISE]));

    let patched = patch(
        &user,
        json!([{ "op": "remove", "path": "schemas", "value": [ENTERPRISE] }]),
    );

    assert_eq!(patched.ok(), Some(with(a_user(), "schemas", json!([core]))));
}

#[test]
fn names_a_new_sub_attribute_as_the_schema_does() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "add", "path": r#"emails[type eq "home"].DISPLAY"#, "value": "Home" }]),
    );

    let emails = json!([
        { "value": "bjensen@example.com", "type": "work", "primary": true },
        { "value": "babs@jensen.org", "type": "home", "display": "Home" }
    ]);
    assert_eq!(patched.ok(), Some(with(a_user(), "emails", emails)));
}

#[test]
fn rejects_a_value_whose_type_the_attribute_does_not_accept() {
    let operations = [
        json!({ "op": "replace", "path": "title", "value": 42 }),
        json!({ "op": "replace", "path": "active", "value": 1 }),
        json!({ "op": "replace", "path": "userName", "value": true }),
        json!({ "op": "add", "path": "name.givenName", "value": ["Babs"] }),
    ];

    for operation in operations {
        let patched = patch(&a_user(), json!([operation]));

        assert!(
            matches!(patched, Err(Error::InvalidValue(_))),
            "{operation}"
        );
    }
}

#[test]
fn rejects_a_value_whose_shape_the_attribute_does_not_accept() {
    let operations = [
        json!({ "op": "add", "path": "emails", "value": "x" }),
        json!({ "op": "replace", "path": "name", "value": "x" }),
        json!({ "op": "replace", "path": "userName", "value": ["a"] }),
    ];

    for operation in operations {
        let patched = patch(&a_user(), json!([operation]));

        assert!(
            matches!(patched, Err(Error::InvalidValue(_))),
            "{operation}"
        );
    }
}

#[test]
fn checks_the_sub_attributes_of_a_complex_value() {
    let added = patch(
        &a_user(),
        json!([{ "op": "add", "path": "emails", "value": [{ "value": "n@new.org", "primary": "True" }] }]),
    );
    let wrong = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "name", "value": { "givenName": 5 } }]),
    );

    let emails = json!([
        { "value": "bjensen@example.com", "type": "work", "primary": false },
        { "value": "babs@jensen.org", "type": "home" },
        { "value": "n@new.org", "primary": true }
    ]);
    assert_eq!(added.ok(), Some(with(a_user(), "emails", emails)));
    assert!(matches!(wrong, Err(Error::InvalidValue(_))));
}

#[test]
fn accepts_numbers_by_the_type_of_the_attribute() {
    let mut core = Schema::user();
    core.attributes.push(SchemaAttribute {
        r#type: crate::AttributeType::Integer,
        ..SchemaAttribute::string("floor", "A floor number.")
    });
    core.attributes.push(SchemaAttribute {
        r#type: crate::AttributeType::Decimal,
        ..SchemaAttribute::string("ratio", "A ratio.")
    });
    let replace = |path: &str, value: Value| {
        PatchRequest::try_from(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "replace", "path": path, "value": value }],
        }))
        .unwrap()
        .apply(&a_user(), &core, &[])
    };

    assert_eq!(
        replace("floor", json!(3)).ok(),
        Some(with(a_user(), "floor", json!(3)))
    );
    assert_eq!(
        replace("floor", json!(u64::MAX)).ok(),
        Some(with(a_user(), "floor", json!(u64::MAX)))
    );
    assert!(matches!(
        replace("floor", json!(2.5)),
        Err(Error::InvalidValue(_))
    ));
    assert_eq!(
        replace("ratio", json!(2.5)).ok(),
        Some(with(a_user(), "ratio", json!(2.5)))
    );
    assert!(matches!(
        replace("ratio", json!("2")),
        Err(Error::InvalidValue(_))
    ));
}

#[test]
fn refuses_an_add_to_selected_values_of_an_attribute_that_the_schemas_do_not_define() {
    let user = with(a_user(), "badges", json!([{ "kind": "visitor" }]));

    let patched = patch(
        &user,
        json!([{ "op": "add", "path": r#"badges[kind eq "visitor"]"#, "value": "x" }]),
    );

    assert!(matches!(patched, Err(Error::InvalidPath(_))));
}

#[test]
fn unassigns_an_attribute_set_to_null() {
    for op in ["add", "replace"] {
        let patched = patch(
            &a_user(),
            json!([{ "op": op, "path": "title", "value": null }]),
        );

        assert_eq!(patched.ok(), Some(without(a_user(), "title")), "{op}");
    }
    let required = patch(
        &a_user(),
        json!([{ "op": "replace", "path": "userName", "value": null }]),
    );
    assert!(matches!(required, Err(Error::Mutability(_))));
    let primary = patch(
        &a_user(),
        json!([{ "op": "replace", "path": r#"emails[type eq "work"].primary"#, "value": null }]),
    );
    let nested = patch(
        &a_user(),
        json!([{ "op": "add", "path": "emails", "value": [{ "value": "n@new.org", "display": null }] }]),
    );

    assert_eq!(
        primary.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([
                { "value": "bjensen@example.com", "type": "work" },
                { "value": "babs@jensen.org", "type": "home" }
            ])
        ))
    );
    assert_eq!(
        nested.ok(),
        Some(with(
            a_user(),
            "emails",
            json!([
                { "value": "bjensen@example.com", "type": "work", "primary": true },
                { "value": "babs@jensen.org", "type": "home" },
                { "value": "n@new.org", "display": null }
            ])
        ))
    );
}

#[test]
fn accepts_only_a_date_and_a_time_for_a_date_time_attribute() {
    let mut core = Schema::user();
    core.attributes.push(SchemaAttribute {
        r#type: crate::AttributeType::DateTime,
        ..SchemaAttribute::string("hiredAt", "The date and time of hire.")
    });
    let replace = |value: Value| {
        PatchRequest::try_from(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "replace", "path": "hiredAt", "value": value }],
        }))
        .unwrap()
        .apply(&a_user(), &core, &[])
    };

    assert_eq!(
        replace(json!("2011-05-13T06:42:34+02:00")).ok(),
        Some(with(
            a_user(),
            "hiredAt",
            json!("2011-05-13T06:42:34+02:00")
        ))
    );
    // RFC 7643 §2.3.5: a dateTime "MUST include both a date and a time".
    assert!(matches!(
        replace(json!("2011-05-13")),
        Err(Error::InvalidValue(_))
    ));
}

#[test]
fn refuses_a_target_that_the_schemas_do_not_define() {
    // RFC 7644 §3.5.2 and Table 9 of §3.12: "invalidPath" for a path that
    // is "invalid or malformed".
    let operations = [
        json!({ "op": "add", "path": "nickNam", "value": "Babs" }),
        json!({ "op": "replace", "path": "name.middle", "value": "Jane" }),
        json!({ "op": "replace", "path": "urn:example:unknown:2.0:Thing:size", "value": 1 }),
        json!({ "op": "add", "path": "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:costCentre", "value": "4130" }),
        json!({ "op": "replace", "path": "emails[type eq \"work\"].label", "value": "x" }),
        json!({ "op": "remove", "path": "nickNam" }),
        json!({ "op": "remove", "path": "nickNam eq \"Babs\"" }),
        json!({ "op": "add", "value": { "nickNam": "Babs" } }),
    ];

    for operation in operations {
        let patched = patch(&a_user(), json!([operation.clone()]));

        assert!(
            matches!(patched, Err(Error::InvalidPath(_))),
            "{operation}: {patched:?}"
        );
    }
}

/// Returns `user` with the enterprise extension set to `extension`.
fn with_enterprise(user: Value, extension: Value) -> Value {
    let user = with(user, ENTERPRISE, extension);
    with(
        user,
        "schemas",
        json!(["urn:ietf:params:scim:schemas:core:2.0:User", ENTERPRISE]),
    )
}

#[test]
fn adds_or_replaces_the_attributes_of_an_extension_that_the_path_names_as_a_whole() {
    let user = with_enterprise(
        a_user(),
        json!({ "department": "Tour", "division": "Sales" }),
    );

    for op in ["add", "replace"] {
        let patched = patch(
            &user,
            json!([{ "op": op, "path": ENTERPRISE, "value": { "department": "Travel", "costCenter": "4130" } }]),
        );

        // RFC 7644 §3.5.2.3: the sub-attributes that the value does not
        // give are left unchanged.
        let expected = with_enterprise(
            a_user(),
            json!({ "department": "Travel", "division": "Sales", "costCenter": "4130" }),
        );
        assert_eq!(patched.ok(), Some(expected), "{op}");
    }
}

#[test]
fn removes_an_extension_that_the_path_names_as_a_whole() {
    let user = with_enterprise(
        a_user(),
        json!({ "department": "Tour", "division": "Sales" }),
    );

    let patched = patch(&user, json!([{ "op": "remove", "path": ENTERPRISE }]));

    // RFC 7643 §3: "schemas" no longer lists the extension.
    assert_eq!(patched.ok(), Some(a_user()));
}

#[test]
fn refuses_a_value_of_a_whole_extension_that_is_not_an_object() {
    let patched = patch(
        &a_user(),
        json!([{ "op": "add", "path": ENTERPRISE, "value": "Tour" }]),
    );

    assert!(
        matches!(patched, Err(Error::InvalidValue(_))),
        "{patched:?}"
    );
}

#[test]
fn refuses_a_value_with_a_sub_attribute_that_the_schema_does_not_define() {
    let operations = [
        json!({ "op": "add", "path": "emails", "value": [{ "value": "b@example.com", "label": "x" }] }),
        json!({ "op": "replace", "path": "name", "value": { "givenName": "Barbara", "middle": "J" } }),
        json!({ "op": "add", "value": { "name": { "givenName": "Barbara", "middle": "J" } } }),
    ];

    for operation in operations {
        let patched = patch(&a_user(), json!([operation.clone()]));

        assert!(
            matches!(patched, Err(Error::InvalidValue(_))),
            "{operation}: {patched:?}"
        );
    }
}

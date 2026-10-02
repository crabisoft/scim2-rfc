use serde_json::{Value, json};

use super::*;
use crate::{SchemaAttribute, UsernameCaseMapped};

// Sorts users that have only the attribute `name`, with the values in
// `values`, and returns these values in the sorted order.
fn sorted(
    sort_by: &str,
    sort_order: Option<&str>,
    name: &str,
    values: &[Value],
) -> Result<Vec<Value>, Error> {
    let (core, extensions) = (Schema::user(), [Schema::enterprise_user()]);
    let sort = Sort::new(sort_by, sort_order, &core, &extensions)?;
    let mut users: Vec<Value> = values.iter().map(|value| json!({ name: value })).collect();
    sort.apply(&mut users, &core, &extensions, &UsernameCaseMapped);
    Ok(users
        .iter()
        .map(|user| user.get(name).cloned().unwrap_or(Value::Null))
        .collect())
}

#[test]
fn sorts_strings_in_ascending_order_without_case_by_default() -> Result<(), Error> {
    let order = sorted(
        "displayName",
        None,
        "displayName",
        &[json!("bob"), json!("Alice"), json!("carl")],
    )?;

    assert_eq!(order, [json!("Alice"), json!("bob"), json!("carl")]);
    Ok(())
}

#[test]
fn puts_a_missing_value_last_in_ascending_and_first_in_descending_order() -> Result<(), Error> {
    // RFC 7644 §3.4.2.3: with no data, resources "are ordered last if
    // ascending and first if descending".
    let values = [json!("bob"), Value::Null, json!("Alice")];

    let ascending = sorted("displayName", Some("ascending"), "displayName", &values)?;
    let descending = sorted("displayName", Some("DESCENDING"), "displayName", &values)?;

    assert_eq!(ascending, [json!("Alice"), json!("bob"), Value::Null]);
    assert_eq!(descending, [Value::Null, json!("bob"), json!("Alice")]);
    Ok(())
}

#[test]
fn refuses_a_sort_order_that_is_neither_ascending_nor_descending() {
    let sort = Sort::new("displayName", Some("up"), &Schema::user(), &[]);

    assert!(matches!(sort, Err(Error::InvalidValue(_))), "{sort:?}");
}

#[test]
fn refuses_a_sort_by_attribute_that_cannot_order_resources() {
    let cannot_order = [
        "unknownAttr",
        "name",
        "x509Certificates",
        "x509Certificates.value",
        "password",
        "name.",
    ];

    for sort_by in cannot_order {
        let sort = Sort::new(sort_by, None, &Schema::user(), &[Schema::enterprise_user()]);
        assert!(
            matches!(sort, Err(Error::InvalidValue(_))),
            "{sort_by}: {sort:?}"
        );
    }
}

// Sorts `users` and returns their "id" values in the sorted order.
fn sorted_ids(sort_by: &str, users: &[Value]) -> Result<Vec<Value>, Error> {
    let (core, extensions) = (Schema::user(), [Schema::enterprise_user()]);
    let sort = Sort::new(sort_by, None, &core, &extensions)?;
    let mut users = users.to_vec();
    sort.apply(&mut users, &core, &extensions, &UsernameCaseMapped);
    Ok(users
        .iter()
        .map(|user| user.get("id").cloned().unwrap_or(Value::Null))
        .collect())
}

#[test]
fn sorts_by_a_sub_attribute_and_by_the_primary_value_of_a_multi_valued_attribute()
-> Result<(), Error> {
    let users = [
        json!({
            "id": "a",
            "name": { "familyName": "Smith" },
            "emails": [{ "value": "z@example.com" }, { "value": "a@example.com", "primary": true }],
        }),
        json!({ "id": "b", "name": { "familyName": "Jensen" }, "emails": [{ "value": "m@example.com" }] }),
    ];

    assert_eq!(
        sorted_ids("name.familyName", &users)?,
        [json!("b"), json!("a")]
    );
    assert_eq!(sorted_ids("emails", &users)?, [json!("a"), json!("b")]);
    assert_eq!(
        sorted_ids("emails.value", &users)?,
        [json!("a"), json!("b")]
    );
    Ok(())
}

#[test]
fn sorts_date_times_by_instant_and_booleans_with_false_first() -> Result<(), Error> {
    // 05:42:34+02:00 is 03:42:34Z, before 04:56:22Z.
    let late = json!("2011-05-13T04:56:22Z");
    let early = json!("2011-05-13T05:42:34+02:00");

    let by_time = sorted(
        "meta.lastModified",
        None,
        "meta",
        &[
            json!({ "lastModified": late }),
            json!({ "lastModified": early }),
        ],
    )?;
    let by_boolean = sorted("active", None, "active", &[json!(true), json!(false)])?;

    assert_eq!(
        by_time,
        [
            json!({ "lastModified": early }),
            json!({ "lastModified": late })
        ]
    );
    assert_eq!(by_boolean, [json!(false), json!(true)]);
    Ok(())
}

#[test]
fn sorts_a_case_exact_string_with_its_case() -> Result<(), Error> {
    // "B" (U+0042) comes before "a" (U+0061) in a case-sensitive order.
    let order = sorted("externalId", None, "externalId", &[json!("a"), json!("B")])?;

    assert_eq!(order, [json!("B"), json!("a")]);
    Ok(())
}

#[test]
fn sorts_numbers_by_value() -> Result<(), Error> {
    let badge = "urn:example:params:scim:schemas:extension:badge:2.0:User";
    let extension = Schema::new(badge, vec![SchemaAttribute::integer("level", "The level.")]);
    let sort = Sort::new(
        &format!("{badge}:level"),
        None,
        &Schema::user(),
        std::slice::from_ref(&extension),
    )?;
    let mut users = vec![
        json!({ badge: { "level": 10 } }),
        json!({ badge: { "level": 9 } }),
    ];

    sort.apply(
        &mut users,
        &Schema::user(),
        &[extension],
        &UsernameCaseMapped,
    );

    assert_eq!(
        users,
        [
            json!({ badge: { "level": 9 } }),
            json!({ badge: { "level": 10 } })
        ]
    );
    Ok(())
}

#[test]
fn sorts_user_names_by_their_key_and_a_refused_one_as_missing() -> Result<(), Error> {
    let full_width = json!("\u{FF22}\u{FF2A}ensen");
    let values = [
        json!("carl"),
        json!("b jensen"),
        full_width.clone(),
        json!("Alice"),
    ];

    let order = sorted("userName", None, "userName", &values)?;

    assert_eq!(
        order,
        [json!("Alice"), full_width, json!("carl"), json!("b jensen")]
    );
    Ok(())
}

#[test]
fn sorts_by_a_multi_valued_attribute_or_a_path_with_the_core_schema() -> Result<(), Error> {
    let users = [
        json!({ "id": "b", "userName": "jsmith", "emails": [{ "value": "m@example.com" }] }),
        json!({ "id": "a", "userName": "bjensen", "emails": [{ "value": "a@example.com" }] }),
    ];

    assert_eq!(sorted_ids("emails", &users)?, [json!("a"), json!("b")]);
    assert_eq!(
        sorted_ids(
            "urn:ietf:params:scim:schemas:core:2.0:User:userName",
            &users
        )?,
        [json!("a"), json!("b")]
    );
    Ok(())
}

#[test]
fn refuses_to_sort_by_a_multi_valued_attribute_whose_value_is_write_only() {
    let vault = "urn:example:params:scim:schemas:extension:vault:2.0:User";
    let mut value = SchemaAttribute::string("value", "A secret.");
    value.mutability = crate::Mutability::WriteOnly;
    let mut secrets = SchemaAttribute::complex("secrets", "The secrets.", vec![value]);
    secrets.multi_valued = true;
    let extension = Schema::new(vault, vec![secrets]);

    let sort = Sort::new(
        &format!("{vault}:secrets"),
        None,
        &Schema::user(),
        &[extension],
    );

    assert!(matches!(sort, Err(Error::InvalidValue(_))), "{sort:?}");
}

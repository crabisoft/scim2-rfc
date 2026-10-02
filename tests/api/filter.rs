use scim2_rfc::{Error, Filter, Schema, SchemaAttribute, UsernameCaseMapped};
use serde_json::Value;

#[test]
fn parses_every_example_filter_of_rfc_7644() {
    // RFC 7644 §3.4.2.2, Figure 2. The examples on two lines are joined with
    // one space.
    let examples = [
        r#"userName eq "bjensen""#,
        r#"name.familyName co "O'Malley""#,
        r#"userName sw "J""#,
        r#"urn:ietf:params:scim:schemas:core:2.0:User:userName sw "J""#,
        "title pr",
        r#"meta.lastModified gt "2011-05-13T04:42:34Z""#,
        r#"meta.lastModified ge "2011-05-13T04:42:34Z""#,
        r#"meta.lastModified lt "2011-05-13T04:42:34Z""#,
        r#"meta.lastModified le "2011-05-13T04:42:34Z""#,
        r#"title pr and userType eq "Employee""#,
        r#"title pr or userType eq "Intern""#,
        r#"schemas eq "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User""#,
        r#"userType eq "Employee" and (emails co "example.com" or emails.value co "example.org")"#,
        r#"userType ne "Employee" and not (emails co "example.com" or emails.value co "example.org")"#,
        r#"userType eq "Employee" and (emails.type eq "work")"#,
        r#"userType eq "Employee" and emails[type eq "work" and value co "@example.com"]"#,
        r#"emails[type eq "work" and value co "@example.com"] or ims[type eq "xmpp" and value co "@foo.com"]"#,
    ];

    for example in examples {
        assert!(Filter::parse(example).is_ok(), "{example}");
    }
}

/// Returns the full user of RFC 7643 §8.2.
fn full_user() -> serde_json::Result<Value> {
    serde_json::from_str(include_str!("../fixtures/rfc7643_full_user.json"))
}

#[track_caller]
fn assert_matches(
    resource: &Value,
    extensions: &[Schema],
    cases: &[(&str, bool)],
) -> Result<(), Error> {
    for (filter, expected) in cases {
        let filter = Filter::parse(filter)?;
        assert_eq!(
            filter.matches(resource, &Schema::user(), extensions),
            *expected,
            "{filter:?}"
        );
    }
    Ok(())
}

#[test]
fn matches_a_user_by_an_attribute() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"userName eq "bjensen@example.com""#, true),
            (r#"userName eq "jsmith""#, false),
        ],
    )?;
    Ok(())
}

#[test]
fn matches_a_user_by_a_sub_attribute() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"name.givenName eq "Barbara""#, true),
            (r#"name.givenName eq "Babs""#, false),
        ],
    )?;
    Ok(())
}

#[test]
fn matches_a_user_when_one_value_of_a_multi_valued_attribute_matches()
-> Result<(), Box<dyn std::error::Error>> {
    // RFC 7644 §3.4.2.2: "only one has to match for the entire User to match".
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"emails.value eq "bjensen@example.com""#, true),
            (r#"emails.value eq "babs@jensen.org""#, true),
            (r#"emails.value eq "barbara@example.com""#, false),
            (
                r#"schemas eq "urn:ietf:params:scim:schemas:core:2.0:User""#,
                true,
            ),
        ],
    )?;
    Ok(())
}

#[test]
fn combines_the_conditions_on_a_user() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (
                r#"name.givenName eq "Barbara" and name.familyName eq "Jensen""#,
                true,
            ),
            (
                r#"name.givenName eq "Barbara" and name.familyName eq "Smith""#,
                false,
            ),
            (
                r#"name.givenName eq "Babs" or name.familyName eq "Jensen""#,
                true,
            ),
            (
                r#"name.givenName eq "Babs" or name.familyName eq "Smith""#,
                false,
            ),
            (r#"not (name.givenName eq "Babs")"#, true),
            (r#"not (name.givenName eq "Barbara")"#, false),
            // Each comparison can match a different value: brackets make
            // them match the same value.
            (
                r#"emails.type eq "work" and emails.value eq "babs@jensen.org""#,
                true,
            ),
        ],
    )?;
    Ok(())
}

#[test]
fn tests_the_presence_of_an_attribute_of_a_user() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            ("emails pr", true),
            ("roles pr", false),
            ("name.givenName pr", true),
            ("emails.type pr", true),
            ("emails.display pr", false),
        ],
    )?;
    Ok(())
}

#[test]
fn matches_a_user_when_one_value_matches_the_filter_in_brackets()
-> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (
                r#"emails[type eq "home" and value eq "babs@jensen.org"]"#,
                true,
            ),
            (
                r#"emails[type eq "work" and value eq "babs@jensen.org"]"#,
                false,
            ),
            (r#"emails[type eq "WORK" and primary eq true]"#, true),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_with_the_case_rules_of_the_schema() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"USERNAME eq "bjensen@example.com""#, true),
            (r#"userName eq "BJensen@Example.com""#, true),
            (r#"id eq "2819c223-7f76-453a-919d-413861904646""#, true),
            (r#"id eq "2819C223-7F76-453A-919D-413861904646""#, false),
        ],
    )?;
    Ok(())
}

#[test]
fn matches_a_user_by_an_attribute_named_with_its_schema() -> Result<(), Box<dyn std::error::Error>>
{
    // RFC 7643 §8.3.
    let user = serde_json::from_str(include_str!("../fixtures/rfc7643_enterprise_user.json"))?;
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let employee_number = format!(r#"{enterprise}:employeeNumber eq "701984""#);
    let manager =
        format!(r#"{enterprise}:manager.value eq "26118915-6090-4610-87e4-49d8ca9f808d""#);
    let other_number = format!(r#"{enterprise}:employeeNumber eq "1""#);

    assert_matches(
        &user,
        &[Schema::enterprise_user()],
        &[
            (&employee_number, true),
            (&manager, true),
            (&other_number, false),
            (r#"employeeNumber eq "701984""#, false),
            (
                r#"urn:ietf:params:scim:schemas:core:2.0:User:userName eq "bjensen@example.com""#,
                true,
            ),
            (
                r#"urn:example:User:userName eq "bjensen@example.com""#,
                false,
            ),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_a_user_without_a_value_or_with_ne() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            // RFC 7644 §3.4.2.2: one value that differs is enough.
            (r#"emails.value ne "bjensen@example.com""#, true),
            (r#"ims.value ne "someaimhandle""#, false),
            // An attribute without a value is not equal to any value.
            (r#"nickName ne "Babs""#, false),
            (r#"roles.value ne "admin""#, true),
            (r#"roles.value eq "admin""#, false),
            (r#"emails.primary eq null"#, true),
            // RFC 7644 §3.4.2.1: an attribute that the schemas do not define
            // has no value.
            (r#"nonexistent eq "1""#, false),
            (r#"nonexistent ne "1""#, true),
            ("nonexistent pr", false),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_a_complex_attribute_by_its_value_sub_attribute()
-> Result<(), Box<dyn std::error::Error>> {
    let user = serde_json::from_str(include_str!("../fixtures/rfc7643_enterprise_user.json"))?;
    let manager = r#"urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:manager eq "26118915-6090-4610-87e4-49d8ca9f808d""#;

    assert_matches(
        &user,
        &[Schema::enterprise_user()],
        &[
            // RFC 7644 §3.4.2.2, Figure 2.
            (r#"emails co "example.com""#, true),
            (r#"emails eq "babs@jensen.org""#, true),
            (r#"emails eq "nobody@example.com""#, false),
            (manager, true),
            // "name" has no "value" sub-attribute.
            (r#"name eq "Barbara""#, false),
        ],
    )?;
    Ok(())
}

#[test]
fn ignores_the_attributes_of_an_undeclared_extension() -> Result<(), Box<dyn std::error::Error>> {
    let user = serde_json::from_str(include_str!("../fixtures/rfc7643_enterprise_user.json"))?;
    let employee_number =
        r#"urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:employeeNumber eq "701984""#;

    assert_matches(&user, &[], &[(employee_number, false)])?;
    Ok(())
}

#[test]
fn orders_date_times_in_time() -> Result<(), Box<dyn std::error::Error>> {
    // RFC 7644 §3.4.2.2: "for DateTime types, it is a chronological
    // comparison". The user was last modified at 2011-05-13T04:42:34Z.
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"meta.lastModified gt "2011-05-13T05:00:00+02:00""#, true),
            (r#"meta.lastModified lt "2011-05-13T06:00:00+02:00""#, false),
            (r#"meta.lastModified ge "2011-05-13T06:42:34+02:00""#, true),
            (r#"meta.lastModified le "2011-05-13T06:42:33+02:00""#, false),
            (r#"meta.lastModified gt "2011-05-13T06:42:34+02:00""#, false),
            (r#"meta.lastModified lt "2011-05-13T06:42:34+02:00""#, false),
            (r#"meta.lastModified le "2011-05-13T06:42:34+02:00""#, true),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_date_times_by_instant_or_by_text() -> Result<(), Box<dyn std::error::Error>> {
    assert_matches(
        &full_user()?,
        &[],
        &[
            (r#"meta.lastModified eq "2011-05-13T04:42:34Z""#, true),
            (r#"meta.lastModified eq "2011-05-13T04:42:34.000Z""#, true),
            (r#"meta.lastModified eq "2011-05-13T06:42:34+02:00""#, true),
            (r#"meta.lastModified eq "2011-05-13T04:42:35Z""#, false),
            (r#"meta.lastModified ne "2011-05-13T06:42:34+02:00""#, false),
            // RFC 7643 §2.3.5: "A date time format has no case sensitivity".
            (r#"meta.lastModified sw "2011-05""#, true),
            (r#"meta.lastModified sw "2012""#, false),
            (r#"meta.lastModified co "t04""#, true),
            (r#"meta.lastModified ew "34z""#, true),
        ],
    )?;
    Ok(())
}

#[test]
fn reads_a_date_time_without_offset_in_utc() -> Result<(), Box<dyn std::error::Error>> {
    let mut user = full_user()?;
    assert_matches(
        &user,
        &[],
        &[
            (r#"meta.lastModified eq "2011-05-13T04:42:34""#, true),
            (r#"meta.lastModified gt "2011-05-13T04:42:33""#, true),
            (r#"meta.lastModified lt "2011-05-13T04:42:35""#, true),
        ],
    )?;

    if let Some(last_modified) = user.pointer_mut("/meta/lastModified") {
        *last_modified = "2011-05-13T04:42:34".into();
    }
    assert_matches(
        &user,
        &[],
        &[(r#"meta.lastModified eq "2011-05-13T06:42:34+02:00""#, true)],
    )?;
    Ok(())
}

#[test]
fn reads_a_date_time_in_lowercase() -> Result<(), Box<dyn std::error::Error>> {
    // RFC 7643 §2.3.5: "A date time format has no case sensitivity".
    assert_matches(
        &full_user()?,
        &[],
        &[(r#"meta.lastModified eq "2011-05-13t04:42:34z""#, true)],
    )?;
    Ok(())
}

#[test]
fn does_not_match_a_text_that_is_not_a_date_time() -> Result<(), Box<dyn std::error::Error>> {
    let mut user = full_user()?;
    assert_matches(
        &user,
        &[],
        &[
            (r#"meta.lastModified gt "not a date""#, false),
            (r#"meta.lastModified eq "2011-05-13""#, false),
            (r#"meta.lastModified ne "not a date""#, true),
        ],
    )?;

    if let Some(last_modified) = user.pointer_mut("/meta/lastModified") {
        *last_modified = "01-23-2017 00:00:00".into();
    }
    assert_matches(
        &user,
        &[],
        &[
            (r#"meta.lastModified lt "2030-01-01T00:00:00Z""#, false),
            (r#"meta.lastModified ge "2000-01-01T00:00:00Z""#, false),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_strings_in_the_same_unicode_form() -> Result<(), Box<dyn std::error::Error>> {
    // RFC 7644 §7.8: "strings MUST be appropriately prepared before
    // comparison". "é" is one code point, or "e" and a combining accent.
    let mut user = full_user()?;
    if let Some(display_name) = user.get_mut("displayName") {
        *display_name = "Caf\u{e9}".into();
    }

    assert_matches(
        &user,
        &[],
        &[
            ("displayName eq \"Cafe\u{301}\"", true),
            ("displayName eq \"CAFE\u{301}\"", true),
            ("displayName sw \"cafe\u{301}\"", true),
            ("displayName eq \"Cafe\"", false),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_case_exact_strings_in_the_same_unicode_form() -> Result<(), Box<dyn std::error::Error>>
{
    let mut user = full_user()?;
    if let Some(external_id) = user.get_mut("externalId") {
        *external_id = "Caf\u{e9}".into();
    }

    assert_matches(
        &user,
        &[],
        &[
            ("externalId eq \"Cafe\u{301}\"", true),
            ("externalId eq \"CAFE\u{301}\"", false),
        ],
    )?;
    Ok(())
}

#[test]
fn compares_the_user_name_through_the_key_of_the_application() -> Result<(), Error> {
    // RFC 7644 §5: the PRECIS rules apply "before comparing" a userName.
    let user = serde_json::json!({ "userName": "\u{FF22}\u{FF2A}ensen@example.com" });
    let core = Schema::user();
    let cases = [
        (r#"userName eq "bjensen@example.com""#, true),
        (r#"userName sw "bj""#, true),
        (r#"userName co "jen sen""#, false),
        (r#"userName gt "a""#, true),
    ];

    for (filter, expected) in cases {
        let filter = Filter::parse(filter)?;
        assert_eq!(
            filter.matches_with(&user, &core, &[], &UsernameCaseMapped),
            expected,
            "{filter:?}"
        );
    }
    // Filter::matches compares the user name in NFC and lower case only.
    let full_width = Filter::parse(r#"userName eq "bjensen@example.com""#)?;
    assert!(!full_width.matches(&user, &core, &[]));
    Ok(())
}

#[test]
fn compares_through_the_key_only_the_user_name_of_the_users() -> Result<(), Error> {
    let badge = "urn:example:params:scim:schemas:extension:badge:2.0:User";
    let extension = Schema::new(badge, vec![SchemaAttribute::string("userName", "A name.")]);
    let user = serde_json::json!({
        "userName": "\u{FF22}\u{FF2A}ensen",
        "displayName": "Babs Jensen",
        badge: { "userName": "B Jensen" },
    });
    let cases = [
        // The key refuses spaces: these values are compared without it.
        (r#"displayName eq "Babs Jensen""#, true),
        (&format!(r#"{badge}:userName eq "b jensen""#), true),
        (r#"userName ne "bjensen""#, false),
        (r#"userName ne "jsmith""#, true),
    ];

    for (filter, expected) in cases {
        let filter = Filter::parse(filter)?;
        assert_eq!(
            filter.matches_with(
                &user,
                &Schema::user(),
                std::slice::from_ref(&extension),
                &UsernameCaseMapped
            ),
            expected,
            "{filter:?}"
        );
    }
    let badges = Schema::new(
        "urn:example:params:scim:schemas:core:2.0:Badge",
        vec![SchemaAttribute::string("userName", "A name.")],
    );
    let record = serde_json::json!({ "userName": "B Jensen" });
    let filter = Filter::parse(r#"userName eq "b jensen""#)?;
    assert!(filter.matches_with(&record, &badges, &[], &UsernameCaseMapped));
    Ok(())
}

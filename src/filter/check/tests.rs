use super::*;
use crate::Schema;

fn check(text: &str) -> Result<Filter, Error> {
    let core = Schema::user();
    let extensions = [Schema::enterprise_user()];
    Filter::parse(text).unwrap().check(&core, &extensions)
}

#[test]
fn rejects_an_ordering_comparison_on_a_boolean_or_binary_attribute() {
    let invalid = [
        "active gt true",
        r#"x509Certificates.value lt "YWJj""#,
        r#"x509Certificates[value ge "YWJj"]"#,
        "emails[primary le false]",
    ];

    for text in invalid {
        assert!(
            matches!(check(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn keeps_an_ordering_comparison_on_an_attribute_that_has_an_order() {
    for text in [
        r#"userName gt "a""#,
        r#"emails[value lt "m"]"#,
        "unknownAttribute ge 3",
    ] {
        assert!(check(text).is_ok(), "{text}");
    }
}

#[test]
fn reads_the_text_true_or_false_as_a_boolean_for_a_boolean_attribute() {
    let cases = [
        (r#"active eq "True""#, r#"active eq true"#),
        (r#"active ne "FALSE""#, r#"active ne false"#),
        (r#"emails[primary eq "true"]"#, r#"emails[primary eq true]"#),
        (r#"title eq "true""#, r#"title eq "true""#),
    ];

    for (text, expected) in cases {
        assert_eq!(check(text).ok(), Filter::parse(expected).ok(), "{text}");
    }
}

#[test]
fn rejects_any_other_text_compared_with_a_boolean_attribute() {
    for text in [
        r#"active eq "yes""#,
        r#"active ne "0""#,
        r#"emails[primary eq "no"]"#,
    ] {
        assert!(
            matches!(check(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn names_the_sub_attribute_that_has_no_order() {
    let Err(Error::InvalidFilter(message)) = check(r#"x509Certificates.value lt "YWJj""#) else {
        panic!("the filter must be rejected");
    };

    assert_eq!(message, "x509Certificates.value has no order");
}

fn check_strict(text: &str) -> Result<Filter, Error> {
    let core = Schema::user();
    let extensions = [Schema::enterprise_user()];
    Filter::parse(text)
        .unwrap()
        .check_strict(&core, &extensions)
}

#[test]
fn rejects_an_unknown_attribute_when_strict() {
    let unknown = [
        r#"nickname2 eq "x""#,
        "nickname2 pr",
        r#"department eq "R&D""#,
        r#"urn:example:custom:2.0:User:foo eq "x""#,
        r#"emails[unknownSub eq "x"]"#,
        r#"unknown[type eq "x"]"#,
    ];

    for text in unknown {
        assert!(
            matches!(check_strict(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
        assert!(check(text).is_ok(), "{text}");
    }
}

#[test]
fn does_not_read_the_brackets_of_an_unknown_attribute_as_the_resource() {
    // userName is an attribute of the user, not of the unknown attribute.
    assert!(matches!(
        check_strict(r#"unknown[userName eq "x"]"#),
        Err(Error::InvalidFilter(_))
    ));
    assert!(check(r#"unknown[active gt true]"#).is_ok());
}

#[test]
fn keeps_every_known_attribute_when_strict() {
    let known = [
        r#"userName eq "bjensen""#,
        r#"id eq "2819c223""#,
        "emails.value pr",
        r#"emails[type eq "work" and primary eq true]"#,
        r#"urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:department eq "R&D""#,
    ];

    for text in known {
        assert!(check_strict(text).is_ok(), "{text}");
    }
}

#[test]
fn rejects_a_text_that_is_not_a_date_time_for_a_date_time_attribute() {
    // RFC 7643 §2.3.5: a dateTime "MUST include both a date and a time".
    let invalid = [
        r#"meta.lastModified gt "not a date""#,
        r#"meta.lastModified eq "2011-05-13""#,
        r#"meta.created ne "2011-05-13T04:42""#,
    ];

    for text in invalid {
        assert!(
            matches!(check(text), Err(Error::InvalidFilter(_))),
            "{text}"
        );
    }
}

#[test]
fn keeps_a_date_time_or_a_part_of_its_text() {
    for text in [
        r#"meta.lastModified gt "2011-05-13T04:42:34Z""#,
        r#"meta.lastModified sw "2011""#,
        r#"meta.lastModified co "05-13""#,
        r#"meta.lastModified ew "Z""#,
        "meta.lastModified eq null",
    ] {
        assert!(check(text).is_ok(), "{text}");
    }
}

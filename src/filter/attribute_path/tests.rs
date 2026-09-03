use super::*;
use crate::{AttributeType, Mutability, Returned, Schema, SchemaAttribute};

#[test]
fn parses_a_simple_attribute_name() {
    let path = AttributePath::parse("userName").unwrap();

    assert_eq!(path.uri(), None);
    assert_eq!(path.name(), "userName");
    assert_eq!(path.sub_attribute(), None);
}

#[test]
fn rejects_an_empty_attribute_path() {
    assert!(matches!(
        AttributePath::parse(""),
        Err(Error::InvalidPath(_))
    ));
}

#[test]
fn parses_a_sub_attribute_after_a_dot() {
    let path = AttributePath::parse("name.familyName").unwrap();

    assert_eq!(path.uri(), None);
    assert_eq!(path.name(), "name");
    assert_eq!(path.sub_attribute(), Some("familyName"));
}

#[test]
fn parses_the_schema_uri_before_the_last_colon() {
    let path = AttributePath::parse(
        "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:manager.value",
    )
    .unwrap();

    assert_eq!(
        path.uri(),
        Some("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User")
    );
    assert_eq!(path.name(), "manager");
    assert_eq!(path.sub_attribute(), Some("value"));
}

#[test]
fn rejects_an_attribute_path_that_breaks_the_grammar() {
    let invalid = [
        "name.familyName.first",
        "user name",
        "userName.",
        ".familyName",
        "urn:ietf:params:scim:schemas:core:2.0:User:",
        ":userName",
        "user@name",
        "emails[type eq \"work\"]",
    ];

    for text in invalid {
        assert!(
            matches!(AttributePath::parse(text), Err(Error::InvalidPath(_))),
            "{text}"
        );
    }
}

#[test]
fn accepts_dollar_signs_digits_and_hyphens_anywhere_in_a_name() {
    for (text, name, sub_attribute) in [
        ("members.$ref", "members", Some("$ref")),
        ("2fa-enabled", "2fa-enabled", None),
        ("-x_1", "-x_1", None),
    ] {
        let path = AttributePath::parse(text).unwrap();

        assert_eq!(path.name(), name, "{text}");
        assert_eq!(path.sub_attribute(), sub_attribute, "{text}");
    }
}

/// Returns the definition of the attribute at `text`, for a user with the
/// enterprise extension.
fn user_attribute(text: &str) -> Option<SchemaAttribute> {
    let core = Schema::user();
    let extensions = [Schema::enterprise_user()];
    AttributePath::parse(text)
        .unwrap()
        .resolve(&core, &extensions)
        .cloned()
}

#[test]
fn resolves_an_attribute_of_the_core_schema() {
    let attribute = user_attribute("userName");

    assert_eq!(
        attribute.as_ref().map(|a| a.name.as_str()),
        Some("userName")
    );
    assert_eq!(attribute.and_then(|a| a.case_exact), Some(false));
}

#[test]
fn resolves_a_sub_attribute() {
    let attribute = user_attribute("emails.value");

    assert_eq!(attribute.as_ref().map(|a| a.name.as_str()), Some("value"));
    assert_eq!(attribute.and_then(|a| a.case_exact), Some(false));
}

#[test]
fn resolves_attribute_names_whatever_their_case() {
    for (text, name) in [("USERNAME", "userName"), ("Name.FamilyName", "familyName")] {
        let attribute = user_attribute(text);

        assert_eq!(attribute.map(|a| a.name), Some(name.to_owned()), "{text}");
    }
}

#[test]
fn resolves_an_attribute_in_the_schema_that_its_uri_names() {
    let cases = [
        (
            "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:manager.value",
            Some(true),
        ),
        (
            "urn:ietf:params:scim:schemas:core:2.0:User:userName",
            Some(false),
        ),
        (
            "URN:IETF:PARAMS:SCIM:SCHEMAS:CORE:2.0:USER:userName",
            Some(false),
        ),
    ];

    for (text, case_exact) in cases {
        let attribute = user_attribute(text);

        assert_eq!(attribute.and_then(|a| a.case_exact), case_exact, "{text}");
    }
}

#[test]
fn resolves_nothing_for_an_unknown_attribute() {
    let unknown = [
        "nickName2",
        "urn:example:schemas:2.0:Custom:userName",
        "userName.first",
        "name.middleInitial",
    ];

    for text in unknown {
        assert_eq!(user_attribute(text), None, "{text}");
    }
}

#[test]
fn resolves_the_common_attributes_of_every_resource() {
    for (text, name) in [
        ("id", "id"),
        ("externalId", "externalId"),
        ("EXTERNALID", "externalId"),
    ] {
        let attribute = user_attribute(text);

        assert_eq!(
            attribute.as_ref().map(|a| a.name.as_str()),
            Some(name),
            "{text}"
        );
        assert_eq!(attribute.and_then(|a| a.case_exact), Some(true), "{text}");
    }
}

#[test]
fn resolves_the_meta_and_schemas_attributes_of_every_resource() {
    let created = user_attribute("meta.created");
    assert_eq!(
        created.as_ref().map(|a| a.r#type),
        Some(AttributeType::DateTime)
    );
    assert_eq!(created.map(|a| a.mutability), Some(Mutability::ReadOnly));
    assert_eq!(
        user_attribute("meta.version").and_then(|a| a.case_exact),
        Some(true)
    );
    assert_eq!(
        user_attribute("schemas").map(|a| a.returned),
        Some(Returned::Always)
    );
}

#[test]
fn finds_the_extension_that_a_path_names_as_a_whole() {
    let extensions = [Schema::enterprise_user()];
    let extension = |text: &str| {
        AttributePath::parse(text)
            .unwrap()
            .extension(&extensions)
            .map(|schema| schema.id.clone())
    };

    assert_eq!(
        extension("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User").as_deref(),
        Some("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User")
    );
    assert_eq!(
        extension("URN:IETF:PARAMS:SCIM:SCHEMAS:EXTENSION:ENTERPRISE:2.0:USER").as_deref(),
        Some("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User")
    );
    assert_eq!(
        extension("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User:department"),
        None
    );
    assert_eq!(
        extension("urn:ietf:params:scim:schemas:extension:enterprise:2.0:User.manager"),
        None
    );
    assert_eq!(extension("userName"), None);
}

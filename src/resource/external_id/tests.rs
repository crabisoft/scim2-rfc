use super::*;

#[test]
fn parses_a_non_empty_external_id() {
    let id = ExternalId::parse("2819c223").unwrap();

    assert_eq!(id.as_str(), "2819c223");
}

#[test]
fn rejects_an_empty_external_id() {
    assert!(matches!(ExternalId::parse(""), Err(Error::InvalidValue(_))));
}

#[test]
fn compares_external_ids_with_exact_case() {
    let lower = ExternalId::parse("2819c223").unwrap();
    let upper = ExternalId::parse("2819C223").unwrap();

    assert_eq!(lower, ExternalId::parse("2819c223").unwrap());
    assert_ne!(lower, upper);
    assert_eq!(std::collections::HashSet::from([lower, upper]).len(), 2);
}

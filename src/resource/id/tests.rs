use super::*;

#[test]
fn parses_a_non_empty_resource_id() {
    let id = ResourceId::parse("2819c223").unwrap();

    assert_eq!(id.as_str(), "2819c223");
}

#[test]
fn rejects_an_empty_resource_id() {
    assert!(matches!(ResourceId::parse(""), Err(Error::InvalidValue(_))));
}

#[test]
fn compares_resource_ids_with_exact_case() {
    let lower = ResourceId::parse("2819c223").unwrap();
    let upper = ResourceId::parse("2819C223").unwrap();

    assert_eq!(lower, ResourceId::parse("2819c223").unwrap());
    assert_ne!(lower, upper);
    assert_eq!(std::collections::HashSet::from([lower, upper]).len(), 2);
}

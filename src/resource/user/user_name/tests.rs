use super::*;

#[test]
fn parses_a_non_empty_user_name() {
    let user_name = UserName::parse("bjensen@example.com").unwrap();

    assert_eq!(user_name.as_str(), "bjensen@example.com");
}

#[test]
fn rejects_an_empty_user_name() {
    assert!(matches!(UserName::parse(""), Err(Error::InvalidValue(_))));
}

#[test]
fn redacts_a_user_name_in_its_own_debug_output() {
    let user_name = UserName::parse("bjensen@example.com").unwrap();

    let debug = format!("{user_name:?}");

    assert!(!debug.contains("bjensen@example.com"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

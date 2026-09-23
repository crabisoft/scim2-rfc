use super::*;

fn key(comparison: &impl UserNameComparison, text: &str) -> Result<UserNameKey, Error> {
    comparison.key(&UserName::parse(text)?)
}

#[test]
fn gives_one_key_to_user_names_that_differ_by_case() {
    assert_eq!(
        key(&UsernameCaseMapped, "BJensen").unwrap(),
        key(&UsernameCaseMapped, "bjensen").unwrap()
    );
}

#[test]
fn redacts_a_key_in_its_debug_output() {
    let key = key(&UsernameCaseMapped, "bjensen").unwrap();

    let debug = format!("{key:?}");

    assert!(!debug.contains("bjensen"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn refuses_a_user_name_that_the_profile_disallows() {
    let disallowed = [
        "b jensen",
        "b\tjensen",
        "bjensen\u{200B}",
        "bjensen\u{1F600}",
        "\u{2163}",
        "b\u{0378}",
    ];

    for text in disallowed {
        assert!(
            matches!(key(&UsernameCaseMapped, text), Err(Error::InvalidValue(_))),
            "{text:?}"
        );
    }
}

#[test]
fn gives_one_key_to_a_full_width_user_name_and_its_ascii_form() {
    assert_eq!(
        key(
            &UsernameCaseMapped,
            "\u{FF22}\u{FF2A}\u{FF45}\u{FF4E}\u{FF53}\u{FF45}\u{FF4E}"
        )
        .unwrap(),
        key(&UsernameCaseMapped, "bjensen").unwrap()
    );
}

#[test]
fn compares_user_names_in_nfc_and_lower_case_without_refusing_any() {
    assert_eq!(
        key(&NfcLowercase, "B Jensen").unwrap(),
        key(&NfcLowercase, "b jensen").unwrap()
    );
    assert_eq!(
        key(&NfcLowercase, "Jose\u{301}").unwrap(),
        key(&NfcLowercase, "jos\u{E9}").unwrap()
    );
}

// Returns the boolean that a text stands for: "true" or "false", whatever
// its case. Some clients send a boolean as such a text; RFC 7643 §2.3.2
// writes a boolean as the JSON literal "true" or "false".
pub(crate) fn boolean_from_text(text: &str) -> Option<bool> {
    if text.eq_ignore_ascii_case("true") {
        Some(true)
    } else if text.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::boolean_from_text;

    #[test]
    fn reads_true_or_false_whatever_its_case_and_nothing_else() {
        for (text, boolean) in [
            ("true", Some(true)),
            ("True", Some(true)),
            ("FALSE", Some(false)),
            ("yes", None),
            ("", None),
            (" true", None),
        ] {
            assert_eq!(boolean_from_text(text), boolean, "{text:?}");
        }
    }
}

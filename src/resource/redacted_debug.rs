/// The text that replaces personal data in a debug output.
pub(crate) struct Redacted;

impl std::fmt::Debug for Redacted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Implements `Debug` for a struct and replaces each `redacted` field with
/// `[REDACTED]`. The struct is destructured: a new field that is missing
/// from the list does not compile.
macro_rules! redacted_debug {
    ($name:ident { $( $field:ident : $mode:ident ),+ $(,)? }) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let Self { $( $field ),+ } = self;
                f.debug_struct(stringify!($name))
                    $( .field(
                        stringify!($field).trim_start_matches("r#"),
                        redacted_debug!(@value $mode, $field),
                    ) )+
                    .finish()
            }
        }
    };
    (@value redacted, $field:ident) => {{
        let _ = $field;
        &$crate::resource::redacted_debug::Redacted
    }};
    (@value shown, $field:ident) => {
        $field
    };
}

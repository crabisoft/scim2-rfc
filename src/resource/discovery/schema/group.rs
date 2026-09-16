use super::{Mutability, Schema, SchemaAttribute};
use crate::resource::schemas::GROUP_SCHEMA;

impl Schema {
    /// Returns the schema of a group ([RFC 7643 §4.2]), as RFC 7643 §8.7.1 shows it.
    ///
    /// [RFC 7643 §4.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.2
    pub fn group() -> Self {
        Self::described(
            GROUP_SCHEMA,
            "Group",
            "Group",
            vec![
                SchemaAttribute {
                    required: true,
                    ..SchemaAttribute::string(
                        "displayName",
                        "A human-readable name for the Group. REQUIRED.",
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "members",
                        "A list of members of the Group.",
                        vec![
                            SchemaAttribute {
                                mutability: Mutability::Immutable,
                                ..SchemaAttribute::string(
                                    "value",
                                    "Identifier of the member of this Group.",
                                )
                            },
                            SchemaAttribute {
                                mutability: Mutability::Immutable,
                                ..SchemaAttribute::reference(
                                    "$ref",
                                    "The URI corresponding to a SCIM resource that is a member of \
                                    this Group.",
                                    &["User", "Group"],
                                )
                            },
                            SchemaAttribute {
                                canonical_values: Some(vec!["User".into(), "Group".into()]),
                                mutability: Mutability::Immutable,
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the type of resource, e.g., 'User' or 'Group'.",
                                )
                            },
                        ],
                    )
                },
            ],
        )
    }
}

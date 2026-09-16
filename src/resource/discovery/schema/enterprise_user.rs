use super::{Mutability, Schema, SchemaAttribute};
use crate::resource::schemas::ENTERPRISE_USER_SCHEMA;

impl Schema {
    /// Returns the schema of the enterprise user extension ([RFC 7643 §4.3]), as RFC 7643 §8.7.1 shows it.
    ///
    /// [RFC 7643 §4.3]: https://www.rfc-editor.org/rfc/rfc7643#section-4.3
    pub fn enterprise_user() -> Self {
        Self::described(
            ENTERPRISE_USER_SCHEMA,
            "EnterpriseUser",
            "Enterprise User",
            vec![
                SchemaAttribute::string(
                    "employeeNumber",
                    "Numeric or alphanumeric identifier assigned to a person, typically based \
                    on order of hire or association with an organization.",
                ),
                SchemaAttribute::string("costCenter", "Identifies the name of a cost center."),
                SchemaAttribute::string("organization", "Identifies the name of an organization."),
                SchemaAttribute::string("division", "Identifies the name of a division."),
                SchemaAttribute::string("department", "Identifies the name of a department."),
                SchemaAttribute::complex(
                    "manager",
                    "The User's manager.  A complex type that optionally allows service providers \
                    to represent organizational hierarchy by referencing the 'id' attribute \
                    of another User.",
                    vec![
                        SchemaAttribute {
                            case_exact: Some(true),
                            ..SchemaAttribute::string(
                                "value",
                                "The id of the SCIM resource representing the User's manager.  \
                                REQUIRED.",
                            )
                        },
                        SchemaAttribute::reference(
                            "$ref",
                            "The URI of the SCIM resource representing the User's manager.  \
                            REQUIRED.",
                            &["User"],
                        ),
                        SchemaAttribute {
                            mutability: Mutability::ReadOnly,
                            ..SchemaAttribute::string(
                                "displayName",
                                "The displayName of the User's manager. OPTIONAL and READ-ONLY.",
                            )
                        },
                    ],
                ),
            ],
        )
    }
}

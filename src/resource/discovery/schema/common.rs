use std::sync::LazyLock;

use super::{AttributeType, Mutability, Returned, SchemaAttribute, Uniqueness};

static COMMON_ATTRIBUTES: LazyLock<Vec<SchemaAttribute>> = LazyLock::new(|| {
    // RFC 7643 §3 gives no "returned" for "schemas", but each representation
    // "MUST include" it, and RFC 7644 §3.9 returns it with attributes=userName.
    let read_only = |attribute: SchemaAttribute| SchemaAttribute {
        mutability: Mutability::ReadOnly,
        ..attribute
    };
    // RFC 7643 §2.3.5: "A date time format has no case sensitivity or
    // uniqueness."
    let date_time = |name: &str, description: &str| SchemaAttribute {
        r#type: AttributeType::DateTime,
        case_exact: None,
        uniqueness: None,
        ..read_only(SchemaAttribute::string(name, description))
    };
    vec![
        SchemaAttribute {
            multi_valued: true,
            required: true,
            returned: Returned::Always,
            ..SchemaAttribute::string(
                "schemas",
                "An array of Strings containing URIs that are used to indicate the \
                namespaces of the SCIM schemas that define the attributes present in the \
                current JSON structure.",
            )
        },
        // RFC 7643 §3.1 gives no uniqueness keyword for "id", only "MUST be
        // unique across the SCIM service provider's entire set of resources".
        SchemaAttribute {
            case_exact: Some(true),
            mutability: Mutability::ReadOnly,
            returned: Returned::Always,
            uniqueness: Some(Uniqueness::Global),
            ..SchemaAttribute::string(
                "id",
                "A unique identifier for a SCIM resource as defined by the service provider.",
            )
        },
        SchemaAttribute {
            case_exact: Some(true),
            ..SchemaAttribute::string(
                "externalId",
                "A String that is an identifier for the resource as defined by the \
                provisioning client.",
            )
        },
        // RFC 7643 §3.1: all "meta" sub-attributes are "readOnly", with a
        // "returned" of "default".
        read_only(SchemaAttribute::complex(
            "meta",
            "A complex attribute containing resource metadata.",
            vec![
                SchemaAttribute {
                    case_exact: Some(true),
                    ..read_only(SchemaAttribute::string(
                        "resourceType",
                        "The name of the resource type of the resource.",
                    ))
                },
                date_time(
                    "created",
                    "The \"DateTime\" that the resource was added to the service provider.",
                ),
                date_time(
                    "lastModified",
                    "The most recent DateTime that the details of this resource were \
                    updated at the service provider.",
                ),
                read_only(SchemaAttribute::string(
                    "location",
                    "The URI of the resource being returned.",
                )),
                SchemaAttribute {
                    case_exact: Some(true),
                    ..read_only(SchemaAttribute::string(
                        "version",
                        "The version of the resource being returned.",
                    ))
                },
            ],
        )),
    ]
});

/// Returns the attributes that each resource has ([RFC 7643 §3] and
/// [§3.1]). No schema of `/Schemas` lists them.
///
/// [RFC 7643 §3]: https://www.rfc-editor.org/rfc/rfc7643#section-3
/// [§3.1]: https://www.rfc-editor.org/rfc/rfc7643#section-3.1
pub(crate) fn common_attributes() -> &'static [SchemaAttribute] {
    &COMMON_ATTRIBUTES
}

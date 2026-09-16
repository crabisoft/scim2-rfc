use super::{Mutability, Returned, Schema, SchemaAttribute, Uniqueness};
use crate::resource::schemas::USER_SCHEMA;

impl Schema {
    /// Returns the schema of a user ([RFC 7643 §4.1]), as RFC 7643 §8.7.1 shows it.
    ///
    /// [RFC 7643 §4.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1
    pub fn user() -> Self {
        Self::described(
            USER_SCHEMA,
            "User",
            "User Account",
            vec![
                SchemaAttribute {
                    required: true,
                    uniqueness: Some(Uniqueness::Server),
                    ..SchemaAttribute::string(
                        "userName",
                        "Unique identifier for the User, typically used by the user to directly authenticate \
                        to the service provider. Each User MUST include a non-empty userName value.  \
                        This identifier MUST be unique across the service provider's entire set \
                        of Users. REQUIRED.",
                    )
                },
                SchemaAttribute::complex(
                    "name",
                    "The components of the user's real name. Providers MAY return just the full \
                    name as a single string in the formatted sub-attribute, or they MAY return \
                    just the individual component attributes using the other sub-attributes, \
                    or they MAY return both.  If both variants are returned, they SHOULD be \
                    describing the same name, with the formatted name indicating how the component \
                    attributes should be combined.",
                    vec![
                        SchemaAttribute::string(
                            "formatted",
                            "The full name, including all middle names, titles, and suffixes \
                            as appropriate, formatted for display (e.g., 'Ms. Barbara J \
                            Jensen, III').",
                        ),
                        SchemaAttribute::string(
                            "familyName",
                            "The family name of the User, or last name in most Western languages \
                            (e.g., 'Jensen' given the full name 'Ms. Barbara J Jensen, III').",
                        ),
                        SchemaAttribute::string(
                            "givenName",
                            "The given name of the User, or first name in most Western languages \
                            (e.g., 'Barbara' given the full name 'Ms. Barbara J Jensen, \
                            III').",
                        ),
                        SchemaAttribute::string(
                            "middleName",
                            "The middle name(s) of the User (e.g., 'Jane' given the full \
                            name 'Ms. Barbara J Jensen, III').",
                        ),
                        SchemaAttribute::string(
                            "honorificPrefix",
                            "The honorific prefix(es) of the User, or title in most Western \
                            languages (e.g., 'Ms.' given the full name 'Ms. Barbara J Jensen, \
                            III').",
                        ),
                        SchemaAttribute::string(
                            "honorificSuffix",
                            "The honorific suffix(es) of the User, or suffix in most Western \
                            languages (e.g., 'III' given the full name 'Ms. Barbara J Jensen, \
                            III').",
                        ),
                    ],
                ),
                SchemaAttribute::string(
                    "displayName",
                    "The name of the User, suitable for display to end-users.  The name SHOULD \
                    be the full name of the User being described, if known.",
                ),
                SchemaAttribute::string(
                    "nickName",
                    "The casual way to address the user in real life, e.g., 'Bob' or 'Bobby' \
                    instead of 'Robert'.  This attribute SHOULD NOT be used to represent a User's \
                    username (e.g., 'bjensen' or 'mpepperidge').",
                ),
                SchemaAttribute::reference(
                    "profileUrl",
                    "A fully qualified URL pointing to a page representing the User's online \
                    profile.",
                    &["external"],
                ),
                SchemaAttribute::string("title", "The user's title, such as \"Vice President.\""),
                SchemaAttribute::string(
                    "userType",
                    "Used to identify the relationship between the organization and the user.  \
                    Typical values used might be 'Contractor', 'Employee', 'Intern', 'Temp', \
                    'External', and 'Unknown', but any value may be used.",
                ),
                SchemaAttribute::string(
                    "preferredLanguage",
                    "Indicates the User's preferred written or spoken language.  Generally used \
                    for selecting a localized user interface; e.g., 'en_US' specifies the language \
                    English and country US.",
                ),
                SchemaAttribute::string(
                    "locale",
                    "Used to indicate the User's default location for purposes of localizing \
                    items such as currency, date time format, or numerical representations.",
                ),
                SchemaAttribute::string(
                    "timezone",
                    "The User's time zone in the 'Olson' time zone database format, e.g., 'America/Los_Angeles'.",
                ),
                SchemaAttribute::boolean(
                    "active",
                    "A Boolean value indicating the User's administrative status.",
                ),
                SchemaAttribute {
                    mutability: Mutability::WriteOnly,
                    returned: Returned::Never,
                    ..SchemaAttribute::string(
                        "password",
                        "The User's cleartext password.  This attribute is intended to be used as \
                        a means to specify an initial password when creating a new User or to reset \
                        an existing User's password.",
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "emails",
                        "Email addresses for the user.  The value SHOULD be canonicalized by the \
                        service provider, e.g., 'bjensen@example.com' instead of 'bjensen@EXAMPLE.COM'. \
                        Canonical type values of 'work', 'home', and 'other'.",
                        vec![
                            SchemaAttribute::string(
                                "value",
                                "Email addresses for the user.  The value SHOULD be canonicalized \
                                by the service provider, e.g., 'bjensen@example.com' instead \
                                of 'bjensen@EXAMPLE.COM'. Canonical type values of 'work', 'home', \
                                and 'other'.",
                            ),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(vec![
                                    "work".into(),
                                    "home".into(),
                                    "other".into(),
                                ]),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, e.g., 'work' or \
                                    'home'.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute, e.g., the preferred mailing address \
                                or primary email address.  The primary attribute value 'true' \
                                MUST appear no more than once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "phoneNumbers",
                        "Phone numbers for the User.  The value SHOULD be canonicalized by the service \
                        provider according to the format specified in RFC 3966, e.g., 'tel:+1-201-555-0123'. \
                        Canonical type values of 'work', 'home', 'mobile', 'fax', 'pager', and 'other'.",
                        vec![
                            SchemaAttribute::string("value", "Phone number of the User."),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(vec![
                                    "work".into(),
                                    "home".into(),
                                    "mobile".into(),
                                    "fax".into(),
                                    "pager".into(),
                                    "other".into(),
                                ]),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, e.g., 'work', 'home', \
                                    'mobile'.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute, e.g., the preferred phone number or \
                                primary phone number.  The primary attribute value 'true' MUST \
                                appear no more than once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "ims",
                        "Instant messaging addresses for the User.",
                        vec![
                            SchemaAttribute::string(
                                "value",
                                "Instant messaging address for the User.",
                            ),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(vec![
                                    "aim".into(),
                                    "gtalk".into(),
                                    "icq".into(),
                                    "xmpp".into(),
                                    "msn".into(),
                                    "skype".into(),
                                    "qq".into(),
                                    "yahoo".into(),
                                ]),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, e.g., 'aim', 'gtalk', \
                                    'xmpp'.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute, e.g., the preferred messenger or primary \
                                messenger.  The primary attribute value 'true' MUST appear no \
                                more than once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "photos",
                        "URLs of photos of the User.",
                        vec![
                            SchemaAttribute::reference(
                                "value",
                                "URL of a photo of the User.",
                                &["external"],
                            ),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(vec!["photo".into(), "thumbnail".into()]),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, i.e., 'photo' or \
                                    'thumbnail'.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute, e.g., the preferred photo or thumbnail.  \
                                The primary attribute value 'true' MUST appear no more than \
                                once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "addresses",
                        "A physical mailing address for this User. Canonical type values of 'work', \
                        'home', and 'other'.  This attribute is a complex type with the following \
                        sub-attributes.",
                        vec![
                            SchemaAttribute::string(
                                "formatted",
                                "The full mailing address, formatted for display or use with \
                                a mailing label.  This attribute MAY contain newlines.",
                            ),
                            SchemaAttribute::string(
                                "streetAddress",
                                "The full street address component, which may include house number, \
                                street name, P.O. box, and multi-line extended street address \
                                information.  This attribute MAY contain newlines.",
                            ),
                            SchemaAttribute::string("locality", "The city or locality component."),
                            SchemaAttribute::string("region", "The state or region component."),
                            SchemaAttribute::string(
                                "postalCode",
                                "The zip code or postal code component.",
                            ),
                            SchemaAttribute::string("country", "The country name component."),
                            SchemaAttribute {
                                canonical_values: Some(vec![
                                    "work".into(),
                                    "home".into(),
                                    "other".into(),
                                ]),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, e.g., 'work' or \
                                    'home'.",
                                )
                            },
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    mutability: Mutability::ReadOnly,
                    ..SchemaAttribute::complex(
                        "groups",
                        "A list of groups to which the user belongs, either through direct membership, \
                        through nested groups, or dynamically calculated.",
                        vec![
                            SchemaAttribute {
                                mutability: Mutability::ReadOnly,
                                ..SchemaAttribute::string(
                                    "value",
                                    "The identifier of the User's group.",
                                )
                            },
                            SchemaAttribute {
                                mutability: Mutability::ReadOnly,
                                ..SchemaAttribute::reference(
                                    "$ref",
                                    "The URI of the corresponding 'Group' resource to which the user \
                                    belongs.",
                                    &["Group"],
                                )
                            },
                            SchemaAttribute {
                                mutability: Mutability::ReadOnly,
                                ..SchemaAttribute::string(
                                    "display",
                                    "A human-readable name, primarily used for display purposes.  \
                                    READ-ONLY.",
                                )
                            },
                            SchemaAttribute {
                                canonical_values: Some(vec!["direct".into(), "indirect".into()]),
                                mutability: Mutability::ReadOnly,
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function, e.g., 'direct' \
                                    or 'indirect'.",
                                )
                            },
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "entitlements",
                        "A list of entitlements for the User that represent a thing the User has.",
                        vec![
                            SchemaAttribute::string("value", "The value of an entitlement."),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute::string(
                                "type",
                                "A label indicating the attribute's function.",
                            ),
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute.  The primary attribute value 'true' \
                                MUST appear no more than once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    ..SchemaAttribute::complex(
                        "roles",
                        "A list of roles for the User that collectively represent who the User is, \
                        e.g., 'Student', 'Faculty'.",
                        vec![
                            SchemaAttribute::string("value", "The value of a role."),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(Vec::new()),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute.  The primary attribute value 'true' \
                                MUST appear no more than once.",
                            ),
                        ],
                    )
                },
                SchemaAttribute {
                    multi_valued: true,
                    case_exact: Some(false),
                    ..SchemaAttribute::complex(
                        "x509Certificates",
                        "A list of certificates issued to the User.",
                        vec![
                            SchemaAttribute::binary("value", "The value of an X.509 certificate."),
                            SchemaAttribute::string(
                                "display",
                                "A human-readable name, primarily used for display purposes.  \
                                READ-ONLY.",
                            ),
                            SchemaAttribute {
                                canonical_values: Some(Vec::new()),
                                ..SchemaAttribute::string(
                                    "type",
                                    "A label indicating the attribute's function.",
                                )
                            },
                            SchemaAttribute::boolean(
                                "primary",
                                "A Boolean value indicating the 'primary' or preferred attribute \
                                value for this attribute.  The primary attribute value 'true' \
                                MUST appear no more than once.",
                            ),
                        ],
                    )
                },
            ],
        )
    }
}

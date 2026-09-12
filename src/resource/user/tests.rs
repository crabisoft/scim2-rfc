use secrecy::ExposeSecret;

use super::*;

#[test]
fn reads_user_name_from_scim_json() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "alice@acme.com",
    }))
    .unwrap();

    assert_eq!(
        user.user_name.as_ref().map(UserName::as_str),
        Some("alice@acme.com")
    );
}

#[test]
fn reads_a_user_without_user_name() {
    // RFC 7644 §3.9: a response to attributes=displayName has no userName.
    let user: Result<ScimUser, _> = serde_json::from_value(serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "id": "2819c223",
        "displayName": "Babs Jensen",
    }));

    assert_eq!(user.ok().map(|user| user.user_name.is_none()), Some(true));
}

#[test]
fn rejects_an_empty_user_name() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "userName": "",
    })) else {
        panic!("an empty userName must be rejected");
    };

    assert!(error.to_string().contains("userName must not be empty"));
}

#[test]
fn leaves_active_unset_when_omitted() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "alice@acme.com",
    }))
    .unwrap();

    assert_eq!(user.active, None);
}

#[test]
fn preserves_unknown_extension_attributes_on_roundtrip() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User", enterprise],
        "userName": "alice@acme.com",
        "active": true,
        enterprise: { "department": "Engineering" },
        "customAttr": 42,
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let department = user
        .enterprise
        .as_ref()
        .and_then(|e| e.department.as_deref());
    assert_eq!(department, Some("Engineering"));
    assert_eq!(
        user.extensions.get("customAttr"),
        Some(&serde_json::json!(42))
    );
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn redacts_pii_in_user_debug_output() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "alice@acme.com",
        "name": { "familyName": "Jensen" },
        "displayName": "Babs",
        "password": "t1meMa$heen",
        "emails": [{ "value": "babs@jensen.org" }],
        "phoneNumbers": [{ "value": "555-555-4444" }],
        "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User": {
            "department": "Engineering"
        },
    }))
    .unwrap();

    let debug = format!("{user:?}");

    assert!(!debug.contains("alice@acme.com"), "{debug}");
    assert!(!debug.contains("Engineering"), "{debug}");
    assert!(!debug.contains("Jensen"), "{debug}");
    assert!(!debug.contains("Babs"), "{debug}");
    assert!(!debug.contains("t1meMa$heen"), "{debug}");
    assert!(!debug.contains("babs@jensen.org"), "{debug}");
    assert!(!debug.contains("555-555-4444"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn keeps_active_absent_on_roundtrip() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "alice@acme.com",
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_id_and_external_id_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "id": "2819c223-7f76-453a-919d-413861904646",
        "externalId": "701984",
        "userName": "bjensen@example.com",
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(
        user.id.as_ref().map(ResourceId::as_str),
        Some("2819c223-7f76-453a-919d-413861904646")
    );
    assert_eq!(
        user.external_id.as_ref().map(ExternalId::as_str),
        Some("701984")
    );
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_meta_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "meta": {
            "resourceType": "User",
            "created": "2010-01-23T04:56:22Z",
            "lastModified": "2011-05-13T04:42:34Z",
            "version": "W/\"a330bc54f0671c9\"",
            "location": "https://example.com/v2/Users/2819c223-7f76-453a-919d-413861904646",
        },
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let meta = user.meta.clone().unwrap();
    assert_eq!(meta.resource_type.as_deref(), Some("User"));
    assert_eq!(meta.last_modified.as_deref(), Some("2011-05-13T04:42:34Z"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_name_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "name": {
            "formatted": "Ms. Barbara J Jensen, III",
            "familyName": "Jensen",
            "givenName": "Barbara",
            "middleName": "Jane",
            "honorificPrefix": "Ms.",
            "honorificSuffix": "III",
        },
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let name = user.name.clone().unwrap();
    assert_eq!(name.family_name.as_deref(), Some("Jensen"));
    assert_eq!(name.honorific_suffix.as_deref(), Some("III"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn redacts_the_name_in_its_own_debug_output() {
    let name = Name {
        family_name: Some("Jensen".into()),
        ..Name::default()
    };

    let debug = format!("{name:?}");

    assert!(!debug.contains("Jensen"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_singular_attributes_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "displayName": "Babs Jensen",
        "nickName": "Babs",
        "profileUrl": "https://login.example.com/bjensen",
        "title": "Tour Guide",
        "userType": "Employee",
        "preferredLanguage": "en-US",
        "locale": "en-US",
        "timezone": "America/Los_Angeles",
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    assert_eq!(user.display_name.as_deref(), Some("Babs Jensen"));
    assert_eq!(user.nick_name.as_deref(), Some("Babs"));
    assert_eq!(
        user.profile_url.as_deref(),
        Some("https://login.example.com/bjensen")
    );
    assert_eq!(user.title.as_deref(), Some("Tour Guide"));
    assert_eq!(user.user_type.as_deref(), Some("Employee"));
    assert_eq!(user.preferred_language.as_deref(), Some("en-US"));
    assert_eq!(user.locale.as_deref(), Some("en-US"));
    assert_eq!(user.timezone.as_deref(), Some("America/Los_Angeles"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_password_but_never_returns_it() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "bjensen@example.com",
        "password": "t1meMa$heen",
    }))
    .unwrap();

    let password = user.password.as_ref().map(|secret| secret.expose_secret());
    assert_eq!(password, Some("t1meMa$heen"));
    assert_eq!(serde_json::to_value(&user).unwrap().get("password"), None);
}

#[test]
fn reads_the_emails_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "emails": [
            { "value": "bjensen@example.com", "type": "work", "primary": true },
            { "value": "babs@jensen.org", "type": "home" },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let work = user.emails.first().unwrap();
    assert_eq!(work.value.as_deref(), Some("bjensen@example.com"));
    assert_eq!(work.r#type, Some(EmailType::Work));
    assert_eq!(work.primary, Some(true));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn keeps_an_email_type_outside_the_canonical_values() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "emails": [{ "value": "babs@school.edu", "type": "school" }],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let email = user.emails.first().unwrap();
    assert_eq!(email.r#type, Some(EmailType::Custom("school".into())));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_email_type_both_ways() {
    let canonical = [
        ("work", EmailType::Work),
        ("home", EmailType::Home),
        ("other", EmailType::Other),
    ];

    for (text, email_type) in canonical {
        assert_eq!(EmailType::from(text.to_owned()), email_type);
        assert_eq!(String::from(email_type), text);
    }
}

#[test]
fn redacts_an_email_in_its_own_debug_output() {
    let email = Email {
        value: Some("babs@jensen.org".into()),
        ..Email::default()
    };

    let debug = format!("{email:?}");

    assert!(!debug.contains("babs@jensen.org"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_phone_numbers_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "phoneNumbers": [
            { "value": "555-555-5555", "type": "work" },
            { "value": "555-555-4444", "type": "mobile" },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let mobile = user.phone_numbers.get(1).unwrap();
    assert_eq!(mobile.value.as_deref(), Some("555-555-4444"));
    assert_eq!(mobile.r#type, Some(PhoneNumberType::Mobile));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn keeps_a_phone_number_type_outside_the_canonical_values() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "phoneNumbers": [{ "value": "tel:+1-201-555-0123", "type": "satellite" }],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let phone_number = user.phone_numbers.first().unwrap();
    assert_eq!(
        phone_number.r#type,
        Some(PhoneNumberType::Custom("satellite".into()))
    );
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_phone_number_type_both_ways() {
    let canonical = [
        ("work", PhoneNumberType::Work),
        ("home", PhoneNumberType::Home),
        ("mobile", PhoneNumberType::Mobile),
        ("fax", PhoneNumberType::Fax),
        ("pager", PhoneNumberType::Pager),
        ("other", PhoneNumberType::Other),
    ];

    for (text, phone_number_type) in canonical {
        assert_eq!(PhoneNumberType::from(text.to_owned()), phone_number_type);
        assert_eq!(String::from(phone_number_type), text);
    }
}

#[test]
fn redacts_a_phone_number_in_its_own_debug_output() {
    let phone_number = PhoneNumber {
        value: Some("555-555-4444".into()),
        ..PhoneNumber::default()
    };

    let debug = format!("{phone_number:?}");

    assert!(!debug.contains("555-555-4444"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_ims_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "ims": [
            { "value":  "someaimhandle", "type":  "aim" },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.ims.first().unwrap();
    assert_eq!(entry.value.as_deref(), Some("someaimhandle"));
    assert_eq!(entry.r#type, Some(ImType::Aim));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn keeps_an_im_type_outside_the_canonical_values() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "ims": [{ "value": "@babs:example.org", "type": "matrix" }],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.ims.first().unwrap();
    assert_eq!(entry.r#type, Some(ImType::Custom("matrix".into())));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_im_type_both_ways() {
    let canonical = [
        ("aim", ImType::Aim),
        ("gtalk", ImType::Gtalk),
        ("icq", ImType::Icq),
        ("xmpp", ImType::Xmpp),
        ("msn", ImType::Msn),
        ("skype", ImType::Skype),
        ("qq", ImType::Qq),
        ("yahoo", ImType::Yahoo),
        ("other", ImType::Other),
    ];

    for (text, value_type) in canonical {
        assert_eq!(ImType::from(text.to_owned()), value_type);
        assert_eq!(String::from(value_type), text);
    }
}

#[test]
fn redacts_an_im_in_its_own_debug_output() {
    let entry = Im {
        value: Some("someaimhandle".into()),
        ..Im::default()
    };

    let debug = format!("{entry:?}");

    assert!(!debug.contains("someaimhandle"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_photos_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "photos": [
            { "value":  "https://photos.example.com/profilephoto/72930000000Ccne/F", "type":  "photo" },
            { "value":  "https://photos.example.com/profilephoto/72930000000Ccne/T", "type":  "thumbnail" },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.photos.get(1).unwrap();
    assert_eq!(
        entry.value.as_deref(),
        Some("https://photos.example.com/profilephoto/72930000000Ccne/T")
    );
    assert_eq!(entry.r#type, Some(PhotoType::Thumbnail));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn keeps_a_photo_type_outside_the_canonical_values() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "photos": [{ "value": "https://photos.example.com/profilephoto/72930000000Ccne/B", "type": "banner" }],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.photos.first().unwrap();
    assert_eq!(entry.r#type, Some(PhotoType::Custom("banner".into())));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_photo_type_both_ways() {
    let canonical = [
        ("photo", PhotoType::Photo),
        ("thumbnail", PhotoType::Thumbnail),
    ];

    for (text, value_type) in canonical {
        assert_eq!(PhotoType::from(text.to_owned()), value_type);
        assert_eq!(String::from(value_type), text);
    }
}

#[test]
fn redacts_a_photo_in_its_own_debug_output() {
    let entry = Photo {
        value: Some("https://photos.example.com/profilephoto/72930000000Ccne/F".into()),
        ..Photo::default()
    };

    let debug = format!("{entry:?}");

    assert!(
        !debug.contains("https://photos.example.com/profilephoto/72930000000Ccne/F"),
        "{debug}"
    );
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_addresses_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "addresses": [
            {
                "type": "work",
                "streetAddress": "100 Universal City Plaza",
                "locality": "Hollywood",
                "region": "CA",
                "postalCode": "91608",
                "country": "USA",
                "formatted": "100 Universal City Plaza\nHollywood, CA 91608 USA",
                "primary": true,
            },
            {
                "type": "home",
                "streetAddress": "456 Hollywood Blvd",
                "locality": "Hollywood",
                "region": "CA",
                "postalCode": "91608",
                "country": "USA",
                "formatted": "456 Hollywood Blvd\nHollywood, CA 91608 USA",
            },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let work = user.addresses.first().unwrap();
    assert_eq!(
        work.street_address.as_deref(),
        Some("100 Universal City Plaza")
    );
    assert_eq!(work.postal_code.as_deref(), Some("91608"));
    assert_eq!(work.r#type, Some(AddressType::Work));
    assert_eq!(work.primary, Some(true));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn keeps_an_address_type_outside_the_canonical_values() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "addresses": [{ "locality": "Hollywood", "type": "billing" }],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let address = user.addresses.first().unwrap();
    assert_eq!(address.r#type, Some(AddressType::Custom("billing".into())));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_address_type_both_ways() {
    let canonical = [
        ("work", AddressType::Work),
        ("home", AddressType::Home),
        ("other", AddressType::Other),
    ];

    for (text, address_type) in canonical {
        assert_eq!(AddressType::from(text.to_owned()), address_type);
        assert_eq!(String::from(address_type), text);
    }
}

#[test]
fn redacts_an_address_in_its_own_debug_output() {
    let address = Address {
        street_address: Some("456 Hollywood Blvd".into()),
        postal_code: Some("91608".into()),
        ..Address::default()
    };

    let debug = format!("{address:?}");

    assert!(!debug.contains("456 Hollywood Blvd"), "{debug}");
    assert!(!debug.contains("91608"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_entitlements_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "entitlements": [{"value": "admin-console", "type": "application"}],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.entitlements.first().unwrap();
    assert_eq!(entry.value.as_deref(), Some("admin-console"));
    assert_eq!(entry.r#type.as_deref(), Some("application"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_roles_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "roles": [{"value": "Student"}],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.roles.first().unwrap();
    assert_eq!(entry.value.as_deref(), Some("Student"));
    assert_eq!(entry.r#type.as_deref(), None);
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_x509_certificates_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "x509Certificates": [{"value": "MIIDQzCCAqygAwIBAgICEAAwDQYJKoZIhvcNAQEFBQAwTjELMAkGA1UEBhMCVVMx"}],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let entry = user.x509_certificates.first().unwrap();
    assert_eq!(
        entry.value.as_deref(),
        Some("MIIDQzCCAqygAwIBAgICEAAwDQYJKoZIhvcNAQEFBQAwTjELMAkGA1UEBhMCVVMx")
    );
    assert_eq!(entry.r#type.as_deref(), None);
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn redacts_an_x509_certificate_in_its_own_debug_output() {
    let entry = X509Certificate {
        value: Some("MIIDQzCCAqygAwIBAgICEAAwDQYJKoZIhvcNAQEFBQAwTjELMAkGA1UEBhMCVVMx".into()),
        ..X509Certificate::default()
    };

    let debug = format!("{entry:?}");

    assert!(
        !debug.contains("MIIDQzCCAqygAwIBAgICEAAwDQYJKoZIhvcNAQEFBQAwTjELMAkGA1UEBhMCVVMx"),
        "{debug}"
    );
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn reads_the_groups_of_a_user() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "groups": [
            {
                "value": "e9e30dba-f08f-4109-8486-d5c6a331660a",
                "$ref": "https://example.com/v2/Groups/e9e30dba-f08f-4109-8486-d5c6a331660a",
                "display": "Tour Guides",
            },
            {
                "value": "fc348aa8-3835-40eb-a20b-c726e15c55b5",
                "$ref": "https://example.com/v2/Groups/fc348aa8-3835-40eb-a20b-c726e15c55b5",
                "display": "Employees",
            },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let group = user.groups.first().unwrap();
    assert_eq!(
        group.value.as_deref(),
        Some("e9e30dba-f08f-4109-8486-d5c6a331660a")
    );
    assert_eq!(
        group.reference.as_deref(),
        Some("https://example.com/v2/Groups/e9e30dba-f08f-4109-8486-d5c6a331660a")
    );
    assert_eq!(group.display.as_deref(), Some("Tour Guides"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn reads_the_type_of_a_group_membership() {
    let input = serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
        "userName": "bjensen@example.com",
        "groups": [
            { "value": "e9e30dba", "type": "direct" },
            { "value": "fc348aa8", "type": "dynamic" },
        ],
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let types: Vec<_> = user
        .groups
        .iter()
        .map(|group| group.r#type.clone())
        .collect();
    assert_eq!(
        types,
        [
            Some(GroupMembershipType::Direct),
            Some(GroupMembershipType::Custom("dynamic".into())),
        ]
    );
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn maps_each_canonical_group_membership_type_both_ways() {
    let canonical = [
        ("direct", GroupMembershipType::Direct),
        ("indirect", GroupMembershipType::Indirect),
    ];

    for (text, membership_type) in canonical {
        assert_eq!(GroupMembershipType::from(text.to_owned()), membership_type);
        assert_eq!(String::from(membership_type), text);
    }
}

#[test]
fn reads_the_enterprise_extension_of_a_user() {
    let input = serde_json::json!({
        "schemas": [
            "urn:ietf:params:scim:schemas:core:2.0:User",
            "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User",
        ],
        "userName": "bjensen@example.com",
        "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User": {
            "employeeNumber": "701984",
            "costCenter": "4130",
            "organization": "Universal Studios",
            "division": "Theme Park",
            "department": "Tour Operations",
            "manager": {
                "value": "26118915-6090-4610-87e4-49d8ca9f808d",
                "$ref": "../Users/26118915-6090-4610-87e4-49d8ca9f808d",
                "displayName": "John Smith",
            },
        },
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();

    let enterprise = user.enterprise.clone().unwrap();
    assert_eq!(enterprise.department.as_deref(), Some("Tour Operations"));
    let manager = enterprise.manager.unwrap();
    assert_eq!(manager.display_name.as_deref(), Some("John Smith"));
    assert_eq!(serde_json::to_value(&user).unwrap(), input);
}

#[test]
fn redacts_the_enterprise_extension_in_its_own_debug_output() {
    let enterprise = EnterpriseUser {
        employee_number: Some("701984".into()),
        manager: Some(Manager {
            display_name: Some("John Smith".into()),
            ..Manager::default()
        }),
        ..EnterpriseUser::default()
    };

    let debug = format!("{enterprise:?}");

    assert!(!debug.contains("701984"), "{debug}");
    assert!(!debug.contains("John Smith"), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn rejects_a_user_with_an_empty_id() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "id": "",
        "userName": "bjensen@example.com",
    })) else {
        panic!("a user with an empty id must be rejected");
    };

    assert!(
        error.to_string().contains("id must not be empty"),
        "{error}"
    );
}

#[test]
fn rejects_a_user_with_an_empty_external_id() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "externalId": "",
        "userName": "bjensen@example.com",
    })) else {
        panic!("a user with an empty externalId must be rejected");
    };

    assert!(
        error.to_string().contains("externalId must not be empty"),
        "{error}"
    );
}

#[test]
fn keeps_an_unknown_sub_attribute_of_an_email_on_roundtrip() {
    let emails = serde_json::json!([{ "value": "bjensen@example.com", "label": "desk" }]);

    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "bjensen",
        "emails": emails,
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&user).unwrap().get("emails"),
        Some(&emails)
    );
}

#[test]
fn keeps_the_unknown_sub_attributes_of_every_complex_value_on_roundtrip() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let input = serde_json::json!({
        "userName": "bjensen",
        "name": { "familyName": "Jensen", "pronoun": "she" },
        "phoneNumbers": [{ "value": "555-555-8377", "label": "desk" }],
        "ims": [{ "value": "someaimhandle", "label": "desk" }],
        "photos": [{ "value": "https://photos.example.com/1.jpg", "label": "desk" }],
        "addresses": [{ "locality": "Hollywood", "label": "desk" }],
        "entitlements": [{ "value": "admin", "label": "desk" }],
        "roles": [{ "value": "admin", "label": "desk" }],
        "x509Certificates": [{ "value": "MIIDQzCCAqygAwIBAgICEAAwDQYJKoZIhvcNAQEFBQAw", "label": "desk" }],
        "groups": [{ "value": "e9e30dba", "label": "desk" }],
        enterprise: { "manager": { "value": "26118915", "note": "interim" } },
    });

    let user: ScimUser = serde_json::from_value(input.clone()).unwrap();
    let output = serde_json::to_value(&user).unwrap();

    for (attribute, value) in input.as_object().unwrap() {
        assert_eq!(output.get(attribute), Some(value), "{attribute}");
    }
}

#[test]
fn redacts_the_unknown_sub_attributes_in_user_debug_output() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "bjensen",
        "name": { "pronoun": "secret-0" },
        "emails": [{ "label": "secret-1" }],
        "phoneNumbers": [{ "label": "secret-2" }],
        "ims": [{ "label": "secret-3" }],
        "photos": [{ "label": "secret-4" }],
        "addresses": [{ "label": "secret-5" }],
        "entitlements": [{ "label": "secret-6" }],
        "roles": [{ "label": "secret-7" }],
        "x509Certificates": [{ "label": "secret-8" }],
        "groups": [{ "label": "secret-9" }],
        enterprise: { "manager": { "note": "secret-10" }, "badge": "secret-11" },
    }))
    .unwrap();

    let debug = format!("{user:?}");

    assert!(!debug.contains("secret-"), "{debug}");
}

#[test]
fn keeps_an_unknown_attribute_of_the_enterprise_extension_on_roundtrip() {
    let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
    let extension = serde_json::json!({ "department": "Tour Operations", "badge": "B-17" });

    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "bjensen",
        enterprise: extension,
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&user).unwrap().get(enterprise),
        Some(&extension)
    );
}

#[test]
fn writes_the_core_schema_of_a_new_user() {
    let user = ScimUser::new(UserName::parse("bjensen").unwrap());

    assert_eq!(
        serde_json::to_value(&user).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:User"
        ]))
    );
}

#[test]
fn writes_the_enterprise_schema_of_a_user_with_the_extension() {
    let mut user = ScimUser::new(UserName::parse("bjensen").unwrap());
    user.enterprise = Some(EnterpriseUser::default());

    assert_eq!(
        serde_json::to_value(&user).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:User",
            "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User",
        ]))
    );
}

#[test]
fn writes_the_schema_of_each_extension_that_the_crate_does_not_model() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "userName": "bjensen",
        "urn:example:params:scim:schemas:extension:badge:2.0:User": { "badge": "B-17" },
        "customAttr": 42,
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&user).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:User",
            "urn:example:params:scim:schemas:extension:badge:2.0:User",
        ]))
    );
}

#[test]
fn writes_the_schemas_of_the_attributes_and_not_the_schemas_read() {
    let user: ScimUser = serde_json::from_value(serde_json::json!({
        "schemas": [
            "urn:ietf:params:scim:schemas:core:2.0:User",
            "urn:example:params:scim:schemas:extension:badge:2.0:User",
        ],
        "userName": "bjensen",
    }))
    .unwrap();

    assert_eq!(
        serde_json::to_value(&user).unwrap().get("schemas"),
        Some(&serde_json::json!([
            "urn:ietf:params:scim:schemas:core:2.0:User"
        ]))
    );
}

#[test]
fn rejects_schemas_without_the_core_schema_of_a_user() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "schemas": ["urn:ietf:params:scim:schemas:extension:enterprise:2.0:User"],
        "userName": "bjensen",
    })) else {
        panic!("schemas without the core schema must be rejected");
    };

    assert!(
        error
            .to_string()
            .contains("schemas must list urn:ietf:params:scim:schemas:core:2.0:User"),
        "{error}"
    );
}

#[test]
fn reads_a_user_with_empty_schemas() {
    let user = serde_json::from_value::<ScimUser>(serde_json::json!({
        "schemas": [],
        "userName": "bjensen",
    }));

    assert!(user.is_ok());
}

#[test]
fn rejects_schemas_with_the_core_schema_in_upper_case() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "schemas": ["URN:IETF:PARAMS:SCIM:SCHEMAS:CORE:2.0:USER"],
        "userName": "bjensen",
    })) else {
        panic!("the core schema in upper case must be rejected");
    };

    assert!(error.to_string().contains("schemas must list"), "{error}");
}

#[test]
fn rejects_schemas_that_are_not_an_array() {
    let Err(error) = serde_json::from_value::<ScimUser>(serde_json::json!({
        "schemas": "urn:ietf:params:scim:schemas:core:2.0:User",
        "userName": "bjensen",
    })) else {
        panic!("schemas that are not an array must be rejected");
    };

    assert!(error.to_string().contains("schemas must list"), "{error}");
}

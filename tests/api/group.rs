use scim2_rfc::{Group, MemberRef};

#[test]
fn builds_a_group_from_its_display_name() {
    let group = Group::new("Tour Guides");

    assert_eq!(
        serde_json::to_value(&group).unwrap(),
        serde_json::json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
            "displayName": "Tour Guides",
        })
    );
}

#[test]
fn builds_a_member_from_its_value() {
    let member = MemberRef::new("2819c223-7f76-453a-919d-413861904646");

    assert_eq!(
        serde_json::to_value(&member).unwrap(),
        serde_json::json!({ "value": "2819c223-7f76-453a-919d-413861904646" })
    );
}

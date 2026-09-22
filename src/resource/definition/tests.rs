use super::*;
use crate::{SchemaAttribute, SchemaExtension};

#[test]
fn defines_the_users_with_their_schema_and_the_enterprise_extension() {
    let definition = ResourceDefinition::user();

    assert_eq!(definition.resource_type(), &ResourceType::user());
    assert_eq!(definition.core(), &Schema::user());
    assert_eq!(definition.extensions(), [Schema::enterprise_user()]);
}

#[test]
fn defines_the_groups_with_their_schema() {
    let definition = ResourceDefinition::group();

    assert_eq!(definition.resource_type(), &ResourceType::group());
    assert_eq!(definition.core(), &Schema::group());
    assert!(definition.extensions().is_empty());
}

const BADGE: &str = "urn:example:params:scim:schemas:core:2.0:Badge";
const ACCESS: &str = "urn:example:params:scim:schemas:extension:access:2.0:Badge";

fn a_badge_type() -> ResourceType {
    let mut resource_type = ResourceType::new("Badge", "/Badges", BADGE);
    resource_type
        .schema_extensions
        .push(SchemaExtension::new(ACCESS, true));
    resource_type
}

#[test]
fn defines_a_resource_type_from_the_schemas_that_it_names() {
    let badge = Schema::new(BADGE, vec![SchemaAttribute::string("code", "The code.")]);
    let access = Schema::new(
        ACCESS,
        vec![SchemaAttribute::integer("level", "The level.")],
    );

    let definition = ResourceDefinition::new(
        a_badge_type(),
        &[access.clone(), Schema::user(), badge.clone()],
    )
    .unwrap();

    assert_eq!(definition.core(), &badge);
    assert_eq!(definition.extensions(), [access]);
}

#[test]
fn refuses_a_resource_type_whose_schemas_are_not_all_defined() {
    let badge = Schema::new(BADGE, Vec::new());
    let access = Schema::new(ACCESS, Vec::new());

    for schemas in [vec![access], vec![badge]] {
        assert!(
            matches!(
                ResourceDefinition::new(a_badge_type(), &schemas),
                Err(Error::InvalidValue(_))
            ),
            "{schemas:?}"
        );
    }
}

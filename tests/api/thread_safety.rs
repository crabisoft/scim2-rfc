use scim2_rfc::*;

fn assert_send_sync<T: Send + Sync + 'static>() {}

#[test]
fn shares_every_public_type_across_threads() {
    assert_send_sync::<Address>();
    assert_send_sync::<AddressType>();
    assert_send_sync::<AttributePath>();
    assert_send_sync::<AttributeType>();
    assert_send_sync::<AuthenticationScheme>();
    assert_send_sync::<AuthenticationSchemeType>();
    assert_send_sync::<BulkCapability>();
    assert_send_sync::<Capability>();
    assert_send_sync::<CompareOperator>();
    assert_send_sync::<CompareValue>();
    assert_send_sync::<Email>();
    assert_send_sync::<EmailType>();
    assert_send_sync::<EnterpriseUser>();
    assert_send_sync::<Entitlement>();
    assert_send_sync::<Error>();
    assert_send_sync::<ExternalId>();
    assert_send_sync::<Filter>();
    assert_send_sync::<FilterCapability>();
    assert_send_sync::<Group>();
    assert_send_sync::<GroupMembership>();
    assert_send_sync::<GroupMembershipType>();
    assert_send_sync::<Im>();
    assert_send_sync::<ImType>();
    assert_send_sync::<Listed<ScimUser>>();
    assert_send_sync::<ListQuery>();
    assert_send_sync::<ListResponse<ScimUser>>();
    assert_send_sync::<Manager>();
    assert_send_sync::<MemberRef>();
    assert_send_sync::<MemberType>();
    assert_send_sync::<Meta>();
    assert_send_sync::<Mutability>();
    assert_send_sync::<Name>();
    assert_send_sync::<NfcLowercase>();
    assert_send_sync::<PageQuery>();
    assert_send_sync::<PageSizes>();
    assert_send_sync::<Pagination>();
    assert_send_sync::<Password>();
    assert_send_sync::<PasswordChange>();
    assert_send_sync::<PatchOperation>();
    assert_send_sync::<PatchPath>();
    assert_send_sync::<PatchRequest>();
    assert_send_sync::<PatchVerb>();
    assert_send_sync::<PhoneNumber>();
    assert_send_sync::<PhoneNumberType>();
    assert_send_sync::<Photo>();
    assert_send_sync::<PhotoType>();
    assert_send_sync::<PreparedUser>();
    assert_send_sync::<Projection>();
    assert_send_sync::<ResourceDefinition>();
    assert_send_sync::<ResourceId>();
    assert_send_sync::<ResourceType>();
    assert_send_sync::<Returned>();
    assert_send_sync::<Role>();
    assert_send_sync::<Schema>();
    assert_send_sync::<SchemaAttribute>();
    assert_send_sync::<SchemaExtension>();
    assert_send_sync::<ScimErrorResponse>();
    assert_send_sync::<ScimType>();
    assert_send_sync::<ScimUser>();
    assert_send_sync::<ServiceProviderConfig>();
    assert_send_sync::<Sort>();
    assert_send_sync::<Uniqueness>();
    assert_send_sync::<UserName>();
    assert_send_sync::<UsernameCaseMapped>();
    assert_send_sync::<UserNameKey>();
    assert_send_sync::<X509Certificate>();
}

#[cfg(feature = "tower")]
#[test]
fn shares_the_body_of_the_tower_service_across_threads() {
    assert_send_sync::<ScimBody>();
}

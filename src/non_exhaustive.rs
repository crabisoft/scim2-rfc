//! Checks that the public types stay open: a new field or variant does not
//! break the code of a user. Each block must fail to compile.

/// ```compile_fail
/// let _ = scim2_rfc::Address { ..Default::default() };
/// ```
pub struct Address;

/// ```compile_fail
/// let _ = scim2_rfc::Email { ..Default::default() };
/// ```
pub struct Email;

/// ```compile_fail
/// let _ = scim2_rfc::EnterpriseUser { ..Default::default() };
/// ```
pub struct EnterpriseUser;

/// ```compile_fail
/// let _ = scim2_rfc::Entitlement { ..Default::default() };
/// ```
pub struct Entitlement;

/// ```compile_fail
/// let _ = scim2_rfc::Group { ..scim2_rfc::Group::new("Tour Guides") };
/// ```
pub struct Group;

/// ```compile_fail
/// let _ = scim2_rfc::GroupMembership { ..Default::default() };
/// ```
pub struct GroupMembership;

/// ```compile_fail
/// let _ = scim2_rfc::Im { ..Default::default() };
/// ```
pub struct Im;

/// ```compile_fail
/// let _ = scim2_rfc::Manager { ..Default::default() };
/// ```
pub struct Manager;

/// ```compile_fail
/// let _ = scim2_rfc::MemberRef { ..scim2_rfc::MemberRef::new("2819c223") };
/// ```
pub struct MemberRef;

/// ```compile_fail
/// let _ = scim2_rfc::Meta { ..Default::default() };
/// ```
pub struct Meta;

/// ```compile_fail
/// let _ = scim2_rfc::Name { ..Default::default() };
/// ```
pub struct Name;

/// ```compile_fail
/// let _ = scim2_rfc::PhoneNumber { ..Default::default() };
/// ```
pub struct PhoneNumber;

/// ```compile_fail
/// let _ = scim2_rfc::Photo { ..Default::default() };
/// ```
pub struct Photo;

/// ```compile_fail
/// let _ = scim2_rfc::Role { ..Default::default() };
/// ```
pub struct Role;

/// ```compile_fail
/// let _ = scim2_rfc::ScimUser { ..scim2_rfc::ScimUser::new(scim2_rfc::UserName::parse("bjensen").unwrap()) };
/// ```
pub struct ScimUser;

/// ```compile_fail
/// let _ = scim2_rfc::X509Certificate { ..Default::default() };
/// ```
pub struct X509Certificate;

/// ```compile_fail
/// let _ = scim2_rfc::PageSizes { ..scim2_rfc::PageSizes::new(20, 100) };
/// ```
pub struct PageSizes;

/// ```compile_fail
/// fn text(value: scim2_rfc::MemberType) {
///     match value {
///         scim2_rfc::MemberType::User | scim2_rfc::MemberType::Group => (),
///         scim2_rfc::MemberType::Custom(_) => (),
///     }
/// }
/// ```
pub struct MemberType;

/// ```compile_fail
/// fn text(value: scim2_rfc::AddressType) {
///     match value {
///         scim2_rfc::AddressType::Work | scim2_rfc::AddressType::Home | scim2_rfc::AddressType::Other => (),
///         scim2_rfc::AddressType::Custom(_) => (),
///     }
/// }
/// ```
pub struct AddressType;

/// ```compile_fail
/// fn text(value: scim2_rfc::EmailType) {
///     match value {
///         scim2_rfc::EmailType::Work | scim2_rfc::EmailType::Home | scim2_rfc::EmailType::Other => (),
///         scim2_rfc::EmailType::Custom(_) => (),
///     }
/// }
/// ```
pub struct EmailType;

/// ```compile_fail
/// fn text(value: scim2_rfc::GroupMembershipType) {
///     match value {
///         scim2_rfc::GroupMembershipType::Direct | scim2_rfc::GroupMembershipType::Indirect => (),
///         scim2_rfc::GroupMembershipType::Custom(_) => (),
///     }
/// }
/// ```
pub struct GroupMembershipType;

/// ```compile_fail
/// fn text(value: scim2_rfc::ImType) {
///     match value {
///         scim2_rfc::ImType::Aim | scim2_rfc::ImType::Gtalk | scim2_rfc::ImType::Icq | scim2_rfc::ImType::Xmpp | scim2_rfc::ImType::Msn | scim2_rfc::ImType::Skype | scim2_rfc::ImType::Qq | scim2_rfc::ImType::Yahoo | scim2_rfc::ImType::Other => (),
///         scim2_rfc::ImType::Custom(_) => (),
///     }
/// }
/// ```
pub struct ImType;

/// ```compile_fail
/// fn text(value: scim2_rfc::PhoneNumberType) {
///     match value {
///         scim2_rfc::PhoneNumberType::Work | scim2_rfc::PhoneNumberType::Home | scim2_rfc::PhoneNumberType::Mobile | scim2_rfc::PhoneNumberType::Fax | scim2_rfc::PhoneNumberType::Pager | scim2_rfc::PhoneNumberType::Other => (),
///         scim2_rfc::PhoneNumberType::Custom(_) => (),
///     }
/// }
/// ```
pub struct PhoneNumberType;

/// ```compile_fail
/// fn text(value: scim2_rfc::PhotoType) {
///     match value {
///         scim2_rfc::PhotoType::Photo | scim2_rfc::PhotoType::Thumbnail => (),
///         scim2_rfc::PhotoType::Custom(_) => (),
///     }
/// }
/// ```
pub struct PhotoType;

/// ```compile_fail
/// let _ = scim2_rfc::Capability { ..Default::default() };
/// ```
pub struct Capability;

/// ```compile_fail
/// let _ = scim2_rfc::BulkCapability { ..Default::default() };
/// ```
pub struct BulkCapability;

/// ```compile_fail
/// let _ = scim2_rfc::FilterCapability { ..Default::default() };
/// ```
pub struct FilterCapability;

/// ```compile_fail
/// let _ = scim2_rfc::Pagination {
///     cursor: false,
///     index: true,
///     default_page_size: None,
///     max_page_size: None,
/// };
/// ```
pub struct Pagination;

/// ```compile_fail
/// let _ = scim2_rfc::AuthenticationScheme {
///     ..scim2_rfc::AuthenticationScheme::new(
///         scim2_rfc::AuthenticationSchemeType::HttpBasic,
///         "HTTP Basic",
///         "Authentication scheme using the HTTP Basic Standard",
///     )
/// };
/// ```
pub struct AuthenticationScheme;

/// ```compile_fail
/// let _ = scim2_rfc::SchemaExtension {
///     schema: "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".into(),
///     required: false,
/// };
/// ```
pub struct SchemaExtension;

/// ```compile_fail
/// let _ = scim2_rfc::SchemaAttribute {
///     ..scim2_rfc::SchemaAttribute::string("nickName", "The casual way to address the user.")
/// };
/// ```
pub struct SchemaAttribute;

/// ```compile_fail
/// fn text(value: scim2_rfc::AttributeType) {
///     match value {
///         scim2_rfc::AttributeType::String | scim2_rfc::AttributeType::Boolean | scim2_rfc::AttributeType::Decimal | scim2_rfc::AttributeType::Integer | scim2_rfc::AttributeType::DateTime | scim2_rfc::AttributeType::Reference | scim2_rfc::AttributeType::Binary | scim2_rfc::AttributeType::Complex => (),
///     }
/// }
/// ```
pub struct AttributeType;

/// ```compile_fail
/// fn text(value: scim2_rfc::Mutability) {
///     match value {
///         scim2_rfc::Mutability::ReadOnly | scim2_rfc::Mutability::ReadWrite | scim2_rfc::Mutability::Immutable | scim2_rfc::Mutability::WriteOnly => (),
///     }
/// }
/// ```
pub struct Mutability;

/// ```compile_fail
/// fn text(value: scim2_rfc::Returned) {
///     match value {
///         scim2_rfc::Returned::Always | scim2_rfc::Returned::Never | scim2_rfc::Returned::Default | scim2_rfc::Returned::Request => (),
///     }
/// }
/// ```
pub struct Returned;

/// ```compile_fail
/// fn text(value: scim2_rfc::Uniqueness) {
///     match value {
///         scim2_rfc::Uniqueness::None | scim2_rfc::Uniqueness::Server | scim2_rfc::Uniqueness::Global => (),
///     }
/// }
/// ```
pub struct Uniqueness;

/// ```compile_fail
/// fn text(value: scim2_rfc::CompareOperator) {
///     use scim2_rfc::CompareOperator::*;
///     match value {
///         Equal | NotEqual | Contains | StartsWith | EndsWith => (),
///         GreaterThan | GreaterThanOrEqual | LessThan | LessThanOrEqual => (),
///     }
/// }
/// ```
pub struct CompareOperator;

/// ```compile_fail
/// fn text(value: scim2_rfc::CompareValue) {
///     use scim2_rfc::CompareValue::*;
///     match value {
///         Null | Boolean(_) | Number(_) | String(_) => (),
///     }
/// }
/// ```
pub struct CompareValue;

/// ```compile_fail
/// fn text(value: scim2_rfc::Filter) {
///     use scim2_rfc::Filter::*;
///     match value {
///         Present(_) | Compare { .. } | And(..) | Or(..) | Not(_) | ValuePath { .. } => (),
///     }
/// }
/// ```
pub struct Filter;

/// ```compile_fail
/// let _ = scim2_rfc::PatchRequest { operations: Vec::new() };
/// ```
pub struct PatchRequest;

/// ```compile_fail
/// let _ = scim2_rfc::PatchOperation {
///     verb: scim2_rfc::PatchVerb::Remove,
///     path: None,
///     value: None,
/// };
/// ```
pub struct PatchOperation;

/// ```compile_fail
/// fn text(value: scim2_rfc::PatchVerb) {
///     use scim2_rfc::PatchVerb::*;
///     match value {
///         Add | Remove | Replace => (),
///     }
/// }
/// ```
pub struct PatchVerb;

/// ```compile_fail
/// fn text(value: scim2_rfc::PatchPath) {
///     use scim2_rfc::PatchPath::*;
///     match value {
///         Attribute(_) | Values { .. } | Expression(_) => (),
///     }
/// }
/// ```
pub struct PatchPath;

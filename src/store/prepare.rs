use serde_json::{Map, Value};

use crate::filter::has_value;
use crate::resource::{boolean_from_text, common_attributes};
use crate::{
    AttributeType, Error, Group, Mutability, Password, ResourceDefinition, SchemaAttribute,
    ScimUser, UserNameComparison, UserNameKey,
};

/// A user ready for the store: the representation of a request with the
/// rules of the service provider applied, the comparison key of its user
/// name, and what the request does to the password.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PreparedUser {
    /// The user to store. Its `password` is always `None`: the password is
    /// in [`PreparedUser::password`].
    pub user: ScimUser,
    /// The comparison key of the user name, which the store keeps unique.
    pub user_name_key: UserNameKey,
    /// What the request does to the password.
    pub password: PasswordChange,
}

/// What a request does to the password of a user.
///
/// A client never reads the password ([RFC 7643 §4.1.1]), so a request that
/// leaves it out keeps it. A store that keeps the password locally hashes
/// the value of [`PasswordChange::Set`], as RFC 7643 §4.1.1 recommends.
///
/// [RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
#[derive(Debug, Clone)]
pub enum PasswordChange {
    /// The request leaves the password as it is. A new user has no
    /// password.
    Unchanged,
    /// The request sets this password, in cleartext.
    Set(Password),
    /// The request removes the password: a PUT that sets it to `null`, or a
    /// PATCH that removes it.
    Removed,
}

/// Prepares the body of a request that creates or replaces a user.
///
/// # Errors
///
/// Returns [`Error::InvalidValue`] when the body is not a valid user.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, PasswordChange, ResourceDefinition, UsernameCaseMapped, prepare_user};
/// use serde_json::json;
///
/// let definition = ResourceDefinition::user();
///
/// let body = json!({"userName": "bjensen", "password": "t1meMa$heen"});
/// let prepared = prepare_user(&body, &definition, &UsernameCaseMapped)?;
/// assert!(prepared.user.password.is_none());
/// assert!(matches!(prepared.password, PasswordChange::Set(_)));
///
/// let body = json!({"userName": "bjensen", "password": null});
/// let prepared = prepare_user(&body, &definition, &UsernameCaseMapped)?;
/// assert!(matches!(prepared.password, PasswordChange::Removed));
///
/// let body = json!({"displayName": "Babs"});
/// let error = prepare_user(&body, &definition, &UsernameCaseMapped).unwrap_err();
/// assert!(matches!(error, Error::InvalidValue(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn prepare_user(
    body: &Value,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<PreparedUser, Error> {
    let mut user: ScimUser = read_defined_part(body, definition)?;
    let Some(user_name) = &user.user_name else {
        return Err(Error::InvalidValue("userName is required".into()));
    };
    let user_name_key = comparison.key(user_name)?;
    // A client never reads the password (RFC 7643 §4.1.1): a body that
    // leaves it out keeps it, and a "null" removes it.
    let sent = body.as_object().is_some_and(|members| {
        members
            .keys()
            .any(|name| name.eq_ignore_ascii_case("password"))
    });
    let password = match user.password.take() {
        Some(password) => PasswordChange::Set(password),
        None if sent => PasswordChange::Removed,
        None => PasswordChange::Unchanged,
    };
    Ok(PreparedUser {
        user,
        user_name_key,
        password,
    })
}

/// Prepares the body of a request that creates or replaces a group.
///
/// # Errors
///
/// Returns [`Error::InvalidValue`] when the body is not a valid group.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, ResourceDefinition, prepare_group};
/// use serde_json::json;
///
/// let definition = ResourceDefinition::group();
///
/// let body = json!({"displayName": "Admins", "members": [{"value": "user-1"}]});
/// let group = prepare_group(&body, &definition)?;
/// assert!(group.id.is_none());
///
/// let body = json!({"members": []});
/// let error = prepare_group(&body, &definition).unwrap_err();
/// assert!(matches!(error, Error::InvalidValue(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn prepare_group(body: &Value, definition: &ResourceDefinition) -> Result<Group, Error> {
    read_defined_part(body, definition)
}

// Reads the part of the body that the definition names and that a client
// can write, once its required attributes are checked.
fn read_defined_part<T: serde::de::DeserializeOwned>(
    body: &Value,
    definition: &ResourceDefinition,
) -> Result<T, Error> {
    // Not in RFC 7643, whose values follow the type and format of their
    // attribute and give "primary" true once (§2.3.6, §2.4, §4.1.2): the
    // values of a body are kept
    // as sent, a binary value that is not base64, a certificate value that
    // holds several certificates, a country that is not an ISO 3166 code and
    // several primary values included (conformance:
    // create-with-a-binary-value-that-is-not-base64, conformance:
    // create-with-two-certificates-in-one-value, conformance:
    // create-with-a-country-that-is-not-iso-3166, conformance:
    // create-with-two-primary-values).
    let defined = defined_part(body, definition);
    check_required(&defined, definition)?;
    serde_json::from_value(defined).map_err(|error| Error::InvalidValue(error.to_string()))
}

// Returns the body without its read-only attributes and without the
// attributes that the definition does not name. Not in RFC 7643, whose
// "schemas" only lists the schemas of the resource type (§3): a body that
// lists another schema is accepted, and the schema is ignored, as RFC 7644
// §3.3 lets a server ignore POSTed content (conformance:
// create-with-a-schema-of-another-resource-type).
fn defined_part(body: &Value, definition: &ResourceDefinition) -> Value {
    let Value::Object(object) = body else {
        return body.clone();
    };
    let attributes: Vec<&SchemaAttribute> = definition
        .core()
        .attributes
        .iter()
        .chain(common_attributes())
        .collect();
    let mut kept = writable_members(object, &attributes);
    for extension in definition.extensions() {
        if let Some((_, Value::Object(members))) = object
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&extension.id))
        {
            let attributes: Vec<&SchemaAttribute> = extension.attributes.iter().collect();
            kept.insert(
                extension.id.clone(),
                Value::Object(writable_members(members, &attributes)),
            );
        }
    }
    Value::Object(kept)
}

// Returns the members of a JSON object that `attributes` defines and that
// are not read-only, with the same rule for their sub-attributes. Each
// member takes the name that `attributes` gives it: RFC 7643 §2.1 makes
// attribute names case-insensitive.
fn writable_members(
    object: &Map<String, Value>,
    attributes: &[&SchemaAttribute],
) -> Map<String, Value> {
    object
        .iter()
        .filter_map(|(name, value)| {
            let attribute = attributes
                .iter()
                .find(|attribute| attribute.name.eq_ignore_ascii_case(name))?;
            if attribute.mutability == Mutability::ReadOnly {
                return None;
            }
            Some((attribute.name.clone(), writable_value(value, attribute)))
        })
        .collect()
}

fn writable_value(value: &Value, attribute: &SchemaAttribute) -> Value {
    // Not in RFC 7643, whose boolean is a JSON literal (§2.3.2): the text
    // "true" or "false", whatever its case, stands for a boolean, as some
    // clients send it so (conformance: create-with-a-boolean-as-a-text).
    if let (AttributeType::Boolean, Value::String(text)) = (attribute.r#type, value) {
        if let Some(boolean) = boolean_from_text(text) {
            return Value::Bool(boolean);
        }
    }
    if attribute.sub_attributes.is_empty() {
        return value.clone();
    }
    let sub_attributes: Vec<&SchemaAttribute> = attribute.sub_attributes.iter().collect();
    match value {
        Value::Object(members) => Value::Object(writable_members(members, &sub_attributes)),
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|value| writable_value(value, attribute))
                .collect(),
        ),
        value => value.clone(),
    }
}

// Checks that the body has the required extensions, and in each schema the
// required attributes that a client can write.
fn check_required(body: &Value, definition: &ResourceDefinition) -> Result<(), Error> {
    let empty = Map::new();
    let object = body.as_object().unwrap_or(&empty);
    let core: Vec<&SchemaAttribute> = definition.core().attributes.iter().collect();
    check_members(object, &core)?;
    let required = definition
        .resource_type()
        .schema_extensions
        .iter()
        .map(|extension| extension.required);
    for (extension, required) in definition.extensions().iter().zip(required) {
        match object.get(&extension.id).and_then(Value::as_object) {
            Some(members) => {
                let attributes: Vec<&SchemaAttribute> = extension.attributes.iter().collect();
                check_members(members, &attributes)?;
            }
            None if required => {
                return Err(Error::InvalidValue(format!(
                    "the extension {} is required",
                    extension.id
                )));
            }
            None => {}
        }
    }
    Ok(())
}

fn check_members(
    object: &Map<String, Value>,
    attributes: &[&SchemaAttribute],
) -> Result<(), Error> {
    for attribute in attributes {
        let value = object.get(&attribute.name).filter(|value| has_value(value));
        match value {
            None if attribute.required && attribute.mutability != Mutability::ReadOnly => {
                return Err(Error::InvalidValue(format!(
                    "{} is required",
                    attribute.name
                )));
            }
            None => {}
            Some(value) => {
                let sub_attributes: Vec<&SchemaAttribute> =
                    attribute.sub_attributes.iter().collect();
                let values = match value {
                    Value::Array(values) => values.iter().collect(),
                    value => vec![value],
                };
                for value in values {
                    if let Value::Object(members) = value {
                        check_members(members, &sub_attributes)?;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

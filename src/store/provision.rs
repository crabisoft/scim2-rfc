use serde_json::{Map, Value};

use super::port::{ScimGroupStore, ScimUserStore};
use super::{prepare_group, prepare_user};
use crate::filter::has_value;
use crate::{
    Error, Group, Mutability, ResourceDefinition, ResourceId, SchemaAttribute, ScimUser,
    UserNameComparison,
};

/// Creates a group from the body of a request ([RFC 7644 §3.3]): prepares
/// the body with [`crate::prepare_group`], then stores it.
///
/// # Errors
///
/// Returns the error of [`crate::prepare_group`] or of the store.
///
/// [RFC 7644 §3.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.3
pub async fn create_group(
    store: &impl ScimGroupStore,
    body: &Value,
    definition: &ResourceDefinition,
) -> Result<Group, Error> {
    let group = prepare_group(body, definition)?;
    let group = store.create(group).await?;
    check_issued_id(group.id.as_ref())?;
    Ok(group)
}

/// Replaces the attributes of a group with the body of a request
/// ([RFC 7644 §3.5.1]), its members included. The body is prepared as
/// [`crate::prepare_group`] does.
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no group with this `id`:
/// a PUT never creates a group. Returns [`Error::Mutability`] when the body
/// changes an immutable value, and the error of [`crate::prepare_group`]
/// or of the store.
///
/// [RFC 7644 §3.5.1]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.1
pub async fn replace_group(
    store: &impl ScimGroupStore,
    id: &ResourceId,
    body: &Value,
    definition: &ResourceDefinition,
) -> Result<Group, Error> {
    let existing = get_group(store, id).await?;
    let group = prepare_group(body, definition)?;
    let group = keep_immutable(&existing, &group, definition)?;
    let group = store.replace(id, group).await?;
    check_issued_id(group.id.as_ref())?;
    Ok(group)
}

/// Deletes the group with this `id` ([RFC 7644 §3.6]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no group with this `id`,
/// or the error of the store.
///
/// [RFC 7644 §3.6]: https://www.rfc-editor.org/rfc/rfc7644#section-3.6
pub async fn delete_group(store: &impl ScimGroupStore, id: &ResourceId) -> Result<(), Error> {
    store.delete(id).await
}

/// Returns the group with this `id` ([RFC 7644 §3.4.1]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no group with this `id`,
/// or the error of the store.
///
/// [RFC 7644 §3.4.1]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.1
pub async fn get_group(store: &impl ScimGroupStore, id: &ResourceId) -> Result<Group, Error> {
    store
        .get(id)
        .await?
        .ok_or_else(|| Error::NotFound(id.as_str().to_owned()))
}

/// Creates a user from the body of a request ([RFC 7644 §3.3]): prepares the
/// body with [`crate::prepare_user`], then stores it.
///
/// # Errors
///
/// Returns the error of [`crate::prepare_user`] or of the store.
///
/// [RFC 7644 §3.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.3
pub async fn create_user(
    store: &impl ScimUserStore,
    body: &Value,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<ScimUser, Error> {
    let prepared = prepare_user(body, definition, comparison)?;
    let user = store.create(prepared).await?;
    check_issued_id(user.id.as_ref())?;
    Ok(user)
}

/// Returns the user with this `id` ([RFC 7644 §3.4.1]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`,
/// or the error of the store.
///
/// [RFC 7644 §3.4.1]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.1
pub async fn get_user(store: &impl ScimUserStore, id: &ResourceId) -> Result<ScimUser, Error> {
    store
        .get(id)
        .await?
        .ok_or_else(|| Error::NotFound(id.as_str().to_owned()))
}

/// Replaces the attributes of a user with the body of a request
/// ([RFC 7644 §3.5.1]). The body is prepared as [`crate::prepare_user`] does.
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`:
/// a PUT never creates a user. Returns the error of
/// [`crate::prepare_user`] or of the store.
///
/// [RFC 7644 §3.5.1]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.1
pub async fn replace_user(
    store: &impl ScimUserStore,
    id: &ResourceId,
    body: &Value,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<ScimUser, Error> {
    let existing = get_user(store, id).await?;
    let mut prepared = prepare_user(body, definition, comparison)?;
    // The JSON form of a user never holds its password (RFC 7643 §4.1.1).
    // A client cannot read the password, so a replacement that leaves it
    // out keeps it; a "null" clears it.
    let sent = body.as_object().is_some_and(|members| {
        members
            .keys()
            .any(|name| name.eq_ignore_ascii_case("password"))
    });
    let password = if sent {
        prepared.user.password.take()
    } else {
        existing.password.clone()
    };
    prepared.user = keep_immutable(&existing, &prepared.user, definition)?;
    prepared.user.password = password;
    let user = store.replace(id, prepared).await?;
    check_issued_id(user.id.as_ref())?;
    Ok(user)
}

/// Deletes the user with this `id` ([RFC 7644 §3.6]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`,
/// or the error of the store.
///
/// [RFC 7644 §3.6]: https://www.rfc-editor.org/rfc/rfc7644#section-3.6
pub async fn delete_user(store: &impl ScimUserStore, id: &ResourceId) -> Result<(), Error> {
    store.delete(id).await
}

// RFC 7644 §3.5.1: an immutable attribute that has a value keeps it. A
// replacement that leaves it out keeps the existing value; one that changes
// it is refused.
fn keep_immutable<T>(
    existing: &T,
    replacement: &T,
    definition: &ResourceDefinition,
) -> Result<T, Error>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let to_json = |resource: &T| {
        serde_json::to_value(resource).map_err(|error| Error::Backend(Box::new(error)))
    };
    let (existing, mut replacement) = (to_json(existing)?, to_json(replacement)?);
    if let (Value::Object(existing), Value::Object(replacement)) = (&existing, &mut replacement) {
        keep_immutable_members(existing, replacement, &definition.core().attributes)?;
        for extension in definition.extensions() {
            let Some(Value::Object(existing)) = existing.get(&extension.id) else {
                continue;
            };
            let replacement = replacement
                .entry(extension.id.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(replacement) = replacement {
                keep_immutable_members(existing, replacement, &extension.attributes)?;
            }
        }
    }
    serde_json::from_value(replacement).map_err(|error| Error::Backend(Box::new(error)))
}

fn keep_immutable_members(
    existing: &Map<String, Value>,
    replacement: &mut Map<String, Value>,
    attributes: &[SchemaAttribute],
) -> Result<(), Error> {
    for attribute in attributes {
        if attribute.mutability != Mutability::Immutable {
            keep_immutable_sub_attributes(existing, replacement, attribute)?;
            continue;
        }
        let Some(value) = existing
            .get(&attribute.name)
            .filter(|value| has_value(value))
        else {
            continue;
        };
        match replacement.get(&attribute.name) {
            None => {
                replacement.insert(attribute.name.clone(), value.clone());
            }
            Some(new) if new == value => {}
            Some(_) => {
                return Err(Error::Mutability(format!(
                    "{} is immutable and has a value",
                    attribute.name
                )));
            }
        }
    }
    Ok(())
}

// Applies the immutable rule to the sub-attributes of a complex attribute.
// The values of a multi-valued attribute pair up on their "value"
// sub-attribute: a new value has no existing sub-attribute to keep.
fn keep_immutable_sub_attributes(
    existing: &Map<String, Value>,
    replacement: &mut Map<String, Value>,
    attribute: &SchemaAttribute,
) -> Result<(), Error> {
    if attribute.sub_attributes.is_empty() {
        return Ok(());
    }
    match (
        existing.get(&attribute.name),
        replacement.get_mut(&attribute.name),
    ) {
        (Some(Value::Object(existing)), Some(Value::Object(replacement))) => {
            keep_immutable_members(existing, replacement, &attribute.sub_attributes)
        }
        (Some(Value::Array(existing)), Some(Value::Array(replacement))) => {
            for replacement in replacement.iter_mut().filter_map(Value::as_object_mut) {
                let Some(value) = replacement.get("value") else {
                    continue;
                };
                let paired = existing
                    .iter()
                    .filter_map(Value::as_object)
                    .find(|existing| existing.get("value") == Some(value));
                if let Some(existing) = paired {
                    keep_immutable_members(existing, replacement, &attribute.sub_attributes)?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// RFC 7643 §3.1: the string "bulkId" "MUST NOT be used within any unique
// identifier value". The store issues the id: an id with it is a fault of
// the service provider, not of the request.
fn check_issued_id(id: Option<&ResourceId>) -> Result<(), Error> {
    match id {
        Some(id) if id.as_str().contains("bulkId") => Err(Error::Backend(
            format!(
                "the store issued the id {:?}, which contains bulkId",
                id.as_str()
            )
            .into(),
        )),
        Some(_) => Ok(()),
        // RFC 7643 §3.1: "Each representation of the resource MUST include
        // a non-empty "id" value."
        None => Err(Error::Backend("the store issued no id".into())),
    }
}

#[cfg(test)]
mod tests;

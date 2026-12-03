use serde_json::{Map, Value};

use super::port::{ScimGroupStore, ScimUserStore};
use super::{ListQuery, Listed};
use super::{prepare_group, prepare_user};
use crate::filter::has_value;
use crate::{
    Error, Filter, Group, ListResponse, Mutability, NfcLowercase, PasswordChange, PatchOperation,
    PatchPath, PatchRequest, ResourceDefinition, ResourceId, Schema, SchemaAttribute, ScimUser,
    UserNameComparison,
};

/// Creates a group from the body of a request ([RFC 7644 §3.3]): prepares
/// the body with [`crate::prepare_group`], then stores it.
///
/// # Errors
///
/// Returns the error of [`crate::prepare_group`] or of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// use scim2_rfc::{Error, ResourceDefinition, create_group};
/// use serde_json::json;
///
/// // `Groups` is the group store of the application.
/// let groups = Groups::new();
/// let definition = ResourceDefinition::group();
///
/// let body = json!({"displayName": "Admins"});
/// let group = create_group(&groups, &body, &definition).await?;
/// assert_eq!(group.id.map(|id| id.as_str().to_owned()), Some("group-1".into()));
///
/// let body = json!({"members": []});
/// let error = create_group(&groups, &body, &definition).await.unwrap_err();
/// assert!(matches!(error, Error::InvalidValue(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, create_group};
/// # let groups = Groups::new();
/// # let definition = ResourceDefinition::group();
/// # let body = serde_json::json!({"displayName": "Admins"});
/// # let id = create_group(&groups, &body, &definition).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, ResourceId, replace_group};
/// use serde_json::json;
///
/// // `groups` is the group store of the application. It holds the group
/// // "Admins", with the id `id`. `definition` is
/// // `ResourceDefinition::group()`.
/// let body = json!({"displayName": "Administrators"});
/// let group = replace_group(&groups, &id, &body, &definition).await?;
/// assert_eq!(serde_json::to_value(&group)?["displayName"], "Administrators");
///
/// let unknown = ResourceId::parse("group-99")?;
/// let error = replace_group(&groups, &unknown, &body, &definition).await.unwrap_err();
/// assert!(matches!(error, Error::NotFound(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, create_group};
/// # let groups = Groups::new();
/// # let definition = ResourceDefinition::group();
/// # let body = serde_json::json!({"displayName": "Admins"});
/// # let id = create_group(&groups, &body, &definition).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, delete_group, get_group};
///
/// // `groups` is the group store of the application. It holds the group
/// // "Admins", with the id `id`. `definition` is
/// // `ResourceDefinition::group()`.
/// delete_group(&groups, &id).await?;
/// assert!(matches!(get_group(&groups, &id).await, Err(Error::NotFound(_))));
/// assert!(matches!(delete_group(&groups, &id).await, Err(Error::NotFound(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
///
/// [RFC 7644 §3.6]: https://www.rfc-editor.org/rfc/rfc7644#section-3.6
pub async fn delete_group(store: &impl ScimGroupStore, id: &ResourceId) -> Result<(), Error> {
    store.delete(id).await
}

/// Changes a group with the operations of a PATCH request
/// ([RFC 7644 §3.5.2]): applies them to the stored group, prepares the
/// result as [`crate::prepare_group`] does, then replaces the group.
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no group with this `id`,
/// the error of [`PatchRequest::apply`] or of [`crate::prepare_group`], or
/// the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, create_group};
/// # let groups = Groups::new();
/// # let definition = ResourceDefinition::group();
/// # let body = serde_json::json!({"displayName": "Admins"});
/// # let id = create_group(&groups, &body, &definition).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, PatchRequest, patch_group};
/// use serde_json::json;
///
/// // `groups` is the group store of the application. It holds the group
/// // "Admins", with the id `id`. `definition` is
/// // `ResourceDefinition::group()`.
/// let patch = PatchRequest::try_from(json!({
///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
///     "Operations": [{"op": "add", "path": "members", "value": [{"value": "user-1"}]}]
/// }))?;
/// let group = patch_group(&groups, &id, &patch, &definition).await?;
/// assert_eq!(serde_json::to_value(&group)?["members"][0]["value"], "user-1");
///
/// let patch = PatchRequest::try_from(json!({
///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
///     "Operations": [{"op": "remove", "path": "displayName"}]
/// }))?;
/// let error = patch_group(&groups, &id, &patch, &definition).await.unwrap_err();
/// assert!(matches!(error, Error::Mutability(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
///
/// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
pub async fn patch_group(
    store: &impl ScimGroupStore,
    id: &ResourceId,
    request: &PatchRequest,
    definition: &ResourceDefinition,
) -> Result<Group, Error> {
    let existing = get_group(store, id).await?;
    let resource =
        serde_json::to_value(&existing).map_err(|error| Error::Backend(Box::new(error)))?;
    let patched = request.apply(&resource, definition.core(), definition.extensions())?;
    let group = prepare_group(&patched, definition)?;
    let group = store.replace(id, group).await?;
    check_issued_id(group.id.as_ref())?;
    Ok(group)
}

/// Lists the groups for a query ([RFC 7644 §3.4.2]): applies what the
/// store leaves of the query, then gives the page of the query.
///
/// # Errors
///
/// Returns the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// use scim2_rfc::{ListQuery, PageQuery, PageSizes, ResourceDefinition};
/// use scim2_rfc::{UsernameCaseMapped, create_group, list_groups};
/// use serde_json::json;
///
/// // `Groups` is the group store of the application.
/// let groups = Groups::new();
/// let definition = ResourceDefinition::group();
/// for name in ["Admins", "Sales"] {
///     create_group(&groups, &json!({"displayName": name}), &definition).await?;
/// }
///
/// let page = PageQuery::new(None, None, PageSizes::new(100, 1000));
/// let filter = r#"displayName sw "adm""#;
/// let query = ListQuery::new(Some(filter), None, None, page, &definition, &UsernameCaseMapped)?;
/// let response = list_groups(&groups, &query, &definition).await?;
///
/// let response = serde_json::to_value(&response)?;
/// assert_eq!(response["totalResults"], 1);
/// assert_eq!(response["Resources"][0]["displayName"], "Admins");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
///
/// [RFC 7644 §3.4.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2
pub async fn list_groups(
    store: &impl ScimGroupStore,
    query: &ListQuery,
    definition: &ResourceDefinition,
) -> Result<ListResponse<Value>, Error> {
    let listed = store.list(query).await?;
    // A group has no user name: no comparison key applies.
    page_of(listed, query, definition, &NfcLowercase, |filter, group| {
        filter.matches(group, definition.core(), definition.extensions())
    })
}

/// Returns the group with this `id` ([RFC 7644 §3.4.1]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no group with this `id`,
/// or the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, create_group};
/// # let groups = Groups::new();
/// # let definition = ResourceDefinition::group();
/// # let body = serde_json::json!({"displayName": "Admins"});
/// # let id = create_group(&groups, &body, &definition).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, ResourceId, get_group};
///
/// // `groups` is the group store of the application. It holds the group
/// // "Admins", with the id `id`. `definition` is
/// // `ResourceDefinition::group()`.
/// let group = get_group(&groups, &id).await?;
/// assert_eq!(serde_json::to_value(&group)?["displayName"], "Admins");
///
/// let unknown = ResourceId::parse("group-99")?;
/// let error = get_group(&groups, &unknown).await.unwrap_err();
/// assert!(matches!(error, Error::NotFound(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// use scim2_rfc::{Error, ResourceDefinition, UsernameCaseMapped, create_user};
/// use serde_json::json;
///
/// // `Users` is the user store of the application.
/// let users = Users::new();
/// let definition = ResourceDefinition::user();
///
/// let body = json!({"userName": "bjensen", "password": "t1meMa$heen"});
/// let user = create_user(&users, &body, &definition, &UsernameCaseMapped).await?;
/// assert_eq!(user.id.map(|id| id.as_str().to_owned()), Some("user-1".into()));
/// assert!(user.password.is_none());
///
/// let body = json!({"userName": "BJensen"});
/// let error = create_user(&users, &body, &definition, &UsernameCaseMapped).await.unwrap_err();
/// assert!(matches!(error, Error::UniquenessConflict(_)));
/// # Ok::<(), Error>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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

/// Lists the users for a query ([RFC 7644 §3.4.2]): applies what the store
/// leaves of the query, then gives the page of the query.
///
/// # Errors
///
/// Returns the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// use scim2_rfc::{ListQuery, PageQuery, PageSizes, ResourceDefinition};
/// use scim2_rfc::{UsernameCaseMapped, create_user, list_users};
/// use serde_json::json;
///
/// // `Users` is the user store of the application.
/// let users = Users::new();
/// let definition = ResourceDefinition::user();
/// for user_name in ["bjensen", "jsmith"] {
///     let body = json!({"userName": user_name});
///     create_user(&users, &body, &definition, &UsernameCaseMapped).await?;
/// }
///
/// let page = PageQuery::new(None, None, PageSizes::new(100, 1000));
/// let filter = r#"userName eq "BJENSEN""#;
/// let query = ListQuery::new(Some(filter), None, None, page, &definition, &UsernameCaseMapped)?;
/// let response = list_users(&users, &query, &definition, &UsernameCaseMapped).await?;
///
/// let response = serde_json::to_value(&response)?;
/// assert_eq!(response["totalResults"], 1);
/// assert_eq!(response["Resources"][0]["userName"], "bjensen");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
///
/// [RFC 7644 §3.4.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2
pub async fn list_users(
    store: &impl ScimUserStore,
    query: &ListQuery,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<ListResponse<Value>, Error> {
    if query.matches_nothing() {
        let start_index = query.page().start_index();
        return Ok(ListResponse::new(0, start_index, Vec::new()));
    }
    let listed = store.list(query).await?;
    page_of(listed, query, definition, comparison, |filter, user| {
        filter.matches_with(user, definition.core(), definition.extensions(), comparison)
    })
}

// Applies to the resources of a store what it leaves of the query, and
// returns the page of the query.
fn page_of<T: serde::Serialize>(
    listed: Listed<T>,
    query: &ListQuery,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
    matches: impl Fn(&Filter, &Value) -> bool,
) -> Result<ListResponse<Value>, Error> {
    let to_json = |resources: Vec<T>| {
        resources
            .iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| Error::Backend(Box::new(error)))
    };
    let start_index = query.page().start_index();
    let mut resources = match listed {
        Listed::All(resources) => {
            let mut resources = to_json(resources)?;
            if let Some(filter) = query.filter() {
                resources.retain(|resource| matches(filter, resource));
            }
            resources
        }
        Listed::Filtered(resources) => to_json(resources)?,
        Listed::Page {
            resources,
            total_results,
        } => {
            let count = resources.len() as u64;
            if count > query.page().count() || total_results < count {
                return Err(Error::Backend(
                    format!(
                        "the store gave a page of {count} resources out of {total_results}, \
                        for a page of at most {}",
                        query.page().count()
                    )
                    .into(),
                ));
            }
            return Ok(ListResponse::new(
                total_results,
                start_index,
                to_json(resources)?,
            ));
        }
    };
    if let Some(sort) = query.sort() {
        sort.apply(
            &mut resources,
            definition.core(),
            definition.extensions(),
            comparison,
        );
    }
    let total_results = resources.len() as u64;
    let page = resources
        .into_iter()
        .skip(usize::try_from(query.page().zero_based_offset()).unwrap_or(usize::MAX))
        .take(usize::try_from(query.page().count()).unwrap_or(usize::MAX))
        .collect();
    Ok(ListResponse::new(total_results, start_index, page))
}

/// Returns the user with this `id` ([RFC 7644 §3.4.1]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`,
/// or the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, UsernameCaseMapped, create_user};
/// # let users = Users::new();
/// # let definition = ResourceDefinition::user();
/// # let body = serde_json::json!({"userName": "bjensen", "displayName": "Babs"});
/// # let id = create_user(&users, &body, &definition, &UsernameCaseMapped).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, ResourceId, get_user};
///
/// // `users` is the user store of the application. It holds the user
/// // "bjensen", with the display name "Babs" and the id `id`. `definition`
/// // is `ResourceDefinition::user()`.
/// let user = get_user(&users, &id).await?;
/// assert_eq!(serde_json::to_value(&user)?["userName"], "bjensen");
///
/// let unknown = ResourceId::parse("user-99")?;
/// let error = get_user(&users, &unknown).await.unwrap_err();
/// assert!(matches!(error, Error::NotFound(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, UsernameCaseMapped, create_user};
/// # let users = Users::new();
/// # let definition = ResourceDefinition::user();
/// # let body = serde_json::json!({"userName": "bjensen", "displayName": "Babs"});
/// # let id = create_user(&users, &body, &definition, &UsernameCaseMapped).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, ResourceId, replace_user};
/// use serde_json::json;
///
/// // `users` is the user store of the application. It holds the user
/// // "bjensen", with the display name "Babs" and the id `id`. `definition`
/// // is `ResourceDefinition::user()`.
/// let body = json!({"userName": "bjensen", "title": "Manager"});
/// let user = replace_user(&users, &id, &body, &definition, &UsernameCaseMapped).await?;
/// let user = serde_json::to_value(&user)?;
/// assert_eq!(user["title"], "Manager");
/// assert!(user.get("displayName").is_none());
///
/// let unknown = ResourceId::parse("user-99")?;
/// let error = replace_user(&users, &unknown, &body, &definition, &UsernameCaseMapped).await.unwrap_err();
/// assert!(matches!(error, Error::NotFound(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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
    prepared.user = keep_immutable(&existing, &prepared.user, definition)?;
    let user = store.replace(id, prepared).await?;
    check_issued_id(user.id.as_ref())?;
    Ok(user)
}

/// Changes a user with the operations of a PATCH request ([RFC 7644 §3.5.2]):
/// applies them to the stored user, prepares the result as
/// [`crate::prepare_user`] does, then replaces the user.
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`,
/// the error of [`PatchRequest::apply`] or of [`crate::prepare_user`], or
/// the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, UsernameCaseMapped, create_user};
/// # let users = Users::new();
/// # let definition = ResourceDefinition::user();
/// # let body = serde_json::json!({"userName": "bjensen", "displayName": "Babs"});
/// # let id = create_user(&users, &body, &definition, &UsernameCaseMapped).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, PatchRequest, patch_user};
/// use serde_json::json;
///
/// // `users` is the user store of the application. It holds the user
/// // "bjensen", with the display name "Babs" and the id `id`. `definition`
/// // is `ResourceDefinition::user()`.
/// let patch = PatchRequest::try_from(json!({
///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
///     "Operations": [{"op": "replace", "path": "displayName", "value": "Barbara"}]
/// }))?;
/// let user = patch_user(&users, &id, &patch, &definition, &UsernameCaseMapped).await?;
/// assert_eq!(serde_json::to_value(&user)?["displayName"], "Barbara");
///
/// let patch = PatchRequest::try_from(json!({
///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
///     "Operations": [{"op": "remove", "path": "userName"}]
/// }))?;
/// let error = patch_user(&users, &id, &patch, &definition, &UsernameCaseMapped).await.unwrap_err();
/// assert!(matches!(error, Error::Mutability(_)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
///
/// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
pub async fn patch_user(
    store: &impl ScimUserStore,
    id: &ResourceId,
    request: &PatchRequest,
    definition: &ResourceDefinition,
    comparison: &impl UserNameComparison,
) -> Result<ScimUser, Error> {
    let existing = get_user(store, id).await?;
    // The JSON form of a user never holds its password (RFC 7643 §4.1.1).
    let resource =
        serde_json::to_value(&existing).map_err(|error| Error::Backend(Box::new(error)))?;
    let patched = request.apply(&resource, definition.core(), definition.extensions())?;
    let mut prepared = prepare_user(&patched, definition, comparison)?;
    // A remove leaves no "password" in the result: prepare_user reads that
    // as a password left as it is.
    let targets_password = request
        .operations
        .iter()
        .any(|operation| targets_the_password(operation, definition.core()));
    if targets_password && matches!(prepared.password, PasswordChange::Unchanged) {
        prepared.password = PasswordChange::Removed;
    }
    let user = store.replace(id, prepared).await?;
    check_issued_id(user.id.as_ref())?;
    Ok(user)
}

fn targets_the_password(operation: &PatchOperation, core: &Schema) -> bool {
    let Some(PatchPath::Attribute(path)) = &operation.path else {
        return false;
    };
    path.sub_attribute().is_none()
        && path.name().eq_ignore_ascii_case("password")
        && path
            .uri()
            .is_none_or(|uri| uri.eq_ignore_ascii_case(&core.id))
}

/// Deletes the user with this `id` ([RFC 7644 §3.6]).
///
/// # Errors
///
/// Returns [`Error::NotFound`] when the store has no user with this `id`,
/// or the error of the store.
///
/// # Examples
///
/// ```
/// # include!("doctest_stores.rs");
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// # use scim2_rfc::{ResourceDefinition, UsernameCaseMapped, create_user};
/// # let users = Users::new();
/// # let definition = ResourceDefinition::user();
/// # let body = serde_json::json!({"userName": "bjensen", "displayName": "Babs"});
/// # let id = create_user(&users, &body, &definition, &UsernameCaseMapped).await?.id.ok_or("no id")?;
/// use scim2_rfc::{Error, delete_user, get_user};
///
/// // `users` is the user store of the application. It holds the user
/// // "bjensen", with the display name "Babs" and the id `id`. `definition`
/// // is `ResourceDefinition::user()`.
/// delete_user(&users, &id).await?;
/// assert!(matches!(get_user(&users, &id).await, Err(Error::NotFound(_))));
/// assert!(matches!(delete_user(&users, &id).await, Err(Error::NotFound(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok(())
/// # }
/// ```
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

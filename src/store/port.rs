use std::future::Future;

use super::{ListQuery, Listed, PreparedUser};
use crate::{Error, Group, ResourceId, ScimUser};

/// The storage of the users, which the application implements.
///
/// The store keeps the users, issues their `id`, and keeps the comparison
/// key of each user name unique. The SCIM rules apply before the store:
/// [`crate::create_user`] and the other functions of the crate call it.
pub trait ScimUserStore: Sync {
    /// Returns the user with this `id`, or `None` when there is none.
    ///
    /// The user has no password: a service provider never returns it, in
    /// any form ([RFC 7643 §4.1.1]). The crate never reads it.
    ///
    /// [RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the storage fails.
    fn get(&self, id: &ResourceId) -> impl Future<Output = Result<Option<ScimUser>, Error>> + Send;

    /// Returns the users for a query. A store that applies nothing of the
    /// query returns [`Listed::All`]; [`crate::list_users`] then filters,
    /// sorts and pages them.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the storage fails.
    fn list(
        &self,
        query: &ListQuery,
    ) -> impl Future<Output = Result<Listed<ScimUser>, Error>> + Send;

    /// Stores a new user, issues its `id` and returns the stored user. The
    /// store keeps the password that [`PreparedUser::password`] sets.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UniquenessConflict`] when another user has the same
    /// user name key, and [`Error::Backend`] when the storage fails.
    fn create(&self, user: PreparedUser) -> impl Future<Output = Result<ScimUser, Error>> + Send;

    /// Replaces the attributes of the user with this `id` that a client can
    /// write, and returns the stored user. The attributes that the service
    /// provider manages, such as `id` and `meta`, stay. The password changes
    /// as [`PreparedUser::password`] says.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when the store has no user with this `id`,
    /// [`Error::UniquenessConflict`] when another user has the same user name
    /// key, and [`Error::Backend`] when the storage fails.
    fn replace(
        &self,
        id: &ResourceId,
        user: PreparedUser,
    ) -> impl Future<Output = Result<ScimUser, Error>> + Send;

    /// Deletes the user with this `id`. A deleted user no longer counts for
    /// the uniqueness of the user names ([RFC 7644 §3.6]).
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when the store has no user with this `id`,
    /// and [`Error::Backend`] when the storage fails.
    ///
    /// [RFC 7644 §3.6]: https://www.rfc-editor.org/rfc/rfc7644#section-3.6
    fn delete(&self, id: &ResourceId) -> impl Future<Output = Result<(), Error>> + Send;
}

/// The storage of the groups, which the application implements.
///
/// The store keeps the groups and issues their `id`. The SCIM rules apply
/// before the store: [`crate::create_group`] and the other functions of the
/// crate call it.
pub trait ScimGroupStore: Sync {
    /// Returns the group with this `id`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the storage fails.
    fn get(&self, id: &ResourceId) -> impl Future<Output = Result<Option<Group>, Error>> + Send;

    /// Returns the groups for a query. A store that applies nothing of the
    /// query returns [`Listed::All`]; [`crate::list_groups`] then filters,
    /// sorts and pages them.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the storage fails.
    fn list(&self, query: &ListQuery) -> impl Future<Output = Result<Listed<Group>, Error>> + Send;

    /// Stores a new group, issues its `id` and returns the stored group.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Backend`] when the storage fails.
    fn create(&self, group: Group) -> impl Future<Output = Result<Group, Error>> + Send;

    /// Replaces the attributes of the group with this `id` that a client can
    /// write, and returns the stored group. The attributes that the service
    /// provider manages, such as `id` and `meta`, stay.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when the store has no group with this
    /// `id`, and [`Error::Backend`] when the storage fails.
    fn replace(
        &self,
        id: &ResourceId,
        group: Group,
    ) -> impl Future<Output = Result<Group, Error>> + Send;

    /// Deletes the group with this `id`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when the store has no group with this
    /// `id`, and [`Error::Backend`] when the storage fails.
    fn delete(&self, id: &ResourceId) -> impl Future<Output = Result<(), Error>> + Send;
}

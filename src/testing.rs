//! Test doubles of the store and a minimal executor.

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use crate::store::{ListQuery, Listed, ScimGroupStore, ScimUserStore};
use crate::{Error, Group, PreparedUser, ResourceId, ScimUser, UserNameKey};

/// Runs a future that completes at its first poll, as the futures of the
/// in-memory stores do.
pub(crate) fn block_on<F: Future>(future: F) -> Result<F::Output, Error> {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => Ok(output),
        Poll::Pending => Err(Error::Backend("the future is pending".into())),
    }
}

/// A store of users in memory.
#[derive(Default)]
pub(crate) struct MemUsers {
    users: Mutex<Vec<(ScimUser, UserNameKey)>>,
    // RFC 7643 §3.1: an id is "non-reassignable", so the count of issued ids
    // never goes down.
    issued: AtomicUsize,
}

impl MemUsers {
    fn locked(&self) -> Result<std::sync::MutexGuard<'_, Vec<(ScimUser, UserNameKey)>>, Error> {
        self.users
            .lock()
            .map_err(|_| Error::Backend("the store is poisoned".into()))
    }
}

impl ScimUserStore for MemUsers {
    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self.locked()?;
        Ok(Listed::All(
            users.iter().map(|(user, _)| user.clone()).collect(),
        ))
    }

    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self.locked()?;
        Ok(users
            .iter()
            .find(|(user, _)| user.id.as_ref() == Some(id))
            .map(|(user, _)| user.clone()))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.locked()?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut user = prepared.user;
        let issued = self.issued.fetch_add(1, Ordering::Relaxed) + 1;
        user.id = Some(ResourceId::parse(&format!("user-{issued}"))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.locked()?;
        let taken = users
            .iter()
            .any(|(user, key)| user.id.as_ref() != Some(id) && *key == prepared.user_name_key);
        if taken {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let Some((stored, key)) = users
            .iter_mut()
            .find(|(user, _)| user.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        let mut user = prepared.user;
        user.id = stored.id.take();
        user.meta = stored.meta.take();
        user.groups = std::mem::take(&mut stored.groups);
        *stored = user.clone();
        *key = prepared.user_name_key;
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self.locked()?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

/// A store of users that issues the same `id`, or no `id`, to each user it
/// creates.
pub(crate) struct FixedIdUsers(pub(crate) Option<&'static str>);

impl ScimUserStore for FixedIdUsers {
    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        Ok(Listed::All(Vec::new()))
    }

    async fn get(&self, _: &ResourceId) -> Result<Option<ScimUser>, Error> {
        Ok(None)
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut user = prepared.user;
        user.id = self.0.map(ResourceId::parse).transpose()?;
        Ok(user)
    }

    async fn replace(&self, _: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        self.create(prepared).await
    }

    async fn delete(&self, _: &ResourceId) -> Result<(), Error> {
        Ok(())
    }
}

/// A store of groups in memory.
#[derive(Default)]
pub(crate) struct MemGroups {
    groups: Mutex<Vec<Group>>,
    issued: AtomicUsize,
}

impl MemGroups {
    fn locked(&self) -> Result<std::sync::MutexGuard<'_, Vec<Group>>, Error> {
        self.groups
            .lock()
            .map_err(|_| Error::Backend("the store is poisoned".into()))
    }
}

impl ScimGroupStore for MemGroups {
    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        Ok(Listed::All(self.locked()?.clone()))
    }

    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let groups = self.locked()?;
        Ok(groups
            .iter()
            .find(|group| group.id.as_ref() == Some(id))
            .cloned())
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.locked()?;
        let issued = self.issued.fetch_add(1, Ordering::Relaxed) + 1;
        group.id = Some(ResourceId::parse(&format!("group-{issued}"))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.locked()?;
        let Some(stored) = groups
            .iter_mut()
            .find(|group| group.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        group.id = stored.id.take();
        group.meta = stored.meta.take();
        *stored = group.clone();
        Ok(group)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut groups = self.locked()?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

/// A store of users that gives the same answer to each list query.
pub(crate) struct FixedListUsers(pub(crate) Listed<ScimUser>);

impl ScimUserStore for FixedListUsers {
    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        Ok(self.0.clone())
    }

    async fn get(&self, _: &ResourceId) -> Result<Option<ScimUser>, Error> {
        Ok(None)
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        Ok(prepared.user)
    }

    async fn replace(&self, _: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        Ok(prepared.user)
    }

    async fn delete(&self, _: &ResourceId) -> Result<(), Error> {
        Ok(())
    }
}

//! Test doubles of the store and a minimal executor.

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use crate::store::{ListQuery, Listed, ScimGroupStore, ScimUserStore};
use crate::{
    Error, Group, Password, PasswordChange, PreparedUser, ResourceId, ScimUser, UserNameKey,
};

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

/// A user in [`MemUsers`], with the comparison key of its user name and its
/// password, which `get` never returns.
struct MemUser {
    user: ScimUser,
    key: UserNameKey,
    password: Option<Password>,
}

/// A store of users in memory.
#[derive(Default)]
pub(crate) struct MemUsers {
    users: Mutex<Vec<MemUser>>,
    // RFC 7643 §3.1: an id is "non-reassignable", so the count of issued ids
    // never goes down.
    issued: AtomicUsize,
}

impl MemUsers {
    fn locked(&self) -> Result<std::sync::MutexGuard<'_, Vec<MemUser>>, Error> {
        self.users
            .lock()
            .map_err(|_| Error::Backend("the store is poisoned".into()))
    }

    /// Returns the password of the user with this `id`, in cleartext.
    pub(crate) fn password_of(&self, id: &ResourceId) -> Result<Option<String>, Error> {
        Ok(self
            .locked()?
            .iter()
            .find(|stored| stored.user.id.as_ref() == Some(id))
            .and_then(|stored| stored.password.as_ref())
            .map(|password| password.expose().to_owned()))
    }
}

impl ScimUserStore for MemUsers {
    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self.locked()?;
        Ok(Listed::All(
            users.iter().map(|stored| stored.user.clone()).collect(),
        ))
    }

    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self.locked()?;
        Ok(users
            .iter()
            .find(|stored| stored.user.id.as_ref() == Some(id))
            .map(|stored| stored.user.clone()))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.locked()?;
        if users
            .iter()
            .any(|stored| stored.key == prepared.user_name_key)
        {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut user = prepared.user;
        let issued = self.issued.fetch_add(1, Ordering::Relaxed) + 1;
        user.id = Some(ResourceId::parse(&format!("user-{issued}"))?);
        let password = match prepared.password {
            PasswordChange::Set(password) => Some(password),
            PasswordChange::Unchanged | PasswordChange::Removed => None,
        };
        users.push(MemUser {
            user: user.clone(),
            key: prepared.user_name_key,
            password,
        });
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.locked()?;
        let taken = users.iter().any(|stored| {
            stored.user.id.as_ref() != Some(id) && stored.key == prepared.user_name_key
        });
        if taken {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let Some(stored) = users
            .iter_mut()
            .find(|stored| stored.user.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        let mut user = prepared.user;
        user.id = stored.user.id.take();
        user.meta = stored.user.meta.take();
        user.groups = std::mem::take(&mut stored.user.groups);
        stored.user = user.clone();
        stored.key = prepared.user_name_key;
        match prepared.password {
            PasswordChange::Unchanged => {}
            PasswordChange::Set(password) => stored.password = Some(password),
            PasswordChange::Removed => stored.password = None,
        }
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self.locked()?;
        let before = users.len();
        users.retain(|stored| stored.user.id.as_ref() != Some(id));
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

/// A store of one user, whose `get` gives the user with a password, as a
/// store that keeps a hash could do. It keeps each user that `replace` gets.
pub(crate) struct RecordingUsers {
    user: ScimUser,
    replaced: Mutex<Vec<PreparedUser>>,
}

impl RecordingUsers {
    pub(crate) const ID: &str = "user-1";

    pub(crate) fn with_password(password: &str) -> Result<Self, Error> {
        let mut user = ScimUser::new(crate::UserName::parse("bjensen")?);
        user.id = Some(ResourceId::parse(Self::ID)?);
        user.password = Some(Password::new(password));
        Ok(Self {
            user,
            replaced: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn replaced(&self) -> Result<Vec<PreparedUser>, Error> {
        self.replaced
            .lock()
            .map(|replaced| replaced.clone())
            .map_err(|_| Error::Backend("the store is poisoned".into()))
    }
}

impl ScimUserStore for RecordingUsers {
    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        Ok(Listed::All(vec![self.user.clone()]))
    }

    async fn get(&self, _: &ResourceId) -> Result<Option<ScimUser>, Error> {
        Ok(Some(self.user.clone()))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        Ok(prepared.user)
    }

    async fn replace(&self, _: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut user = prepared.user.clone();
        user.id.clone_from(&self.user.id);
        self.replaced
            .lock()
            .map_err(|_| Error::Backend("the store is poisoned".into()))?
            .push(prepared);
        Ok(user)
    }

    async fn delete(&self, _: &ResourceId) -> Result<(), Error> {
        Ok(())
    }
}

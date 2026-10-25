//! Stores in memory, written with the public API only, as an application
//! writes them.

use std::sync::{Arc, Mutex};

use scim2_rfc::{
    Error, Group, ListQuery, Listed, PreparedUser, ResourceId, ScimGroupStore, ScimUser,
    ScimUserStore, UserNameKey,
};

#[derive(Default, Clone)]
pub(crate) struct Users(Arc<Mutex<Vec<(ScimUser, UserNameKey)>>>);

impl ScimUserStore for Users {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(users
            .iter()
            .find(|(user, _)| user.id.as_ref() == Some(id))
            .map(|(user, _)| user.clone()))
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(Listed::All(
            users.iter().map(|(user, _)| user.clone()).collect(),
        ))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut user = prepared.user;
        user.id = Some(ResourceId::parse(&format!("user-{}", users.len() + 1))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let Some((stored, key)) = users
            .iter_mut()
            .find(|(user, _)| user.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        let mut user = prepared.user;
        user.id = stored.id.take();
        *stored = user.clone();
        *key = prepared.user_name_key;
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

#[derive(Default, Clone)]
pub(crate) struct Groups(Arc<Mutex<Vec<Group>>>);

impl ScimGroupStore for Groups {
    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(groups
            .iter()
            .find(|group| group.id.as_ref() == Some(id))
            .cloned())
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        let groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(Listed::All(groups.clone()))
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        group.id = Some(ResourceId::parse(&format!("group-{}", groups.len() + 1))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let Some(stored) = groups
            .iter_mut()
            .find(|group| group.id.as_ref() == Some(id))
        else {
            return Err(Error::NotFound(id.as_str().to_owned()));
        };
        group.id = stored.id.take();
        *stored = group.clone();
        Ok(group)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

/// A store of users whose storage fails at each call.
#[derive(Default, Clone)]
pub(crate) struct FailingUsers;

impl ScimUserStore for FailingUsers {
    async fn get(&self, _: &ResourceId) -> Result<Option<ScimUser>, Error> {
        Err(Error::Backend("the database at 10.0.0.7 is down".into()))
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        Err(Error::Backend("the database at 10.0.0.7 is down".into()))
    }

    async fn create(&self, _: PreparedUser) -> Result<ScimUser, Error> {
        Err(Error::Backend("the database at 10.0.0.7 is down".into()))
    }

    async fn replace(&self, _: &ResourceId, _: PreparedUser) -> Result<ScimUser, Error> {
        Err(Error::Backend("the database at 10.0.0.7 is down".into()))
    }

    async fn delete(&self, _: &ResourceId) -> Result<(), Error> {
        Err(Error::Backend("the database at 10.0.0.7 is down".into()))
    }
}

/// A store of users that issues ids with a space, which a URL encodes.
#[derive(Default, Clone)]
pub(crate) struct SpacedIdUsers(Arc<Mutex<Vec<ScimUser>>>);

impl ScimUserStore for SpacedIdUsers {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(users
            .iter()
            .find(|user| user.id.as_ref() == Some(id))
            .cloned())
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        Ok(Listed::All(users.clone()))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self
            .0
            .lock()
            .map_err(|_| Error::Backend("poisoned".into()))?;
        let mut user = prepared.user;
        user.id = Some(ResourceId::parse(&format!("user {}", users.len() + 1))?);
        users.push(user.clone());
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, _: PreparedUser) -> Result<ScimUser, Error> {
        Err(Error::NotFound(id.as_str().to_owned()))
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        Err(Error::NotFound(id.as_str().to_owned()))
    }
}

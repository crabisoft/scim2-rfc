//! Stores in memory, for the example servers.

use std::sync::{Arc, Mutex};

use scim2_rfc::{
    Error, Group, ListQuery, Listed, PreparedUser, ResourceId, ScimGroupStore, ScimService,
    ScimUser, ScimUserStore, UserNameKey,
};

use crate::server::service_provider_config;

/// Returns a service on stores in memory.
pub(crate) fn memory_service(base_url: &str) -> ScimService<MemoryUsers, MemoryGroups> {
    ScimService::new(MemoryUsers::default(), MemoryGroups::default(), base_url)
        .service_provider_config(service_provider_config())
}

/// The users, with the comparison key of each user name, which stays
/// unique. A clone shares the users of the original.
///
/// The store ignores the passwords, as RFC 7644 §3.3 lets a service
/// provider ignore what a client sends: the examples have no use for them.
#[derive(Default, Clone)]
pub(crate) struct MemoryUsers {
    users: Arc<Mutex<Vec<(ScimUser, UserNameKey)>>>,
    issued: Arc<Mutex<u64>>,
}

fn poisoned<T>(_: T) -> Error {
    Error::Backend("a lock of the store is poisoned".into())
}

impl ScimUserStore for MemoryUsers {
    async fn get(&self, id: &ResourceId) -> Result<Option<ScimUser>, Error> {
        let users = self.users.lock().map_err(poisoned)?;
        Ok(users
            .iter()
            .find(|(user, _)| user.id.as_ref() == Some(id))
            .map(|(user, _)| user.clone()))
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<ScimUser>, Error> {
        let users = self.users.lock().map_err(poisoned)?;
        Ok(Listed::All(
            users.iter().map(|(user, _)| user.clone()).collect(),
        ))
    }

    async fn create(&self, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(Error::UniquenessConflict("userName".into()));
        }
        let mut issued = self.issued.lock().map_err(poisoned)?;
        *issued += 1;
        let mut user = prepared.user;
        user.id = Some(ResourceId::parse(&format!("user-{issued}"))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &ResourceId, prepared: PreparedUser) -> Result<ScimUser, Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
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
        user.groups = std::mem::take(&mut stored.groups);
        *stored = user.clone();
        *key = prepared.user_name_key;
        Ok(user)
    }

    async fn delete(&self, id: &ResourceId) -> Result<(), Error> {
        let mut users = self.users.lock().map_err(poisoned)?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

/// The groups.
#[derive(Default, Clone)]
pub(crate) struct MemoryGroups {
    groups: Arc<Mutex<Vec<Group>>>,
    issued: Arc<Mutex<u64>>,
}

impl ScimGroupStore for MemoryGroups {
    async fn get(&self, id: &ResourceId) -> Result<Option<Group>, Error> {
        let groups = self.groups.lock().map_err(poisoned)?;
        Ok(groups
            .iter()
            .find(|group| group.id.as_ref() == Some(id))
            .cloned())
    }

    async fn list(&self, _: &ListQuery) -> Result<Listed<Group>, Error> {
        let groups = self.groups.lock().map_err(poisoned)?;
        Ok(Listed::All(groups.clone()))
    }

    async fn create(&self, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.groups.lock().map_err(poisoned)?;
        let mut issued = self.issued.lock().map_err(poisoned)?;
        *issued += 1;
        group.id = Some(ResourceId::parse(&format!("group-{issued}"))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &ResourceId, mut group: Group) -> Result<Group, Error> {
        let mut groups = self.groups.lock().map_err(poisoned)?;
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
        let mut groups = self.groups.lock().map_err(poisoned)?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(Error::NotFound(id.as_str().to_owned()));
        }
        Ok(())
    }
}

// Stores in memory for the examples of the store functions. The examples
// include this file in their hidden lines; it is not a module of the crate.
// It keeps the rules of the store traits in their simplest form: it issues
// the ids, keeps the user name keys unique and never returns a password.

struct Users {
    users: std::sync::Mutex<Vec<(scim2_rfc::ScimUser, scim2_rfc::UserNameKey)>>,
}

impl Users {
    fn new() -> Self {
        Self { users: std::sync::Mutex::new(Vec::new()) }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Vec<(scim2_rfc::ScimUser, scim2_rfc::UserNameKey)>>, scim2_rfc::Error> {
        self.users.lock().map_err(|_| scim2_rfc::Error::Backend("poisoned lock".into()))
    }
}

impl scim2_rfc::ScimUserStore for Users {
    async fn get(&self, id: &scim2_rfc::ResourceId) -> Result<Option<scim2_rfc::ScimUser>, scim2_rfc::Error> {
        Ok(self.lock()?.iter().find(|(user, _)| user.id.as_ref() == Some(id)).map(|(user, _)| user.clone()))
    }

    async fn list(&self, _: &scim2_rfc::ListQuery) -> Result<scim2_rfc::Listed<scim2_rfc::ScimUser>, scim2_rfc::Error> {
        Ok(scim2_rfc::Listed::All(self.lock()?.iter().map(|(user, _)| user.clone()).collect()))
    }

    async fn create(&self, prepared: scim2_rfc::PreparedUser) -> Result<scim2_rfc::ScimUser, scim2_rfc::Error> {
        let mut users = self.lock()?;
        if users.iter().any(|(_, key)| *key == prepared.user_name_key) {
            return Err(scim2_rfc::Error::UniquenessConflict("userName".into()));
        }
        let mut user = prepared.user;
        user.id = Some(scim2_rfc::ResourceId::parse(&format!("user-{}", users.len() + 1))?);
        users.push((user.clone(), prepared.user_name_key));
        Ok(user)
    }

    async fn replace(&self, id: &scim2_rfc::ResourceId, prepared: scim2_rfc::PreparedUser) -> Result<scim2_rfc::ScimUser, scim2_rfc::Error> {
        let mut users = self.lock()?;
        let Some(entry) = users.iter_mut().find(|(user, _)| user.id.as_ref() == Some(id)) else {
            return Err(scim2_rfc::Error::NotFound(id.as_str().into()));
        };
        let mut user = prepared.user;
        user.id = Some(id.clone());
        *entry = (user.clone(), prepared.user_name_key);
        Ok(user)
    }

    async fn delete(&self, id: &scim2_rfc::ResourceId) -> Result<(), scim2_rfc::Error> {
        let mut users = self.lock()?;
        let before = users.len();
        users.retain(|(user, _)| user.id.as_ref() != Some(id));
        if users.len() == before {
            return Err(scim2_rfc::Error::NotFound(id.as_str().into()));
        }
        Ok(())
    }
}

struct Groups {
    groups: std::sync::Mutex<Vec<scim2_rfc::Group>>,
}

impl Groups {
    fn new() -> Self {
        Self { groups: std::sync::Mutex::new(Vec::new()) }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Vec<scim2_rfc::Group>>, scim2_rfc::Error> {
        self.groups.lock().map_err(|_| scim2_rfc::Error::Backend("poisoned lock".into()))
    }
}

impl scim2_rfc::ScimGroupStore for Groups {
    async fn get(&self, id: &scim2_rfc::ResourceId) -> Result<Option<scim2_rfc::Group>, scim2_rfc::Error> {
        Ok(self.lock()?.iter().find(|group| group.id.as_ref() == Some(id)).cloned())
    }

    async fn list(&self, _: &scim2_rfc::ListQuery) -> Result<scim2_rfc::Listed<scim2_rfc::Group>, scim2_rfc::Error> {
        Ok(scim2_rfc::Listed::All(self.lock()?.clone()))
    }

    async fn create(&self, mut group: scim2_rfc::Group) -> Result<scim2_rfc::Group, scim2_rfc::Error> {
        let mut groups = self.lock()?;
        group.id = Some(scim2_rfc::ResourceId::parse(&format!("group-{}", groups.len() + 1))?);
        groups.push(group.clone());
        Ok(group)
    }

    async fn replace(&self, id: &scim2_rfc::ResourceId, mut group: scim2_rfc::Group) -> Result<scim2_rfc::Group, scim2_rfc::Error> {
        let mut groups = self.lock()?;
        let Some(entry) = groups.iter_mut().find(|group| group.id.as_ref() == Some(id)) else {
            return Err(scim2_rfc::Error::NotFound(id.as_str().into()));
        };
        group.id = Some(id.clone());
        *entry = group.clone();
        Ok(group)
    }

    async fn delete(&self, id: &scim2_rfc::ResourceId) -> Result<(), scim2_rfc::Error> {
        let mut groups = self.lock()?;
        let before = groups.len();
        groups.retain(|group| group.id.as_ref() != Some(id));
        if groups.len() == before {
            return Err(scim2_rfc::Error::NotFound(id.as_str().into()));
        }
        Ok(())
    }
}

use crate::{Error, ResourceType, Schema};

/// A type of resource with the schemas that define its attributes: the base
/// schema and the schema extensions that its [`ResourceType`] names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceDefinition {
    resource_type: ResourceType,
    core: Schema,
    extensions: Vec<Schema>,
}

impl ResourceDefinition {
    /// Returns the definition of the users, with the enterprise extension.
    pub fn user() -> Self {
        Self {
            resource_type: ResourceType::user(),
            core: Schema::user(),
            extensions: vec![Schema::enterprise_user()],
        }
    }

    /// Returns the definition of the groups.
    pub fn group() -> Self {
        Self {
            resource_type: ResourceType::group(),
            core: Schema::group(),
            extensions: Vec::new(),
        }
    }

    /// Creates the definition of a resource type from the schemas that it
    /// names, taken from `schemas`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when `schemas` misses the base schema
    /// or a schema extension of the resource type.
    pub fn new(resource_type: ResourceType, schemas: &[Schema]) -> Result<Self, Error> {
        let schema = |uri: &str| {
            schemas
                .iter()
                .find(|schema| schema.id.eq_ignore_ascii_case(uri))
                .cloned()
                .ok_or_else(|| {
                    Error::InvalidValue(format!(
                        "the resource type {} names the schema {uri}, which is not defined",
                        resource_type.name
                    ))
                })
        };
        let core = schema(&resource_type.schema)?;
        let extensions = resource_type
            .schema_extensions
            .iter()
            .map(|extension| schema(&extension.schema))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            resource_type,
            core,
            extensions,
        })
    }

    /// Returns the resource type.
    pub fn resource_type(&self) -> &ResourceType {
        &self.resource_type
    }

    /// Returns the base schema of the resource type.
    pub fn core(&self) -> &Schema {
        &self.core
    }

    /// Returns the schema extensions of the resource type, in its order.
    pub fn extensions(&self) -> &[Schema] {
        &self.extensions
    }
}

#[cfg(test)]
mod tests;

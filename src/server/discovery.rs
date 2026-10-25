use bytes::Bytes;
use http::{Response, StatusCode, header};
use serde_json::Value;

use super::ScimService;
use super::message::{Parameters, located, scim_error, scim_json};
use crate::{Error, ListResponse, ResourceType, Schema, ScimErrorResponse};

// A resource of the discovery endpoints (RFC 7644 §4), as the service serves
// it: its JSON form, with its "meta" attributes, and its location.
struct Discovered {
    resource: Value,
    location: String,
}

impl<U, G> ScimService<U, G> {
    // The resource types that the service serves.
    fn resource_types(&self) -> Result<Vec<(String, Discovered)>, Error> {
        [
            &self.settings.user_definition,
            &self.settings.group_definition,
        ]
        .into_iter()
        .map(|definition| {
            let resource_type: &ResourceType = definition.resource_type();
            let id = resource_type
                .id
                .clone()
                .unwrap_or_else(|| resource_type.name.clone());
            let discovered =
                self.discovered(resource_type, "ResourceType", "ResourceTypes", &id)?;
            Ok((id, discovered))
        })
        .collect()
    }

    // The schemas of the resource types that the service serves, each once.
    fn schemas(&self) -> Result<Vec<(String, Discovered)>, Error> {
        let mut schemas: Vec<&Schema> = Vec::new();
        for definition in [
            &self.settings.user_definition,
            &self.settings.group_definition,
        ] {
            for schema in std::iter::once(definition.core()).chain(definition.extensions()) {
                if !schemas.iter().any(|known| known.id == schema.id) {
                    schemas.push(schema);
                }
            }
        }
        schemas
            .into_iter()
            .map(|schema| {
                let discovered = self.discovered(schema, "Schema", "Schemas", &schema.id)?;
                Ok((schema.id.clone(), discovered))
            })
            .collect()
    }

    fn discovered(
        &self,
        resource: &impl serde::Serialize,
        resource_type: &str,
        endpoint: &str,
        id: &str,
    ) -> Result<Discovered, Error> {
        let mut resource =
            serde_json::to_value(resource).map_err(|error| Error::Backend(Box::new(error)))?;
        let location = format!("{}/{endpoint}/{id}", self.settings.base_url);
        if let Some(members) = resource.as_object_mut() {
            members.insert(
                "meta".into(),
                serde_json::json!({ "resourceType": resource_type, "location": location }),
            );
        }
        Ok(Discovered { resource, location })
    }
}

impl<U, G> ScimService<U, G> {
    pub(super) fn list_the_resource_types(&self, parameters: &Parameters) -> Response<Bytes> {
        list(parameters, self.resource_types())
    }

    pub(super) fn get_a_resource_type(&self, id: &str) -> Response<Bytes> {
        get(id, self.resource_types())
    }

    pub(super) fn list_the_schemas(&self, parameters: &Parameters) -> Response<Bytes> {
        list(parameters, self.schemas())
    }

    pub(super) fn get_a_schema(&self, id: &str) -> Response<Bytes> {
        get(id, self.schemas())
    }
}

// RFC 7644 §4: the discovery endpoints answer a list in the ListResponse
// form and ignore the query parameters, but a filter "SHOULD" get a 403, so
// that a client does not take its conditions as true.
fn list(
    parameters: &Parameters,
    resources: Result<Vec<(String, Discovered)>, Error>,
) -> Response<Bytes> {
    if parameters.contains_key("filter") {
        let error =
            ScimErrorResponse::new(403, None, "the discovery endpoints do not support filters");
        return scim_json(StatusCode::FORBIDDEN, &error);
    }
    match resources {
        Ok(resources) => {
            let resources: Vec<Value> = resources
                .into_iter()
                .map(|(_, discovered)| discovered.resource)
                .collect();
            scim_json(
                StatusCode::OK,
                &ListResponse::new(resources.len() as u64, 1, resources),
            )
        }
        Err(error) => scim_error(&error),
    }
}

fn get(id: &str, resources: Result<Vec<(String, Discovered)>, Error>) -> Response<Bytes> {
    let found = resources.and_then(|resources| {
        resources
            .into_iter()
            .find(|(known, _)| known == id)
            .map(|(_, discovered)| discovered)
            .ok_or_else(|| Error::NotFound(id.to_owned()))
    });
    match found {
        Ok(discovered) => located(
            StatusCode::OK,
            &discovered.resource,
            &discovered.location,
            header::CONTENT_LOCATION,
        ),
        Err(error) => scim_error(&error),
    }
}

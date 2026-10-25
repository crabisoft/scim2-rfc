use bytes::Bytes;
use http::{Method, Response, StatusCode, header};

use super::message::{Parameters, list_query, projection, read_json, scim_error, scim_json};
use super::{ScimService, answer};
use crate::{
    PatchRequest, ResourceId, ScimGroupStore, ScimUserStore, create_group, delete_group, get_group,
    list_groups, patch_group, replace_group,
};

impl<U: ScimUserStore, G: ScimGroupStore> ScimService<U, G> {
    // RFC 7644 §3.3: a creation answers 201, with the URI of the resource in
    // the "Location" header.
    pub(super) async fn create_a_group(
        &self,
        parameters: &Parameters,
        body: &Bytes,
    ) -> Response<Bytes> {
        let settings = &self.settings;
        let created = async {
            let projection = projection(parameters)?;
            let body = read_json(body, settings.max_body_bytes)?;
            let group = create_group(&self.groups, &body, &settings.group_definition).await?;
            self.located(&group, &settings.group_definition, &projection)
        };
        answer(created.await, StatusCode::CREATED, header::LOCATION)
    }

    pub(super) async fn list_the_groups(&self, parameters: &Parameters) -> Response<Bytes> {
        let settings = &self.settings;
        let listed = async {
            let projection = projection(parameters)?;
            let query = list_query(
                parameters,
                settings.page_sizes,
                &settings.group_definition,
                &settings.comparison,
            )?;
            let page = list_groups(&self.groups, &query, &settings.group_definition).await?;
            page.try_map(|group| {
                self.located(&group, &settings.group_definition, &projection)
                    .map(|(group, _)| group)
            })
        };
        match listed.await {
            Ok(page) => scim_json(StatusCode::OK, &page),
            Err(error) => scim_error(&error),
        }
    }

    // Answers a request on one group: GET, PUT, PATCH or DELETE.
    pub(super) async fn serve_a_group(
        &self,
        method: &Method,
        id: &str,
        parameters: &Parameters,
        body: &Bytes,
    ) -> Response<Bytes> {
        let settings = &self.settings;
        let id = match ResourceId::parse(id) {
            Ok(id) => id,
            Err(error) => return scim_error(&error),
        };
        // RFC 7644 §3.6: a deletion answers 204 (No Content).
        if method == Method::DELETE {
            return match delete_group(&self.groups, &id).await {
                Ok(()) => super::message::response(StatusCode::NO_CONTENT, Bytes::new()),
                Err(error) => scim_error(&error),
            };
        }
        let served = async {
            let projection = projection(parameters)?;
            let group = if method == Method::PUT {
                let body = read_json(body, settings.max_body_bytes)?;
                replace_group(&self.groups, &id, &body, &settings.group_definition).await?
            } else if method == Method::PATCH {
                let request = PatchRequest::try_from(read_json(body, settings.max_body_bytes)?)?;
                patch_group(&self.groups, &id, &request, &settings.group_definition).await?
            } else {
                get_group(&self.groups, &id).await?
            };
            self.located(&group, &settings.group_definition, &projection)
        };
        answer(served.await, StatusCode::OK, header::CONTENT_LOCATION)
    }
}

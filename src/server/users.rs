use bytes::Bytes;
use http::{Method, Response, StatusCode, header};

use super::message::{Parameters, list_query, projection, read_json, scim_error, scim_json};
use super::{ScimService, answer};
use crate::{
    PatchRequest, ResourceId, ScimGroupStore, ScimUserStore, create_user, delete_user, get_user,
    list_users, patch_user, replace_user,
};

impl<U: ScimUserStore, G: ScimGroupStore> ScimService<U, G> {
    // RFC 7644 §3.3: a creation answers 201, with the URI of the resource in
    // the "Location" header.
    pub(super) async fn create_a_user(
        &self,
        parameters: &Parameters,
        body: &Bytes,
    ) -> Response<Bytes> {
        let settings = &self.settings;
        let created = async {
            let projection = projection(parameters)?;
            let body = read_json(body, settings.max_body_bytes)?;
            let user = create_user(
                &self.users,
                &body,
                &settings.user_definition,
                &settings.comparison,
            )
            .await?;
            self.located(&user, &settings.user_definition, &projection)
        };
        answer(created.await, StatusCode::CREATED, header::LOCATION)
    }

    // RFC 7644 §3.4.2: a query of the users, with its parameters in the URL.
    pub(super) async fn list_the_users(&self, parameters: &Parameters) -> Response<Bytes> {
        let settings = &self.settings;
        let listed = async {
            let projection = projection(parameters)?;
            let query = list_query(
                parameters,
                settings.page_sizes,
                &settings.user_definition,
                &settings.comparison,
            )?;
            let page = list_users(
                &self.users,
                &query,
                &settings.user_definition,
                &settings.comparison,
            )
            .await?;
            page.try_map(|user| {
                self.located(&user, &settings.user_definition, &projection)
                    .map(|(user, _)| user)
            })
        };
        match listed.await {
            Ok(page) => scim_json(StatusCode::OK, &page),
            Err(error) => scim_error(&error),
        }
    }

    // Answers a request on one user: GET, PUT, PATCH or DELETE.
    pub(super) async fn serve_a_user(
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
            return match delete_user(&self.users, &id).await {
                Ok(()) => super::message::response(StatusCode::NO_CONTENT, Bytes::new()),
                Err(error) => scim_error(&error),
            };
        }
        let served = async {
            let projection = projection(parameters)?;
            let user = if method == Method::PUT {
                let body = read_json(body, settings.max_body_bytes)?;
                replace_user(
                    &self.users,
                    &id,
                    &body,
                    &settings.user_definition,
                    &settings.comparison,
                )
                .await?
            } else if method == Method::PATCH {
                let request = PatchRequest::try_from(read_json(body, settings.max_body_bytes)?)?;
                patch_user(
                    &self.users,
                    &id,
                    &request,
                    &settings.user_definition,
                    &settings.comparison,
                )
                .await?
            } else {
                get_user(&self.users, &id).await?
            };
            self.located(&user, &settings.user_definition, &projection)
        };
        answer(served.await, StatusCode::OK, header::CONTENT_LOCATION)
    }
}

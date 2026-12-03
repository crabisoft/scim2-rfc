const LIST_RESPONSE_SCHEMA: &str = "urn:ietf:params:scim:api:messages:2.0:ListResponse";

/// A page of resources returned by a SCIM query ([RFC 7644 §3.4.2]).
///
/// [RFC 7644 §3.4.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResponse<T> {
    schemas: [&'static str; 1],
    total_results: u64,
    start_index: u64,
    items_per_page: u64,
    // RFC 7644 §3.4.2 spells this key with a capital letter.
    #[serde(rename = "Resources")]
    resources: Vec<T>,
}

impl<T> ListResponse<T> {
    /// Creates a page from the total number of matches and the resources of the page.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::ListResponse;
    /// use serde_json::json;
    ///
    /// let page = ListResponse::new(25, 11, vec![json!({"id": "user-11"}), json!({"id": "user-12"})]);
    /// assert_eq!(
    ///     serde_json::to_value(&page)?,
    ///     json!({
    ///         "schemas": ["urn:ietf:params:scim:api:messages:2.0:ListResponse"],
    ///         "totalResults": 25,
    ///         "startIndex": 11,
    ///         "itemsPerPage": 2,
    ///         "Resources": [{"id": "user-11"}, {"id": "user-12"}]
    ///     })
    /// );
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn new(total_results: u64, start_index: u64, resources: Vec<T>) -> Self {
        Self {
            schemas: [LIST_RESPONSE_SCHEMA],
            total_results,
            start_index,
            items_per_page: resources.len() as u64,
            resources,
        }
    }

    // Changes each resource of the page, or returns the first error.
    #[cfg(feature = "http")]
    pub(crate) fn try_map<R, E>(
        self,
        change: impl FnMut(T) -> Result<R, E>,
    ) -> Result<ListResponse<R>, E> {
        Ok(ListResponse {
            schemas: self.schemas,
            total_results: self.total_results,
            start_index: self.start_index,
            items_per_page: self.items_per_page,
            resources: self
                .resources
                .into_iter()
                .map(change)
                .collect::<Result<_, _>>()?,
        })
    }
}

#[cfg(test)]
mod tests;

use crate::filter::is_user_name;
use crate::{
    CompareOperator, CompareValue, Error, Filter, PageQuery, ResourceDefinition, Sort, UserName,
    UserNameComparison, UserNameKey,
};

/// A query of a list of resources ([RFC 7644 §3.4.2]), checked against the
/// schemas of the resources, which a store can apply itself.
///
/// [RFC 7644 §3.4.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2
#[derive(Debug, Clone)]
pub struct ListQuery {
    filter: Option<Filter>,
    sort: Option<Sort>,
    page: PageQuery,
    user_name_key: Option<UserNameKey>,
    // The filter compares the user name with a value that the comparison
    // refuses: no user matches it.
    matches_nothing: bool,
}

impl ListQuery {
    /// Reads the `filter`, `sortBy` and `sortOrder` parameters of a query,
    /// and checks them against the schemas of `definition`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidFilter`] when the filter is not valid, and
    /// [`Error::InvalidValue`] when the sort parameters cannot order the
    /// resources.
    pub fn new(
        filter: Option<&str>,
        sort_by: Option<&str>,
        sort_order: Option<&str>,
        page: PageQuery,
        definition: &ResourceDefinition,
        comparison: &impl UserNameComparison,
    ) -> Result<Self, Error> {
        let (core, extensions) = (definition.core(), definition.extensions());
        let filter = filter
            .map(|filter| Filter::parse(filter)?.check(core, extensions))
            .transpose()?;
        let sort = sort_by
            .map(|sort_by| Sort::new(sort_by, sort_order, core, extensions))
            .transpose()?;
        let user_name = filter.as_ref().and_then(|filter| match filter {
            Filter::Compare {
                path,
                operator: CompareOperator::Equal,
                value: CompareValue::String(text),
            } if is_user_name(path, path.resolve(core, extensions), core) => Some(text),
            _ => None,
        });
        let key = user_name
            .map(|text| UserName::parse(text).and_then(|user_name| comparison.key(&user_name)));
        Ok(Self {
            filter,
            sort,
            page,
            matches_nothing: matches!(key, Some(Err(_))),
            user_name_key: key.and_then(Result::ok),
        })
    }

    /// Returns the comparison key of the user name when the filter is
    /// `userName eq` a value, so that a store can find the user by its key.
    pub fn user_name_key(&self) -> Option<&UserNameKey> {
        self.user_name_key.as_ref()
    }

    pub(crate) fn matches_nothing(&self) -> bool {
        self.matches_nothing
    }

    /// Returns the filter, or `None` when the query lists every resource.
    pub fn filter(&self) -> Option<&Filter> {
        self.filter.as_ref()
    }

    /// Returns the order of the resources, or `None` when the query gives
    /// none.
    pub fn sort(&self) -> Option<&Sort> {
        self.sort.as_ref()
    }

    /// Returns the page of the query.
    pub fn page(&self) -> PageQuery {
        self.page
    }
}

/// The resources that a store gives for a [`ListQuery`], with what the store
/// did of the query. The crate does the rest.
#[derive(Debug, Clone)]
pub enum Listed<T> {
    /// All the resources: the crate filters, sorts and pages them.
    All(Vec<T>),
    /// The resources that match the filter: the crate sorts and pages them.
    Filtered(Vec<T>),
    /// The page of the query, sorted, with the number of resources that
    /// match the filter.
    Page {
        /// The resources of the page.
        resources: Vec<T>,
        /// The number of resources that match the filter.
        total_results: u64,
    },
}

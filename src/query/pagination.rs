/// A page of a SCIM list request, with the 1-based `startIndex` of [RFC 7644 §3.4.2.4].
///
/// [RFC 7644 §3.4.2.4]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.4
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageQuery {
    start_index: u64,
    count: u64,
}

impl PageQuery {
    /// Creates a page from the `startIndex` and `count` query parameters.
    pub fn new(start_index: Option<i64>, count: Option<i64>, sizes: PageSizes) -> Self {
        let PageSizes {
            default_page_size,
            max_page_size,
        } = sizes;
        Self {
            start_index: start_index.unwrap_or(1).max(1).unsigned_abs(),
            count: count.map_or(default_page_size.min(max_page_size), |count| {
                count.max(0).unsigned_abs().min(max_page_size)
            }),
        }
    }

    /// Returns the 1-based index of the first resource of the page.
    pub fn start_index(&self) -> u64 {
        self.start_index
    }

    /// Returns the number of resources to skip before the page.
    pub fn zero_based_offset(&self) -> u64 {
        self.start_index.saturating_sub(1)
    }

    /// Returns the maximum number of resources in the page.
    pub fn count(&self) -> u64 {
        self.count
    }
}

/// The page sizes of a service provider ([RFC 9865 §4]).
///
/// [RFC 9865 §4]: https://www.rfc-editor.org/rfc/rfc9865#section-4
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageSizes {
    /// The number of resources in a page when the request has no `count`.
    pub default_page_size: u64,
    /// The maximum number of resources in a page, whatever the `count`.
    pub max_page_size: u64,
}

impl PageSizes {
    /// Creates the page sizes from the default and the maximum number of resources in a page.
    pub fn new(default_page_size: u64, max_page_size: u64) -> Self {
        Self {
            default_page_size,
            max_page_size,
        }
    }
}

#[cfg(test)]
mod tests;

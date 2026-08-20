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
    pub fn new(start_index: Option<i64>, count: Option<i64>, max_page_size: u64) -> Self {
        Self {
            start_index: start_index.unwrap_or(1).max(1).unsigned_abs(),
            count: count.map_or(max_page_size, |count| {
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

#[cfg(test)]
mod tests;

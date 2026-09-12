use crate::{AttributePath, Filter};

/// The target of a PATCH operation, its `path` ([RFC 7644 §3.5.2]).
///
/// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PatchPath {
    /// An attribute or a sub-attribute, such as `name.familyName`.
    Attribute(AttributePath),
    /// The values of a multi-valued attribute that match a filter, such as
    /// `addresses[type eq "work"]`.
    Values {
        /// The multi-valued attribute.
        path: AttributePath,
        /// The filter that selects the values; its paths name sub-attributes.
        filter: Filter,
        /// The sub-attribute of the selected values, if the path names one.
        sub_attribute: Option<String>,
    },
    /// The values of an attribute that match a comparison, such as
    /// `emails eq "b@example.com"`. Not in the PATH rule of RFC 7644: its
    /// erratum 7122 adds it.
    Expression(Filter),
}

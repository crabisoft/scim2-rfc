use crate::{AttributePath, Error};

/// A filter of a SCIM query ([RFC 7644 §3.4.2.2]).
///
/// [RFC 7644 §3.4.2.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.2
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Filter {
    /// An attribute that has a value, such as `title pr`.
    Present(AttributePath),
    /// Two filters that must both match.
    And(Box<Filter>, Box<Filter>),
    /// Two filters of which at least one must match.
    Or(Box<Filter>, Box<Filter>),
    /// A filter that must not match.
    Not(Box<Filter>),
    /// A filter on the values of a multi-valued attribute, such as
    /// `emails[type eq "work"]`. The inner filter names sub-attributes.
    ValuePath {
        /// The multi-valued attribute.
        path: AttributePath,
        /// The filter that one of the values must match.
        filter: Box<Filter>,
    },
    /// An attribute compared with a value, such as `userName eq "bjensen"`.
    Compare {
        /// The attribute to compare.
        path: AttributePath,
        /// The comparison.
        operator: CompareOperator,
        /// The value to compare the attribute with.
        value: CompareValue,
    },
}

impl Filter {
    /// Parses a filter.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidFilter`] when the text is not a filter.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, Filter};
    ///
    /// let filter = Filter::parse(r#"userName eq "bjensen" and not (active eq false)"#)?;
    /// assert!(matches!(filter, Filter::And(..)));
    ///
    /// let error = Filter::parse(r#"userName eq "bjensen"#).unwrap_err();
    /// assert!(matches!(error, Error::InvalidFilter(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn parse(text: &str) -> Result<Self, Error> {
        super::parser::filter(text)
    }
}

/// The operator of a comparison in a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CompareOperator {
    /// `eq`: the attribute and the value are equal.
    Equal,
    /// `ne`: the attribute and the value are not equal.
    NotEqual,
    /// `co`: the value is a substring of the attribute.
    Contains,
    /// `sw`: the attribute starts with the value.
    StartsWith,
    /// `ew`: the attribute ends with the value.
    EndsWith,
    /// `gt`: the attribute is greater than the value.
    GreaterThan,
    /// `ge`: the attribute is greater than or equal to the value.
    GreaterThanOrEqual,
    /// `lt`: the attribute is less than the value.
    LessThan,
    /// `le`: the attribute is less than or equal to the value.
    LessThanOrEqual,
}

/// The value in a comparison of a filter, a JSON literal.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CompareValue {
    /// The literal `null`.
    Null,
    /// The literal `true` or `false`.
    Boolean(bool),
    /// A JSON number.
    Number(serde_json::Number),
    /// A JSON string.
    String(String),
}

#[cfg(test)]
mod tests;

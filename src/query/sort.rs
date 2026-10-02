use std::cmp::Ordering;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::date_time::parse_date_time;
use crate::filter::{find_by_name, is_user_name, member};
use crate::{
    AttributePath, AttributeType, Error, Mutability, Schema, UserName, UserNameComparison,
};

/// The order of the results of a query ([RFC 7644 §3.4.2.3]): the attribute
/// of `sortBy` and the direction of `sortOrder`.
///
/// [RFC 7644 §3.4.2.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.3
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    by: AttributePath,
    descending: bool,
}

impl Sort {
    /// Reads the `sortBy` and `sortOrder` parameters of a query, and checks
    /// `sortBy` against the schemas of the resources.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when a parameter cannot order the
    /// resources.
    pub fn new(
        sort_by: &str,
        sort_order: Option<&str>,
        core: &Schema,
        extensions: &[Schema],
    ) -> Result<Self, Error> {
        let by = AttributePath::parse(sort_by)
            .map_err(|error| Error::InvalidValue(format!("sortBy: {error}")))?;
        check_sortable(&by, core, extensions)?;
        // RFC 7644 §3.4.2.3: "sortOrder" "SHALL default to ascending".
        let descending = match sort_order {
            None => false,
            Some(order) if order.eq_ignore_ascii_case("ascending") => false,
            Some(order) if order.eq_ignore_ascii_case("descending") => true,
            Some(order) => {
                return Err(Error::InvalidValue(format!(
                    "sortOrder is ascending or descending, not {order:?}"
                )));
            }
        };
        Ok(Self { by, descending })
    }

    /// Sorts the representations of resources. `core` and `extensions` are
    /// their schemas; `comparison` gives the comparison key of a user name.
    pub fn apply(
        &self,
        resources: &mut [Value],
        core: &Schema,
        extensions: &[Schema],
        comparison: &impl UserNameComparison,
    ) {
        let mut attribute = self.by.resolve(core, extensions);
        let sub_attribute = match (self.by.sub_attribute(), attribute) {
            (Some(sub_attribute), _) => Some(sub_attribute),
            // A multi-valued complex attribute orders by its "value".
            (None, Some(complex)) if complex.r#type == AttributeType::Complex => {
                attribute = find_by_name(&complex.sub_attributes, "value");
                Some("value")
            }
            (None, _) => None,
        };
        let exact = attribute.and_then(|attribute| attribute.case_exact) == Some(true);
        let date_time =
            attribute.is_some_and(|attribute| attribute.r#type == AttributeType::DateTime);
        // RFC 7644 §5: a user name is compared through its key.
        let user_name = is_user_name(&self.by, attribute, core);
        let key = |resource: &Value| match sort_value(
            resource,
            &self.by,
            sub_attribute,
            core,
            extensions,
        ) {
            Some(Value::String(text)) if user_name => UserName::parse(text)
                .and_then(|user_name| comparison.key(&user_name))
                .map_or(SortKey::Missing, |key| {
                    SortKey::Text(key.as_str().to_owned())
                }),
            Some(Value::String(text)) if date_time => {
                parse_date_time(text).map_or(SortKey::Missing, SortKey::Time)
            }
            Some(Value::String(text)) => {
                let text: String = text.nfc().collect();
                SortKey::Text(if exact { text } else { text.to_lowercase() })
            }
            Some(Value::Number(number)) => {
                number.as_f64().map_or(SortKey::Missing, SortKey::Number)
            }
            Some(Value::Bool(value)) => SortKey::Boolean(*value),
            _ => SortKey::Missing,
        };
        resources.sort_by(|a, b| {
            let order = key(a).cmp(&key(b));
            if self.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}

// Returns the value that orders a resource: the value at `path`, in the
// primary value of a multi-valued attribute, or else in its first value
// (RFC 7644 §3.4.2.3).
fn sort_value<'a>(
    resource: &'a Value,
    path: &AttributePath,
    sub_attribute: Option<&str>,
    core: &Schema,
    extensions: &[Schema],
) -> Option<&'a Value> {
    let container = match path.uri() {
        // RFC 7643 §3.3: the attributes of an extension are in a container
        // named by the URN of the extension.
        Some(uri) if !uri.eq_ignore_ascii_case(&core.id) => {
            let extension = extensions
                .iter()
                .find(|extension| extension.id.eq_ignore_ascii_case(uri))?;
            member(resource, &extension.id)?
        }
        _ => resource,
    };
    let mut value = member(container, path.name())?;
    if let Value::Array(values) = value {
        value = values
            .iter()
            .find(|value| member(value, "primary") == Some(&Value::Bool(true)))
            .or_else(|| values.first())?;
    }
    match sub_attribute {
        Some(sub_attribute) => member(value, sub_attribute),
        None => Some(value),
    }
}

// Checks that the attribute at `path` can order resources.
fn check_sortable(path: &AttributePath, core: &Schema, extensions: &[Schema]) -> Result<(), Error> {
    let refuse = |reason: &str| Err(Error::InvalidValue(format!("sortBy: {reason}")));
    let Some(mut attribute) = path.resolve(core, extensions) else {
        return refuse("the schemas do not define this attribute");
    };
    let parent = path
        .sub_attribute()
        .and_then(|_| path.parent().resolve(core, extensions));
    let mut write_only = [Some(attribute), parent]
        .into_iter()
        .flatten()
        .any(|attribute| attribute.mutability == Mutability::WriteOnly);
    if attribute.r#type == AttributeType::Complex {
        // RFC 7644 §3.4.2.3: a complex attribute needs "a path to a
        // sub-attribute"; a multi-valued one is sorted by its primary value.
        let value = find_by_name(&attribute.sub_attributes, "value");
        let Some(value) = value.filter(|_| attribute.multi_valued) else {
            return refuse("a complex attribute orders by one of its sub-attributes");
        };
        write_only |= value.mutability == Mutability::WriteOnly;
        attribute = value;
    }
    // RFC 7644 §3.4.2.2 gives binary values no order.
    if attribute.r#type == AttributeType::Binary {
        return refuse("a binary attribute has no order");
    }
    // An order of write-only values, such as passwords, tells something
    // about them; RFC 7643 §4.1.1 never returns a password "in any form".
    if write_only {
        return refuse("a write-only attribute cannot order resources");
    }
    Ok(())
}

// The value that orders a resource. A resource without a value comes after
// the others in ascending order (RFC 7644 §3.4.2.3).
enum SortKey {
    Text(String),
    Number(f64),
    Time(jiff::Timestamp),
    Boolean(bool),
    Missing,
}

impl SortKey {
    // Orders two keys. Values of one attribute have one type; values of two
    // types, which a schema does not allow, keep the order of the variants.
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (SortKey::Text(a), SortKey::Text(b)) => a.cmp(b),
            (SortKey::Number(a), SortKey::Number(b)) => a.total_cmp(b),
            (SortKey::Time(a), SortKey::Time(b)) => a.cmp(b),
            (SortKey::Boolean(a), SortKey::Boolean(b)) => a.cmp(b),
            (a, b) => a.rank().cmp(&b.rank()),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            SortKey::Text(_) => 0,
            SortKey::Number(_) => 1,
            SortKey::Time(_) => 2,
            SortKey::Boolean(_) => 3,
            SortKey::Missing => 4,
        }
    }
}

#[cfg(test)]
mod tests;

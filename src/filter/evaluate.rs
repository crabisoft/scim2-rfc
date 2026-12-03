use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::attribute_path::find_by_name;
use super::{AttributePath, CompareOperator, CompareValue, Filter};
use crate::date_time::parse_date_time;
use crate::resource::USER_SCHEMA;
use crate::{AttributeType, Schema, SchemaAttribute, UserName, UserNameComparison};

impl Filter {
    /// Returns whether a resource matches the filter. `core` and `extensions`
    /// are the schemas of the resource.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Filter, ResourceDefinition};
    /// use serde_json::json;
    ///
    /// let users = ResourceDefinition::user();
    /// let user = json!({
    ///     "userName": "bjensen",
    ///     "emails": [{"value": "bjensen@example.com", "type": "work"}]
    /// });
    ///
    /// let filter = Filter::parse(r#"emails co "EXAMPLE.COM""#)?;
    /// assert!(filter.matches(&user, users.core(), users.extensions()));
    ///
    /// let filter = Filter::parse(r#"emails[type eq "home"]"#)?;
    /// assert!(!filter.matches(&user, users.core(), users.extensions()));
    /// # Ok::<(), scim2_rfc::Error>(())
    /// ```
    pub fn matches(&self, resource: &Value, core: &Schema, extensions: &[Schema]) -> bool {
        self.evaluate(resource, core, extensions, None)
    }

    fn evaluate(
        &self,
        resource: &Value,
        core: &Schema,
        extensions: &[Schema],
        comparison: Option<&dyn UserNameComparison>,
    ) -> bool {
        match self {
            Filter::Compare {
                path,
                operator,
                value: expected,
            } => {
                let mut attribute = path.resolve(core, extensions);
                let mut actual = values_at(resource, path, core, extensions);
                if let Some(comparison) = comparison.filter(|_| is_user_name(path, attribute, core))
                {
                    return compare_user_names(&actual, *operator, expected, comparison);
                }
                // Not in RFC 7644, which asks for a sub-attribute of a complex
                // attribute (§3.4.2.2), but its own example "emails co" has
                // none: the comparison uses the "value" sub-attribute
                // (conformance: filter-on-a-complex-attribute-without-sub-attribute).
                if let Some(complex) =
                    attribute.filter(|attribute| attribute.r#type == AttributeType::Complex)
                {
                    attribute = find_by_name(&complex.sub_attributes, "value");
                    actual = actual
                        .into_iter()
                        .map(|value| member(value, "value").unwrap_or(&Value::Null))
                        .collect();
                }
                if actual.is_empty() {
                    return compare(&Value::Null, *operator, expected, attribute);
                }
                actual
                    .into_iter()
                    .any(|actual| compare(actual, *operator, expected, attribute))
            }
            Filter::Present(path) => values_at(resource, path, core, extensions)
                .into_iter()
                .any(has_value),
            Filter::And(left, right) => {
                left.evaluate(resource, core, extensions, comparison)
                    && right.evaluate(resource, core, extensions, comparison)
            }
            Filter::Or(left, right) => {
                left.evaluate(resource, core, extensions, comparison)
                    || right.evaluate(resource, core, extensions, comparison)
            }
            Filter::Not(filter) => !filter.evaluate(resource, core, extensions, comparison),
            Filter::ValuePath { path, filter } => {
                let sub_attributes = path
                    .resolve(core, extensions)
                    .map_or(&[][..], |attribute| &attribute.sub_attributes);
                values_at(resource, path, core, extensions)
                    .into_iter()
                    .any(|record| filter.matches_record(record, sub_attributes))
            }
        }
    }

    /// Returns whether a resource matches the filter, as [`Filter::matches`]
    /// does, but compares each `userName` value through `comparison`
    /// ([RFC 7644 §5]): every operator compares the keys of the two values,
    /// and a value that `comparison` refuses matches nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Filter, ResourceDefinition, UsernameCaseMapped};
    /// use serde_json::json;
    ///
    /// let users = ResourceDefinition::user();
    /// // The first letter is a fullwidth "b" (U+FF42).
    /// let user = json!({"userName": "\u{ff42}jensen"});
    /// let filter = Filter::parse(r#"userName eq "bjensen""#)?;
    ///
    /// assert!(!filter.matches(&user, users.core(), users.extensions()));
    /// assert!(filter.matches_with(&user, users.core(), users.extensions(), &UsernameCaseMapped));
    /// # Ok::<(), scim2_rfc::Error>(())
    /// ```
    ///
    /// [RFC 7644 §5]: https://www.rfc-editor.org/rfc/rfc7644#section-5
    pub fn matches_with(
        &self,
        resource: &Value,
        core: &Schema,
        extensions: &[Schema],
        comparison: &impl UserNameComparison,
    ) -> bool {
        self.evaluate(resource, core, extensions, Some(comparison))
    }

    /// Returns whether a record, a JSON object such as one value of a complex
    /// attribute, matches the filter. `attributes` defines its members.
    pub(crate) fn matches_record(&self, value: &Value, attributes: &[SchemaAttribute]) -> bool {
        match self {
            Filter::Compare {
                path,
                operator,
                value: expected,
            } => {
                let attribute = find_by_name(attributes, path.name());
                let actual = member(value, path.name()).unwrap_or(&Value::Null);
                compare(actual, *operator, expected, attribute)
            }
            Filter::Present(path) => member(value, path.name()).is_some_and(has_value),
            Filter::And(left, right) => {
                left.matches_record(value, attributes) && right.matches_record(value, attributes)
            }
            Filter::Or(left, right) => {
                left.matches_record(value, attributes) || right.matches_record(value, attributes)
            }
            Filter::Not(filter) => !filter.matches_record(value, attributes),
            _ => false,
        }
    }
}

impl Filter {
    /// Returns whether one value of the attribute that this comparison or
    /// presence test names matches it. Any other filter matches nothing.
    pub(crate) fn matches_value(&self, value: &Value, attribute: Option<&SchemaAttribute>) -> bool {
        match self {
            Filter::Compare {
                operator,
                value: expected,
                ..
            } => compare(value, *operator, expected, attribute),
            Filter::Present(_) => has_value(value),
            _ => false,
        }
    }
}

// Returns whether `path` names the "userName" of the core schema of the
// users, the attribute that RFC 7644 §5 compares through PRECIS.
pub(crate) fn is_user_name(
    path: &AttributePath,
    attribute: Option<&SchemaAttribute>,
    core: &Schema,
) -> bool {
    path.sub_attribute().is_none()
        && path
            .uri()
            .is_none_or(|uri| uri.eq_ignore_ascii_case(&core.id))
        && core.id.eq_ignore_ascii_case(USER_SCHEMA)
        && attribute.is_some_and(|attribute| attribute.name == "userName")
}

// Compares user names through the keys that `comparison` gives. A value
// without a key matches nothing, and "ne" is the negation of "eq".
fn compare_user_names(
    actual: &[&Value],
    operator: CompareOperator,
    expected: &CompareValue,
    comparison: &dyn UserNameComparison,
) -> bool {
    if operator == CompareOperator::NotEqual {
        return !compare_user_names(actual, CompareOperator::Equal, expected, comparison);
    }
    let key = |text: &str| {
        UserName::parse(text)
            .and_then(|user_name| comparison.key(&user_name))
            .ok()
    };
    let CompareValue::String(expected) = expected else {
        return false;
    };
    let Some(expected) = key(expected) else {
        return false;
    };
    actual
        .iter()
        .filter_map(|actual| actual.as_str().and_then(key))
        .any(|actual| compare_texts(actual.as_str(), operator, expected.as_str()))
}

// Compares two prepared texts with an operator other than "ne", which the
// callers handle as the negation of "eq".
fn compare_texts(actual: &str, operator: CompareOperator, expected: &str) -> bool {
    match operator {
        CompareOperator::Equal => actual == expected,
        CompareOperator::NotEqual => false,
        CompareOperator::Contains => actual.contains(expected),
        CompareOperator::StartsWith => actual.starts_with(expected),
        CompareOperator::EndsWith => actual.ends_with(expected),
        // RFC 7644 §3.4.2.2: "For string attribute types, this is a
        // lexicographical comparison".
        CompareOperator::GreaterThan => actual > expected,
        CompareOperator::GreaterThanOrEqual => actual >= expected,
        CompareOperator::LessThan => actual < expected,
        CompareOperator::LessThanOrEqual => actual <= expected,
    }
}

// RFC 7644 §3.4.2.2: "If the attribute has a non-empty or non-null value, or
// if it contains a non-empty node for complex attributes, there is a match."
pub(crate) fn has_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(values) => !values.is_empty(),
        Value::Object(members) => !members.is_empty(),
        Value::Bool(_) | Value::Number(_) => true,
    }
}

fn compare(
    actual: &Value,
    operator: CompareOperator,
    expected: &CompareValue,
    attribute: Option<&SchemaAttribute>,
) -> bool {
    // "ne" is the negation of "eq", whatever the types of the two values.
    if operator == CompareOperator::NotEqual {
        return !compare(actual, CompareOperator::Equal, expected, attribute);
    }
    match (actual, expected) {
        // RFC 7644 §3.4.2.2 orders dateTime values in time. "eq" compares them
        // in time too, so that two texts of one instant are equal. "co", "sw"
        // and "ew" look at the text.
        (Value::String(actual), CompareValue::String(expected))
            if attribute.is_some_and(|attribute| attribute.r#type == AttributeType::DateTime)
                && !matches!(
                    operator,
                    CompareOperator::Contains
                        | CompareOperator::StartsWith
                        | CompareOperator::EndsWith
                ) =>
        {
            let (Some(actual), Some(expected)) =
                (parse_date_time(actual), parse_date_time(expected))
            else {
                return false;
            };
            match operator {
                CompareOperator::Equal => actual == expected,
                CompareOperator::GreaterThan => actual > expected,
                CompareOperator::GreaterThanOrEqual => actual >= expected,
                CompareOperator::LessThan => actual < expected,
                CompareOperator::LessThanOrEqual => actual <= expected,
                _ => false,
            }
        }
        (Value::String(actual), CompareValue::String(expected)) => {
            // RFC 7644 §3.4.2.2: the "caseExact" characteristic of the
            // attribute decides the case sensitivity. RFC 7644 §7.8: the
            // strings are prepared first, here in Unicode form NFC.
            let exact = attribute.and_then(|attribute| attribute.case_exact) == Some(true);
            let prepare = |text: &str| {
                let text: String = text.nfc().collect();
                if exact { text } else { text.to_lowercase() }
            };
            let (actual, expected) = (prepare(actual), prepare(expected));
            compare_texts(&actual, operator, &expected)
        }
        (Value::Bool(actual), CompareValue::Boolean(expected)) => {
            operator == CompareOperator::Equal && actual == expected
        }
        (Value::Number(actual), CompareValue::Number(expected)) => {
            // RFC 7644 §3.4.2.2: "it is a comparison by numeric value".
            let (Some(actual), Some(expected)) = (actual.as_f64(), expected.as_f64()) else {
                return false;
            };
            match operator {
                CompareOperator::Equal => actual == expected,
                CompareOperator::GreaterThan => actual > expected,
                CompareOperator::GreaterThanOrEqual => actual >= expected,
                CompareOperator::LessThan => actual < expected,
                CompareOperator::LessThanOrEqual => actual <= expected,
                _ => false,
            }
        }
        (Value::Null, CompareValue::Null) => operator == CompareOperator::Equal,
        _ => false,
    }
}

// Returns the values of the attribute at `path` in a resource: each value of
// a multi-valued attribute, and `null` for a value without the sub-attribute.
fn values_at<'a>(
    resource: &'a Value,
    path: &AttributePath,
    core: &Schema,
    extensions: &[Schema],
) -> Vec<&'a Value> {
    // RFC 7643 §3.3: the attributes of an extension are in a container named
    // by the URN of the extension.
    let container = match path.uri() {
        None => Some(resource),
        Some(uri) if uri.eq_ignore_ascii_case(&core.id) => Some(resource),
        Some(uri)
            if extensions
                .iter()
                .any(|schema| schema.id.eq_ignore_ascii_case(uri)) =>
        {
            member(resource, uri)
        }
        Some(_) => None,
    };
    let values = match container.and_then(|container| member(container, path.name())) {
        None => Vec::new(),
        Some(Value::Array(values)) => values.iter().collect(),
        Some(value) => vec![value],
    };
    match path.sub_attribute() {
        Some(sub_attribute) => values
            .into_iter()
            .map(|value| member(value, sub_attribute).unwrap_or(&Value::Null))
            .collect(),
        None => values,
    }
}

// Returns the member of a JSON object named `name`, whatever its case.
pub(crate) fn member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value
        .as_object()?
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests;

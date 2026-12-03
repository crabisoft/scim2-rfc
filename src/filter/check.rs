use super::attribute_path::find_by_name;
use super::{CompareOperator, CompareValue, Filter};
use crate::date_time::parse_date_time;
use crate::resource::boolean_from_text;
use crate::{AttributePath, AttributeType, Error, Schema, SchemaAttribute};

impl Filter {
    /// Checks the filter against the schemas of a resource.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidFilter`] when the filter compares an attribute in a
    /// way that its type does not allow, such as a `dateTime` attribute with a
    /// text that is not a date and a time.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, Filter, ResourceDefinition};
    ///
    /// let users = ResourceDefinition::user();
    /// let filter = Filter::parse(r#"meta.created gt "2025-01-01T00:00:00Z""#)?;
    /// assert!(filter.check(users.core(), users.extensions()).is_ok());
    ///
    /// let filter = Filter::parse(r#"meta.created gt "yesterday""#)?;
    /// let error = filter.check(users.core(), users.extensions()).unwrap_err();
    /// assert!(matches!(error, Error::InvalidFilter(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn check(self, core: &Schema, extensions: &[Schema]) -> Result<Self, Error> {
        let checker = Checker {
            core,
            extensions,
            strict: false,
        };
        checker.check(self, Scope::Resource)
    }

    /// Checks the filter against the schemas of a resource, as
    /// [`Filter::check`] does, and also refuses an attribute that the schemas
    /// do not define.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidFilter`] when the filter names an unknown attribute,
    /// or compares an attribute in a way that its type does not allow.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, Filter, ResourceDefinition};
    ///
    /// let users = ResourceDefinition::user();
    /// let filter = Filter::parse(r#"shoeSize eq "42""#)?;
    /// assert!(filter.clone().check(users.core(), users.extensions()).is_ok());
    ///
    /// let error = filter.check_strict(users.core(), users.extensions()).unwrap_err();
    /// assert!(matches!(error, Error::InvalidFilter(_)));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn check_strict(self, core: &Schema, extensions: &[Schema]) -> Result<Self, Error> {
        let checker = Checker {
            core,
            extensions,
            strict: true,
        };
        checker.check(self, Scope::Resource)
    }
}

struct Checker<'a> {
    core: &'a Schema,
    extensions: &'a [Schema],
    strict: bool,
}

/// Where the paths of a filter point.
#[derive(Clone, Copy)]
enum Scope<'a> {
    /// To the attributes of the resource.
    Resource,
    /// To the sub-attributes of the multi-valued attribute of the brackets
    /// that hold the filter, which can be unknown.
    Values(Option<&'a SchemaAttribute>),
}

impl<'a> Checker<'a> {
    fn check(&self, filter: Filter, scope: Scope<'a>) -> Result<Filter, Error> {
        Ok(match filter {
            Filter::And(left, right) => Filter::And(
                Box::new(self.check(*left, scope)?),
                Box::new(self.check(*right, scope)?),
            ),
            Filter::Or(left, right) => Filter::Or(
                Box::new(self.check(*left, scope)?),
                Box::new(self.check(*right, scope)?),
            ),
            Filter::Not(filter) => Filter::Not(Box::new(self.check(*filter, scope)?)),
            Filter::ValuePath { path, filter } => {
                let attribute = self.attribute(&path, scope)?;
                Filter::ValuePath {
                    path,
                    filter: Box::new(self.check(*filter, Scope::Values(attribute))?),
                }
            }
            Filter::Present(path) => {
                self.attribute(&path, scope)?;
                Filter::Present(path)
            }
            Filter::Compare {
                path,
                operator,
                value,
            } => {
                let attribute = self.attribute(&path, scope)?;
                // RFC 7644 §3.4.2.2: gt, ge, lt and le on a Boolean or Binary
                // attribute "SHALL cause a failed response".
                let ordering = matches!(
                    operator,
                    CompareOperator::GreaterThan
                        | CompareOperator::GreaterThanOrEqual
                        | CompareOperator::LessThan
                        | CompareOperator::LessThanOrEqual
                );
                let unordered = attribute.is_some_and(|attribute| {
                    matches!(
                        attribute.r#type,
                        AttributeType::Boolean | AttributeType::Binary
                    )
                });
                if ordering && unordered {
                    return Err(Error::InvalidFilter(format!(
                        "{} has no order",
                        attribute_name(&path)
                    )));
                }
                // RFC 7643 §2.3.5: a dateTime value is an xsd:dateTime. "co",
                // "sw" and "ew" look at a part of its text.
                let substring = matches!(
                    operator,
                    CompareOperator::Contains
                        | CompareOperator::StartsWith
                        | CompareOperator::EndsWith
                );
                let date_time =
                    attribute.is_some_and(|attribute| attribute.r#type == AttributeType::DateTime);
                if let CompareValue::String(text) = &value {
                    if date_time && !substring && parse_date_time(text).is_none() {
                        return Err(Error::InvalidFilter(format!(
                            "{} is a dateTime, not {text:?}",
                            attribute_name(&path)
                        )));
                    }
                }
                let equality =
                    matches!(operator, CompareOperator::Equal | CompareOperator::NotEqual);
                let boolean =
                    attribute.is_some_and(|attribute| attribute.r#type == AttributeType::Boolean);
                // Not in RFC 7644: the text "true" or "false", whatever its
                // case, stands for a boolean, as some clients send it so
                // (conformance: filter-a-boolean-with-a-text).
                let value = match value {
                    CompareValue::String(text) if equality && boolean => {
                        match boolean_from_text(&text) {
                            Some(boolean) => CompareValue::Boolean(boolean),
                            None => {
                                return Err(Error::InvalidFilter(format!(
                                    "{} is a boolean, not {text:?}",
                                    attribute_name(&path)
                                )));
                            }
                        }
                    }
                    value => value,
                };
                Filter::Compare {
                    path,
                    operator,
                    value,
                }
            }
        })
    }

    // Returns the definition of the attribute at `path`, or `None` when the
    // schemas do not define it; in strict mode, that is an error.
    fn attribute(
        &self,
        path: &AttributePath,
        scope: Scope<'a>,
    ) -> Result<Option<&'a SchemaAttribute>, Error> {
        let attribute = match scope {
            Scope::Resource => path.resolve(self.core, self.extensions),
            Scope::Values(parent) => {
                parent.and_then(|parent| find_by_name(&parent.sub_attributes, path.name()))
            }
        };
        if self.strict && attribute.is_none() {
            return Err(Error::InvalidFilter(format!(
                "unknown attribute {}",
                attribute_name(path)
            )));
        }
        Ok(attribute)
    }
}

fn attribute_name(path: &AttributePath) -> String {
    match path.sub_attribute() {
        Some(sub_attribute) => format!("{}.{sub_attribute}", path.name()),
        None => path.name().to_owned(),
    }
}

#[cfg(test)]
mod tests;

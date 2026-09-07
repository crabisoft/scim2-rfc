use serde_json::{Map, Value};

use crate::{AttributePath, Error, Returned, Schema, SchemaAttribute};

/// The attributes to return with a resource, from the `attributes` and
/// `excludedAttributes` parameters of a request ([RFC 7644 §3.9]).
///
/// [RFC 7644 §3.9]: https://www.rfc-editor.org/rfc/rfc7644#section-3.9
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Projection {
    selection: Selection,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Selection {
    /// The attributes returned by default.
    #[default]
    Default,
    /// The attributes of the `attributes` parameter.
    Attributes(Vec<AttributePath>),
    /// The attributes returned by default, apart from those of the
    /// `excludedAttributes` parameter.
    Excluded(Vec<AttributePath>),
}

impl Projection {
    /// Creates a projection from the comma-separated lists of the `attributes`
    /// and `excludedAttributes` parameters.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] when both lists are given, and
    /// [`Error::InvalidPath`] when a name is not an attribute path.
    pub fn new(attributes: Option<&str>, excluded_attributes: Option<&str>) -> Result<Self, Error> {
        // An empty list counts as a missing parameter, as an empty array is
        // an unassigned attribute (RFC 7643 §2.5).
        let attributes = paths(attributes.unwrap_or_default())?;
        let excluded_attributes = paths(excluded_attributes.unwrap_or_default())?;
        let selection = match (attributes.is_empty(), excluded_attributes.is_empty()) {
            // RFC 7644 §3.9 makes the two parameters "mutually exclusive".
            (false, false) => {
                return Err(Error::InvalidValue(
                    "attributes and excludedAttributes are mutually exclusive".into(),
                ));
            }
            (false, true) => Selection::Attributes(attributes),
            (true, false) => Selection::Excluded(excluded_attributes),
            (true, true) => Selection::Default,
        };
        Ok(Self { selection })
    }

    /// Returns the representation of a resource with only the attributes to
    /// return.
    pub fn apply(&self, resource: &Value, core: &Schema, extensions: &[Schema]) -> Value {
        let Value::Object(object) = resource else {
            return resource.clone();
        };
        let mut projected = Map::new();
        for (key, value) in object {
            let extension = extensions
                .iter()
                .find(|extension| extension.id.eq_ignore_ascii_case(key));
            let value = match extension {
                Some(extension) => self.project_extension(value, extension, extensions),
                None => {
                    let attribute = AttributePath::parse(key)
                        .ok()
                        .and_then(|path| path.resolve(core, extensions));
                    // RFC 7644 §3.10: the URN of the core schema can be omitted.
                    let names = self.names(key, |uri| {
                        uri.is_none_or(|uri| uri.eq_ignore_ascii_case(&core.id))
                    });
                    self.project_attribute(value, attribute, &names)
                }
            };
            if let Some(value) = value {
                projected.insert(key.clone(), value);
            }
        }
        Value::Object(projected)
    }

    // Projects the object of an extension as a resource of its own: its
    // attributes are named with the URN of the extension.
    fn project_extension(
        &self,
        value: &Value,
        extension: &Schema,
        extensions: &[Schema],
    ) -> Option<Value> {
        let names_whole = self.paths().iter().any(|path| {
            path.extension(extensions)
                .is_some_and(|named| named.id == extension.id)
        });
        let in_extension =
            |uri: Option<&str>| uri.is_some_and(|uri| uri.eq_ignore_ascii_case(&extension.id));
        let names_some = self.paths().iter().any(|path| in_extension(path.uri()));
        match &self.selection {
            Selection::Excluded(_) if names_whole => return None,
            Selection::Attributes(_) if !names_whole && !names_some => return None,
            _ => {}
        }
        let Value::Object(object) = value else {
            return Some(value.clone());
        };
        let mut projected = Map::new();
        for (key, value) in object {
            let attribute = extension
                .attributes
                .iter()
                .find(|attribute| attribute.name.eq_ignore_ascii_case(key));
            let names = match &self.selection {
                Selection::Attributes(_) if names_whole => Names {
                    whole: true,
                    sub_attributes: Vec::new(),
                },
                _ => self.names(key, in_extension),
            };
            if let Some(value) = self.project_attribute(value, attribute, &names) {
                projected.insert(key.clone(), value);
            }
        }
        Some(Value::Object(projected))
    }

    fn project_attribute(
        &self,
        value: &Value,
        attribute: Option<&SchemaAttribute>,
        names: &Names<'_>,
    ) -> Option<Value> {
        // An attribute that no schema defines is returned by default.
        let returned = attribute.map_or(Returned::Default, |attribute| attribute.returned);
        if !self.keeps(returned, names) {
            return None;
        }
        Some(project_values(
            value,
            attribute,
            |name, returned| match returned {
                Returned::Always => true,
                Returned::Never => false,
                Returned::Request => names.has_sub_attribute(name),
                Returned::Default => match &self.selection {
                    Selection::Default => true,
                    Selection::Attributes(_) => names.whole || names.has_sub_attribute(name),
                    Selection::Excluded(_) => !names.has_sub_attribute(name),
                },
            },
        ))
    }

    fn keeps(&self, returned: Returned, names: &Names<'_>) -> bool {
        match (returned, &self.selection) {
            (Returned::Always, _) => true,
            (Returned::Never, _) => false,
            (_, Selection::Default) => returned == Returned::Default,
            (_, Selection::Attributes(_)) => names.whole || !names.sub_attributes.is_empty(),
            (_, Selection::Excluded(_)) => returned == Returned::Default && !names.whole,
        }
    }

    fn paths(&self) -> &[AttributePath] {
        match &self.selection {
            Selection::Default => &[],
            Selection::Attributes(paths) | Selection::Excluded(paths) => paths,
        }
    }

    // Returns how the list of the request names the attribute `key`, among the
    // paths whose schema URI is in scope.
    fn names(&self, key: &str, in_scope: impl Fn(Option<&str>) -> bool) -> Names<'_> {
        let mut names = Names::default();
        for path in self.paths() {
            if !in_scope(path.uri()) || !path.name().eq_ignore_ascii_case(key) {
                continue;
            }
            match path.sub_attribute() {
                Some(sub_attribute) => names.sub_attributes.push(sub_attribute),
                None => names.whole = true,
            }
        }
        names
    }
}

/// How the list of a request names one attribute.
#[derive(Default)]
struct Names<'a> {
    /// The list names the attribute itself.
    whole: bool,
    /// The sub-attributes of the attribute that the list names.
    sub_attributes: Vec<&'a str>,
}

impl Names<'_> {
    fn has_sub_attribute(&self, name: &str) -> bool {
        self.sub_attributes
            .iter()
            .any(|sub_attribute| sub_attribute.eq_ignore_ascii_case(name))
    }
}

// Keeps the sub-attributes of a complex value, or of each complex value of a
// multi-valued attribute, for which `keep` is true.
fn project_values(
    value: &Value,
    attribute: Option<&SchemaAttribute>,
    keep: impl Fn(&str, Returned) -> bool + Copy,
) -> Value {
    match value {
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|value| project_values(value, attribute, keep))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(name, _)| {
                    let returned = attribute
                        .and_then(|attribute| {
                            attribute
                                .sub_attributes
                                .iter()
                                .find(|sub| sub.name.eq_ignore_ascii_case(name))
                        })
                        .map_or(Returned::Default, |sub| sub.returned);
                    keep(name, returned)
                })
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
        ),
        value => value.clone(),
    }
}

// Parses a comma-separated list of attribute names; an empty name is ignored.
fn paths(names: &str) -> Result<Vec<AttributePath>, Error> {
    names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(AttributePath::parse)
        .collect()
}

#[cfg(test)]
mod tests;

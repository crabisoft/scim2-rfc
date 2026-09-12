use crate::resource::common_attributes;
use crate::{Error, Schema, SchemaAttribute};

/// The path of an attribute in a filter or a PATCH operation, such as
/// `name.familyName` ([RFC 7644 §3.10]).
///
/// [RFC 7644 §3.10]: https://www.rfc-editor.org/rfc/rfc7644#section-3.10
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributePath {
    uri: Option<String>,
    name: String,
    sub_attribute: Option<String>,
}

impl AttributePath {
    /// Parses an attribute path.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidPath`] when the text is not an attribute path.
    pub fn parse(text: &str) -> Result<Self, Error> {
        // An attribute name has no colon, and a schema URI can have dots
        // ("2.0"): the last colon ends the URI.
        let (uri, attribute) = match text.rsplit_once(':') {
            Some((uri, attribute)) => (Some(uri.to_owned()), attribute),
            None => (None, text),
        };
        let (name, sub_attribute) = match attribute.split_once('.') {
            Some((name, sub_attribute)) => (name, Some(sub_attribute.to_owned())),
            None => (attribute, None),
        };
        let names_are_valid =
            is_attribute_name(name) && sub_attribute.as_deref().is_none_or(is_attribute_name);
        if !names_are_valid || uri.as_deref() == Some("") {
            return Err(Error::InvalidPath(text.to_owned()));
        }
        Ok(Self {
            uri,
            name: name.to_owned(),
            sub_attribute,
        })
    }

    /// Returns the schema URI before the attribute name, if the path has one.
    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// Returns the name of the attribute.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the name of the sub-attribute, if the path has one.
    pub fn sub_attribute(&self) -> Option<&str> {
        self.sub_attribute.as_deref()
    }

    /// Returns the path of the attribute that holds the sub-attribute, or the
    /// same path if it has no sub-attribute.
    pub(crate) fn parent(&self) -> Self {
        Self {
            sub_attribute: None,
            ..self.clone()
        }
    }

    /// Returns the schema extension that this path names as a whole, such as
    /// `urn:ietf:params:scim:schemas:extension:enterprise:2.0:User`.
    pub fn extension<'a>(&self, extensions: &'a [Schema]) -> Option<&'a Schema> {
        // The parser reads the last part of such a URN ("User") as the name.
        let uri = self.uri.as_deref()?;
        if self.sub_attribute.is_some() {
            return None;
        }
        let whole = format!("{uri}:{}", self.name);
        extensions
            .iter()
            .find(|schema| schema.id.eq_ignore_ascii_case(&whole))
    }

    /// Returns the definition of the attribute at this path, in the core schema
    /// of a resource or in one of its extensions. The comparison of names
    /// ignores case ([RFC 7644 §3.10]).
    ///
    /// [RFC 7644 §3.10]: https://www.rfc-editor.org/rfc/rfc7644#section-3.10
    pub fn resolve<'a>(
        &self,
        core: &'a Schema,
        extensions: &'a [Schema],
    ) -> Option<&'a SchemaAttribute> {
        let schema = match &self.uri {
            Some(uri) => std::iter::once(core)
                .chain(extensions)
                .find(|schema| schema.id.eq_ignore_ascii_case(uri))?,
            None => core,
        };
        let common = match self.uri {
            Some(_) => None,
            None => find_by_name(common_attributes(), &self.name),
        };
        let attribute = match common {
            Some(attribute) => attribute,
            None => find_by_name(&schema.attributes, &self.name)?,
        };
        match &self.sub_attribute {
            Some(sub_attribute) => find_by_name(&attribute.sub_attributes, sub_attribute),
            None => Some(attribute),
        }
    }
}

pub(crate) fn find_by_name<'a>(
    attributes: &'a [SchemaAttribute],
    name: &str,
) -> Option<&'a SchemaAttribute> {
    attributes
        .iter()
        .find(|attribute| attribute.name.eq_ignore_ascii_case(name))
}

// Wider than the ATTRNAME rule of RFC 7644 §3.4.2.2, which has no "$" and
// so cannot name "$ref": any ASCII letter, digit, "$", "-" or "_", anywhere.
fn is_attribute_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_name_character)
}

pub(super) fn is_name_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '$' | '-' | '_')
}

#[cfg(test)]
mod tests;

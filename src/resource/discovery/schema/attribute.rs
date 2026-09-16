/// An attribute of a schema, with its characteristics ([RFC 7643 §7]).
///
/// The reader gives a missing characteristic its default value of
/// [RFC 7643 §2.2], or an empty value when that section gives none.
///
/// [RFC 7643 §2.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.2
/// [RFC 7643 §7]: https://www.rfc-editor.org/rfc/rfc7643#section-7
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SchemaAttribute {
    /// The name of the attribute.
    #[serde(default)]
    pub name: String,
    /// The data type of the attribute.
    #[serde(default)]
    pub r#type: AttributeType,
    /// Whether the attribute has several values.
    #[serde(default)]
    pub multi_valued: bool,
    /// The description of the attribute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether a resource must have the attribute.
    #[serde(default)]
    pub required: bool,
    /// The values that the service provider expects, such as `work` or `home`
    /// for the type of an email. An empty list and a missing list both mean
    /// that the attribute has no canonical values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_values: Option<Vec<String>>,
    /// Whether the comparison of two values is case-sensitive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub case_exact: Option<bool>,
    /// When the attribute can be changed.
    #[serde(default)]
    pub mutability: Mutability,
    /// When a response returns the attribute.
    #[serde(default)]
    pub returned: Returned,
    /// The scope in which a value must be unique.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uniqueness: Option<Uniqueness>,
    /// The types of resource that a reference attribute can point to, such as
    /// `User` or `external`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_types: Vec<String>,
    /// The sub-attributes of a complex attribute.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_attributes: Vec<SchemaAttribute>,
    /// The members that this crate does not model.
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, serde_json::Value>,
}

impl SchemaAttribute {
    /// Creates a single-valued string attribute with the default characteristics
    /// of [RFC 7643 §2.2].
    ///
    /// [RFC 7643 §2.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.2
    pub fn string(name: &str, description: &str) -> Self {
        Self {
            name: name.to_owned(),
            r#type: AttributeType::String,
            multi_valued: false,
            description: Some(description.to_owned()),
            required: false,
            canonical_values: None,
            case_exact: Some(false),
            mutability: Mutability::ReadWrite,
            returned: Returned::Default,
            uniqueness: Some(Uniqueness::None),
            reference_types: Vec::new(),
            sub_attributes: Vec::new(),
            extensions: serde_json::Map::new(),
        }
    }

    /// Creates a single-valued boolean attribute. A boolean has no case
    /// sensitivity and no uniqueness ([RFC 7643 §2.3.2]).
    ///
    /// [RFC 7643 §2.3.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.2
    pub fn boolean(name: &str, description: &str) -> Self {
        Self {
            r#type: AttributeType::Boolean,
            case_exact: None,
            uniqueness: None,
            ..Self::string(name, description)
        }
    }

    /// Creates a single-valued complex attribute from its sub-attributes. A
    /// complex attribute has no uniqueness ([RFC 7643 §2.3.8]).
    ///
    /// [RFC 7643 §2.3.8]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.8
    pub fn complex(name: &str, description: &str, sub_attributes: Vec<SchemaAttribute>) -> Self {
        Self {
            r#type: AttributeType::Complex,
            case_exact: None,
            uniqueness: None,
            sub_attributes,
            ..Self::string(name, description)
        }
    }

    /// Creates a single-valued reference attribute, with the types of resource
    /// that it can point to.
    pub fn reference(name: &str, description: &str, reference_types: &[&str]) -> Self {
        Self {
            r#type: AttributeType::Reference,
            reference_types: reference_types.iter().map(|&t| t.to_owned()).collect(),
            ..Self::string(name, description)
        }
    }

    /// Creates a single-valued integer attribute. An integer has no case
    /// sensitivity ([RFC 7643 §2.3.4]).
    ///
    /// [RFC 7643 §2.3.4]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.4
    pub fn integer(name: &str, description: &str) -> Self {
        Self {
            r#type: AttributeType::Integer,
            case_exact: None,
            ..Self::string(name, description)
        }
    }

    /// Creates a single-valued decimal attribute. A decimal has no case
    /// sensitivity ([RFC 7643 §2.3.3]).
    ///
    /// [RFC 7643 §2.3.3]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.3
    pub fn decimal(name: &str, description: &str) -> Self {
        Self {
            r#type: AttributeType::Decimal,
            ..Self::integer(name, description)
        }
    }

    /// Creates a single-valued date and time attribute. A date and time has no
    /// case sensitivity and no uniqueness ([RFC 7643 §2.3.5]).
    ///
    /// [RFC 7643 §2.3.5]: https://www.rfc-editor.org/rfc/rfc7643#section-2.3.5
    pub fn date_time(name: &str, description: &str) -> Self {
        Self {
            r#type: AttributeType::DateTime,
            uniqueness: None,
            ..Self::integer(name, description)
        }
    }

    /// Creates a single-valued binary attribute, whose value is base64 encoded.
    pub fn binary(name: &str, description: &str) -> Self {
        Self {
            r#type: AttributeType::Binary,
            ..Self::string(name, description)
        }
    }
}

/// The data type of an attribute. The default is `string` ([RFC 7643 §2.2]).
///
/// [RFC 7643 §2.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum AttributeType {
    /// A sequence of zero or more Unicode characters.
    #[default]
    String,
    /// The literal `true` or `false`.
    Boolean,
    /// A real number with at least one digit on each side of the period.
    Decimal,
    /// A whole number, without a fractional or exponent part.
    Integer,
    /// A date and a time, as an `xsd:dateTime` value.
    DateTime,
    /// The URI of a resource.
    Reference,
    /// Arbitrary binary data, encoded in base64.
    Binary,
    /// A composition of simple sub-attributes.
    Complex,
}

/// When an attribute can be changed. The default is `readWrite` ([RFC 7643 §2.2]).
///
/// [RFC 7643 §2.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Mutability {
    /// The attribute cannot be changed.
    ReadOnly,
    /// The attribute can be read and changed at any time.
    #[default]
    ReadWrite,
    /// The attribute can be set when the resource is created or replaced, and never changed.
    Immutable,
    /// The attribute can be changed at any time, and is never returned.
    WriteOnly,
}

/// When a response returns an attribute. The default is `default` ([RFC 7643 §2.2]).
///
/// [RFC 7643 §2.2]: https://www.rfc-editor.org/rfc/rfc7643#section-2.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Returned {
    /// The attribute is returned, whatever the `attributes` parameter.
    Always,
    /// The attribute is never returned.
    Never,
    /// The attribute is returned unless the request names other attributes.
    #[default]
    Default,
    /// The attribute is returned only if the request names it or changes it.
    Request,
}

/// The scope in which a value of an attribute must be unique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Uniqueness {
    /// The value is not intended to be unique.
    None,
    /// The value is intended to be unique within the endpoint or the tenant.
    Server,
    /// The value is intended to be unique across all service providers.
    Global,
}

#[cfg(test)]
mod tests;

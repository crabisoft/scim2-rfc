//! The `schemas` attribute of a resource ([RFC 7643 §3]).
//!
//! [RFC 7643 §3]: https://www.rfc-editor.org/rfc/rfc7643#section-3

pub(crate) const USER_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
pub(crate) const GROUP_SCHEMA: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
pub(crate) const ENTERPRISE_USER_SCHEMA: &str =
    "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

/// A resource with the `schemas` attribute in front of its other attributes.
#[derive(serde::Serialize)]
pub(crate) struct WithSchemas<'a, T> {
    pub(crate) schemas: Vec<&'a str>,
    #[serde(flatten)]
    pub(crate) attributes: T,
}

/// Returns the URNs of the extensions in the attributes that a resource
/// does not model.
pub(crate) fn extension_schemas(
    extensions: &serde_json::Map<String, serde_json::Value>,
) -> impl Iterator<Item = &str> {
    // RFC 7643 §3: the attributes of an extension are in a container named
    // by the URN of the extension.
    extensions
        .keys()
        .filter(|key| key.starts_with("urn:"))
        .map(String::as_str)
}

/// Checks the `schemas` attribute that a resource was read with: when present
/// and not empty, it lists the core schema of the resource.
pub(crate) fn check_schemas(read: Option<&serde_json::Value>, core: &str) -> Result<(), String> {
    // Not in RFC 7643, which makes "schemas" REQUIRED (§3): a resource read
    // without it, or with an empty one, is accepted, and the writer computes
    // it (conformance: create-without-schemas).
    match read {
        None => Ok(()),
        Some(serde_json::Value::Array(schemas))
            if schemas.is_empty() || schemas.iter().any(|schema| schema.as_str() == Some(core)) =>
        {
            Ok(())
        }
        Some(_) => Err(format!("schemas must list {core}")),
    }
}

/// Reads the `schemas` attribute of a resource whose only schema is `core`,
/// and checks it as [`check_schemas`] does.
pub(crate) fn read_core_schema<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
    core: &'static str,
) -> Result<[&'static str; 1], D::Error> {
    let read = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    check_schemas(Some(&read), core).map_err(serde::de::Error::custom)?;
    Ok([core])
}

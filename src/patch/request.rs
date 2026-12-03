use serde_json::{Map, Value};

use super::PatchPath;
use crate::Error;

const PATCH_OP_SCHEMA: &str = "urn:ietf:params:scim:api:messages:2.0:PatchOp";

/// A PATCH request: the operations to apply to a resource, in order
/// ([RFC 7644 §3.5.2]).
///
/// A request comes from the JSON body of a PATCH, with `try_from`.
///
/// # Examples
///
/// ```
/// use scim2_rfc::{Error, PatchRequest, PatchVerb};
/// use serde_json::json;
///
/// let patch = PatchRequest::try_from(json!({
///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
///     "Operations": [{"op": "Replace", "path": "active", "value": false}]
/// }))?;
/// assert_eq!(patch.operations[0].verb, PatchVerb::Replace);
///
/// let error = PatchRequest::try_from(json!({"Operations": []})).unwrap_err();
/// assert!(matches!(error, Error::InvalidPatch(_)));
/// # Ok::<(), Error>(())
/// ```
///
/// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PatchRequest {
    /// The operations, in the order to apply them.
    pub operations: Vec<PatchOperation>,
}

/// One operation of a PATCH request.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PatchOperation {
    /// What the operation does.
    pub verb: PatchVerb,
    /// The target of the operation, if the request gives one.
    pub path: Option<PatchPath>,
    /// The value of the operation, if the request gives one.
    pub value: Option<Value>,
}

/// What a PATCH operation does, its `op`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatchVerb {
    /// `add`: adds a value ([RFC 7644 §3.5.2.1]).
    ///
    /// [RFC 7644 §3.5.2.1]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2.1
    Add,
    /// `remove`: removes a value ([RFC 7644 §3.5.2.2]).
    ///
    /// [RFC 7644 §3.5.2.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2.2
    Remove,
    /// `replace`: replaces a value ([RFC 7644 §3.5.2.3]).
    ///
    /// [RFC 7644 §3.5.2.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2.3
    Replace,
}

impl TryFrom<Value> for PatchRequest {
    type Error = Error;

    fn try_from(body: Value) -> Result<Self, Self::Error> {
        let Value::Object(body) = body else {
            return Err(Error::InvalidPatch(
                "a PATCH request is a JSON object".into(),
            ));
        };
        // RFC 7644 §3.5.2: the body "MUST contain the "schemas" attribute with
        // the URI value of "urn:ietf:params:scim:api:messages:2.0:PatchOp"".
        let has_schema = member(&body, "schemas")
            .and_then(Value::as_array)
            .is_some_and(|schemas| schemas.iter().any(|schema| schema == PATCH_OP_SCHEMA));
        if !has_schema {
            return Err(Error::InvalidPatch(format!(
                "a PATCH request has the schema {PATCH_OP_SCHEMA}"
            )));
        }
        // RFC 7644 §3.5.2: "an array of one or more PATCH operations".
        let operations = match member(&body, "Operations") {
            None => Vec::new(),
            Some(Value::Array(operations)) => {
                operations.iter().map(operation).collect::<Result<_, _>>()?
            }
            Some(_) => {
                return Err(Error::InvalidPatch("Operations is an array".into()));
            }
        };
        if operations.is_empty() {
            return Err(Error::InvalidValue(
                "a PATCH request has one or more operations".into(),
            ));
        }
        Ok(Self { operations })
    }
}

fn operation(operation: &Value) -> Result<PatchOperation, Error> {
    let Value::Object(operation) = operation else {
        return Err(Error::InvalidPatch(
            "a PATCH operation is a JSON object".into(),
        ));
    };
    // Not in RFC 7644, which writes "add", "remove" and "replace" (§3.5.2):
    // some clients capitalize them ("Replace"), so the case is ignored
    // (conformance: patch-op-whatever-its-case).
    let op = member(operation, "op").and_then(Value::as_str);
    let verb = match op.map(str::to_ascii_lowercase).as_deref() {
        Some("add") => PatchVerb::Add,
        Some("remove") => PatchVerb::Remove,
        Some("replace") => PatchVerb::Replace,
        _ => return Err(Error::InvalidPatch(format!("unknown op {op:?}"))),
    };
    let path = member(operation, "path")
        .and_then(Value::as_str)
        .map(crate::filter::patch_path)
        .transpose()?;
    Ok(PatchOperation {
        verb,
        path,
        value: member(operation, "value").cloned(),
    })
}

// RFC 7643 §2.1: "Attribute names are case insensitive".
fn member<'a>(object: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    object
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests;

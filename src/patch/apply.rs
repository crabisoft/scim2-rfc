use serde_json::{Map, Value};

use super::{PatchOperation, PatchPath, PatchRequest, PatchVerb};
use crate::date_time::parse_date_time;
use crate::filter::find_by_name;
use crate::resource::boolean_from_text;
use crate::{AttributePath, AttributeType, Error, Filter, Mutability, Schema, SchemaAttribute};

impl PatchRequest {
    /// Applies the operations, in order, to the representation of a resource,
    /// and returns the result. The operations are atomic: an error leaves the
    /// resource as it was ([RFC 7644 §3.5.2]).
    ///
    /// # Errors
    ///
    /// Returns the error of the first operation that cannot apply.
    ///
    /// # Examples
    ///
    /// ```
    /// use scim2_rfc::{Error, PatchRequest, ResourceDefinition};
    /// use serde_json::json;
    ///
    /// let users = ResourceDefinition::user();
    /// let user = json!({"id": "2819c223", "userName": "bjensen", "active": true});
    ///
    /// let patch = PatchRequest::try_from(json!({
    ///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
    ///     "Operations": [{"op": "add", "path": "name.givenName", "value": "Barbara"}]
    /// }))?;
    /// let patched = patch.apply(&user, users.core(), users.extensions())?;
    /// assert_eq!(patched["name"]["givenName"], "Barbara");
    ///
    /// let patch = PatchRequest::try_from(json!({
    ///     "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
    ///     "Operations": [{"op": "remove", "path": "userName"}]
    /// }))?;
    /// let error = patch.apply(&user, users.core(), users.extensions()).unwrap_err();
    /// assert!(matches!(error, Error::Mutability(_)));
    /// # Ok::<(), Error>(())
    /// ```
    ///
    /// [RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
    pub fn apply(
        &self,
        resource: &Value,
        core: &Schema,
        extensions: &[Schema],
    ) -> Result<Value, Error> {
        let Value::Object(mut object) = resource.clone() else {
            return Err(Error::InvalidValue("a resource is a JSON object".into()));
        };
        let applier = Applier { core, extensions };
        for operation in &self.operations {
            applier.apply(&mut object, operation)?;
        }
        Ok(Value::Object(object))
    }
}

struct Applier<'a> {
    core: &'a Schema,
    extensions: &'a [Schema],
}

impl Applier<'_> {
    fn apply(
        &self,
        object: &mut Map<String, Value>,
        operation: &PatchOperation,
    ) -> Result<(), Error> {
        if let Some(extension) = self.whole_extension(operation) {
            return self.apply_to_extension(object, operation, extension);
        }
        self.check_target(operation)?;
        let Some(extension) = self.extension_of(operation) else {
            return self.apply_in(object, operation);
        };
        // The attributes of an extension are in its own object.
        let name = key(object, &extension.id, None);
        if operation.verb == PatchVerb::Remove && !object.contains_key(&name) {
            return Ok(());
        }
        let entry = object
            .entry(name.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(holder) = entry else {
            return Err(Error::InvalidValue(format!("{name} is a JSON object")));
        };
        self.apply_in(holder, operation)?;
        // RFC 7643 §3: "schemas" lists the schemas of the attributes present,
        // and RFC 7644 §3.5.2 adds the URN of an extension that gets an
        // attribute.
        let present = !holder.is_empty();
        if !present {
            object.remove(&name);
        }
        set_schema(object, &extension.id, present);
        Ok(())
    }

    // Returns the extension that the path of the operation names as a whole,
    // such as "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".
    fn whole_extension(&self, operation: &PatchOperation) -> Option<&Schema> {
        match &operation.path {
            Some(PatchPath::Attribute(path)) => path.extension(self.extensions),
            _ => None,
        }
    }

    // Not in RFC 7644, whose PATH rule names an attribute (§3.5.2, "attrPath"
    // of §3.4.2.2): a path that names a whole extension targets its
    // attributes, as some clients send it. An add or a replace acts as the
    // same operation without path, whose value holds the extension under its
    // URN (§3.5.2.1, §3.5.2.3); a remove removes each attribute of the
    // extension (conformance: patch-a-whole-extension-that-the-path-names).
    fn apply_to_extension(
        &self,
        object: &mut Map<String, Value>,
        operation: &PatchOperation,
        extension: &Schema,
    ) -> Result<(), Error> {
        if operation.verb == PatchVerb::Remove {
            let names: Vec<String> =
                match existing_key(object, &extension.id).and_then(|name| object.get(&name)) {
                    Some(Value::Object(attributes)) => attributes.keys().cloned().collect(),
                    _ => Vec::new(),
                };
            for name in names {
                let path = AttributePath::parse(&format!("{}:{name}", extension.id))?;
                let remove = PatchOperation {
                    verb: PatchVerb::Remove,
                    path: Some(PatchPath::Attribute(path)),
                    value: None,
                };
                self.apply(object, &remove)?;
            }
            return Ok(());
        }
        let Some(value @ Value::Object(_)) = &operation.value else {
            return Err(Error::InvalidValue(format!(
                "the value of {} is a JSON object of its attributes",
                extension.id
            )));
        };
        let mut attributes = Map::new();
        attributes.insert(extension.id.clone(), value.clone());
        let without_path = PatchOperation {
            verb: operation.verb,
            path: None,
            value: Some(Value::Object(attributes)),
        };
        self.apply(object, &without_path)
    }

    // RFC 7644 §3.5.2 and Table 9 of §3.12: a path that names no attribute
    // of the schemas is "invalid", and gets "invalidPath".
    fn check_target(&self, operation: &PatchOperation) -> Result<(), Error> {
        let defined = |path: &AttributePath| path.resolve(self.core, self.extensions);
        let is_defined = match &operation.path {
            Some(
                PatchPath::Attribute(path)
                | PatchPath::Expression(Filter::Present(path) | Filter::Compare { path, .. }),
            ) => defined(path).is_some(),
            None | Some(PatchPath::Expression(_)) => true,
            Some(PatchPath::Values {
                path,
                sub_attribute,
                ..
            }) => defined(path).is_some_and(|attribute| {
                sub_attribute.as_ref().is_none_or(|sub_attribute| {
                    find_by_name(&attribute.sub_attributes, sub_attribute).is_some()
                })
            }),
        };
        if is_defined {
            return Ok(());
        }
        Err(Error::InvalidPath(
            "the path names no attribute of the schemas of the resource".into(),
        ))
    }

    // Returns the extension whose URN prefixes the path of the operation.
    fn extension_of(&self, operation: &PatchOperation) -> Option<&Schema> {
        let path = match operation.path.as_ref()? {
            PatchPath::Attribute(path) | PatchPath::Values { path, .. } => path,
            PatchPath::Expression(Filter::Present(path) | Filter::Compare { path, .. }) => path,
            PatchPath::Expression(_) => return None,
        };
        let uri = path.uri()?;
        self.extensions
            .iter()
            .find(|extension| extension.id.eq_ignore_ascii_case(uri))
    }

    fn apply_in(
        &self,
        object: &mut Map<String, Value>,
        operation: &PatchOperation,
    ) -> Result<(), Error> {
        // RFC 7643 §2.5: "Assigning an attribute with the value "null" …
        // has the effect of making the attribute "unassigned"".
        let unassigned;
        let operation = match (&operation.path, &operation.value) {
            (
                Some(
                    PatchPath::Attribute(_)
                    | PatchPath::Values {
                        sub_attribute: Some(_),
                        ..
                    },
                ),
                Some(Value::Null),
            ) => {
                unassigned = PatchOperation {
                    verb: PatchVerb::Remove,
                    value: None,
                    ..operation.clone()
                };
                &unassigned
            }
            _ => operation,
        };
        self.check_mutability(object, operation)?;
        let operation = &self.conform(object, operation)?;
        let name = operation.path.as_ref().and_then(|path| match path {
            PatchPath::Attribute(path) | PatchPath::Values { path, .. } => {
                existing_key(object, path.name())
            }
            PatchPath::Expression(_) => None,
        });
        let primaries = name
            .as_deref()
            .map(|name| primaries(object, name))
            .unwrap_or_default();
        self.change(object, operation)?;
        if let Some(name) = name {
            keep_one_primary(object, &name, &primaries);
        }
        Ok(())
    }

    fn change(
        &self,
        object: &mut Map<String, Value>,
        operation: &PatchOperation,
    ) -> Result<(), Error> {
        match (operation.verb, &operation.path) {
            (PatchVerb::Add | PatchVerb::Replace, Some(PatchPath::Attribute(path))) => {
                // RFC 7644 §3.5.2.1: the operation "MUST contain a "value"
                // member"; §3.5.2.3 replaces with it.
                let value = operation.value.clone().ok_or_else(|| {
                    Error::InvalidValue("an add or replace operation has a value".into())
                })?;
                let parent = path.parent().resolve(self.core, self.extensions);
                let name = key(object, path.name(), parent.map(|a| a.name.as_str()));
                let Some(sub_attribute) = path.sub_attribute() else {
                    let multi_valued = parent.map_or_else(
                        || object.get(&name).is_some_and(Value::is_array),
                        |attribute| attribute.multi_valued,
                    );
                    if operation.verb == PatchVerb::Add && multi_valued {
                        // RFC 7644 §3.5.2.1: "If the target location specifies a
                        // multi-valued attribute, a new value is added".
                        append(object.entry(name).or_insert(Value::Null), value);
                    } else {
                        object.insert(name, value);
                    }
                    return Ok(());
                };
                // RFC 7644 §3.5.2.1: "If the target location does not exist,
                // the attribute and value are added".
                let entry = object.entry(name).or_insert(Value::Null);
                if entry.is_null() {
                    *entry = Value::Object(Map::new());
                }
                let Value::Object(holder) = entry else {
                    return Err(Error::InvalidPath(format!(
                        "{} holds no sub-attributes",
                        path.name()
                    )));
                };
                let attribute = path.resolve(self.core, self.extensions);
                let sub_name = key(holder, sub_attribute, attribute.map(|a| a.name.as_str()));
                holder.insert(sub_name, value);
                Ok(())
            }
            // RFC 7644 §3.5.2.1 and §3.5.2.3: without a path, the value holds
            // the attributes to add or replace. A key can be a path, such as
            // "name.givenName", as some clients send it.
            (PatchVerb::Add | PatchVerb::Replace, None) => {
                let Some(Value::Object(attributes)) = &operation.value else {
                    return Err(Error::InvalidValue(
                        "without a path, the value is a JSON object of attributes".into(),
                    ));
                };
                for (name, value) in attributes {
                    let path = AttributePath::parse(name)?;
                    // A whole extension holds attributes named with its URN.
                    if let (Some(extension), Value::Object(fields)) =
                        (path.extension(self.extensions), value)
                    {
                        for (field, value) in fields {
                            let path = AttributePath::parse(&format!("{}:{field}", extension.id))?;
                            let operation = PatchOperation {
                                verb: operation.verb,
                                path: Some(PatchPath::Attribute(path)),
                                value: Some(value.clone()),
                            };
                            self.apply(object, &operation)?;
                        }
                        continue;
                    }
                    let operation = PatchOperation {
                        verb: operation.verb,
                        path: Some(PatchPath::Attribute(path)),
                        value: Some(value.clone()),
                    };
                    self.apply(object, &operation)?;
                }
                Ok(())
            }
            // RFC 7644 §3.5.2.2: "If "path" is unspecified, the operation
            // fails with HTTP status code 400 and a "scimType" error code of
            // "noTarget"".
            (PatchVerb::Remove, None) => {
                Err(Error::NoTarget("a remove operation needs a path".into()))
            }
            (PatchVerb::Remove, Some(PatchPath::Attribute(path))) => {
                let Some(name) = existing_key(object, path.name()) else {
                    return Ok(());
                };
                let Some(sub_attribute) = path.sub_attribute() else {
                    // Not in RFC 7644, which reads a remove without filter as
                    // the removal of every value: a remove with a value removes
                    // only the values it lists, as some clients send it
                    // (conformance: patch-remove-the-members-that-the-value-lists).
                    if let (Some(listed), Some(Value::Array(values))) =
                        (&operation.value, object.get_mut(&name))
                    {
                        let listed = match listed {
                            Value::Array(listed) => listed.as_slice(),
                            listed => std::slice::from_ref(listed),
                        };
                        values.retain(|value| !listed.iter().any(|item| is_listed(value, item)));
                        if values.is_empty() {
                            object.remove(&name);
                        }
                        return Ok(());
                    }
                    object.remove(&name);
                    return Ok(());
                };
                if let Some(Value::Object(holder)) = object.get_mut(&name) {
                    if let Some(sub_name) = existing_key(holder, sub_attribute) {
                        holder.remove(&sub_name);
                    }
                    // A complex attribute with no sub-attribute left is
                    // unassigned.
                    if holder.is_empty() {
                        object.remove(&name);
                    }
                }
                Ok(())
            }
            (
                PatchVerb::Remove,
                Some(PatchPath::Values {
                    path,
                    filter,
                    sub_attribute: None,
                }),
            ) => {
                let attribute = path.resolve(self.core, self.extensions);
                let sub_attributes = attribute.map_or(&[][..], |a| &a.sub_attributes[..]);
                let Some(name) = existing_key(object, path.name()) else {
                    return Ok(());
                };
                if let Some(Value::Array(values)) = object.get_mut(&name) {
                    // RFC 7644 §3.5.2.2: "the matching records are removed".
                    values.retain(|value| !filter.matches_record(value, sub_attributes));
                    // "If the complex multi-valued attribute has no remaining
                    // records, the attribute SHALL be considered unassigned."
                    if values.is_empty() {
                        object.remove(&name);
                    }
                }
                Ok(())
            }
            (
                PatchVerb::Remove,
                Some(PatchPath::Values {
                    path,
                    filter,
                    sub_attribute: Some(sub_attribute),
                }),
            ) => {
                let attribute = path.resolve(self.core, self.extensions);
                let sub_attributes = attribute.map_or(&[][..], |a| &a.sub_attributes[..]);
                let Some(name) = existing_key(object, path.name()) else {
                    return Ok(());
                };
                if let Some(Value::Array(values)) = object.get_mut(&name) {
                    for value in values.iter_mut() {
                        if !filter.matches_record(value, sub_attributes) {
                            continue;
                        }
                        if let Value::Object(record) = value {
                            if let Some(sub_name) = existing_key(record, sub_attribute) {
                                record.remove(&sub_name);
                            }
                        }
                    }
                }
                Ok(())
            }
            (
                PatchVerb::Add | PatchVerb::Replace,
                Some(PatchPath::Values {
                    path,
                    filter,
                    sub_attribute,
                }),
            ) => {
                let value = operation.value.clone().ok_or_else(|| {
                    Error::InvalidValue("an add or replace operation has a value".into())
                })?;
                if operation.verb == PatchVerb::Add && sub_attribute.is_none() && !value.is_object()
                {
                    return Err(Error::InvalidValue(
                        "an add to complex values is a JSON object of sub-attributes".into(),
                    ));
                }
                let attribute = path.resolve(self.core, self.extensions);
                let sub_attributes = attribute.map_or(&[][..], |a| &a.sub_attributes[..]);
                let mut matched = false;
                let values =
                    existing_key(object, path.name()).and_then(|name| object.get_mut(&name));
                if let Some(Value::Array(values)) = values {
                    for record in values.iter_mut() {
                        if !filter.matches_record(record, sub_attributes) {
                            continue;
                        }
                        matched = true;
                        // RFC 7644 §3.5.2.3: "all matching record values SHALL
                        // be replaced", or their sub-attribute.
                        match (sub_attribute, &mut *record) {
                            // RFC 7644 §3.5.2.1: an add to a complex value brings
                            // "a set of sub-attributes".
                            (None, Value::Object(fields)) if operation.verb == PatchVerb::Add => {
                                if let Value::Object(additions) = &value {
                                    for (sub_name, sub_value) in additions {
                                        let definition = find_by_name(sub_attributes, sub_name)
                                            .map(|a| a.name.as_str());
                                        let sub_name = key(fields, sub_name, definition);
                                        fields.insert(sub_name, sub_value.clone());
                                    }
                                }
                            }
                            (None, record) => *record = value.clone(),
                            (Some(sub_attribute), Value::Object(fields)) => {
                                let definition = find_by_name(sub_attributes, sub_attribute)
                                    .map(|a| a.name.as_str());
                                let sub_name = key(fields, sub_attribute, definition);
                                fields.insert(sub_name, value.clone());
                            }
                            (Some(_), _) => {}
                        }
                    }
                }
                // RFC 7644 §3.5.2.3: when "no record match was made", the
                // operation fails with "noTarget". An add does the same: RFC
                // 7644 does not say that it creates the value.
                if !matched {
                    return Err(Error::NoTarget(format!(
                        "no value of {} matches the filter",
                        path.name()
                    )));
                }
                Ok(())
            }
            // Erratum 7122 of RFC 7644: a comparison path selects the simple
            // values to remove, such as `schemas eq "urn:…"`.
            (PatchVerb::Remove, Some(PatchPath::Expression(filter))) => {
                let (Filter::Present(path) | Filter::Compare { path, .. }) = filter else {
                    return Err(Error::InvalidPath(
                        "a comparison path names one attribute".into(),
                    ));
                };
                let attribute = path.resolve(self.core, self.extensions);
                let Some(name) = existing_key(object, path.name()) else {
                    return Ok(());
                };
                if let Some(Value::Array(values)) = object.get_mut(&name) {
                    values.retain(|value| !filter.matches_value(value, attribute));
                    if values.is_empty() {
                        object.remove(&name);
                    }
                }
                Ok(())
            }
            (PatchVerb::Add | PatchVerb::Replace, Some(PatchPath::Expression(_))) => Err(
                Error::InvalidPath("a comparison path only selects values to remove".into()),
            ),
        }
    }
}

impl Applier<'_> {
    // RFC 7644 §3.5.2: "a client MUST NOT modify an attribute that has
    // mutability "readOnly" or "immutable". However, a client MAY "add" a value
    // to an "immutable" attribute if the attribute had no previous value."
    // §3.5.2.2: removing a required attribute fails with "mutability".
    fn check_mutability(
        &self,
        object: &Map<String, Value>,
        operation: &PatchOperation,
    ) -> Result<(), Error> {
        let Some((attribute, has_value, whole)) = self.target(object, operation.path.as_ref())
        else {
            return Ok(());
        };
        let refused = match attribute.mutability {
            Mutability::ReadOnly => true,
            Mutability::Immutable => operation.verb != PatchVerb::Add || has_value,
            _ => false,
        };
        if refused {
            return Err(Error::Mutability(format!(
                "{} cannot be changed",
                attribute.name
            )));
        }
        // A remove with a value removes only the values it lists.
        let removes_all = operation.verb == PatchVerb::Remove && operation.value.is_none();
        if removes_all && whole && attribute.required {
            return Err(Error::Mutability(format!("{} is required", attribute.name)));
        }
        Ok(())
    }

    // RFC 7644 §3.5.2: "Each operation against an attribute MUST be
    // compatible with the attribute's mutability and schema". Returns the
    // operation with its value made to conform.
    fn conform(
        &self,
        object: &Map<String, Value>,
        operation: &PatchOperation,
    ) -> Result<PatchOperation, Error> {
        let (Some((attribute, _, whole)), Some(value)) = (
            self.target(object, operation.path.as_ref()),
            &operation.value,
        ) else {
            return Ok(operation.clone());
        };
        if operation.verb == PatchVerb::Remove {
            return Ok(operation.clone());
        }
        let value = if whole {
            conform_attribute(value, attribute)?
        } else {
            conform(value, attribute)?
        };
        Ok(PatchOperation {
            value: Some(value),
            ..operation.clone()
        })
    }

    // Returns the definition of the attribute that a path changes, whether it
    // has a value, and whether the path names the whole attribute.
    fn target(
        &self,
        object: &Map<String, Value>,
        path: Option<&PatchPath>,
    ) -> Option<(&SchemaAttribute, bool, bool)> {
        match path? {
            PatchPath::Attribute(path) => {
                let attribute = path.resolve(self.core, self.extensions)?;
                let parent = existing_key(object, path.name()).and_then(|name| object.get(&name));
                let value = match path.sub_attribute() {
                    Some(sub_attribute) => parent.and_then(Value::as_object).and_then(|holder| {
                        existing_key(holder, sub_attribute).and_then(|key| holder.get(&key))
                    }),
                    None => parent,
                };
                Some((
                    attribute,
                    value.is_some_and(|v| !v.is_null()),
                    path.sub_attribute().is_none(),
                ))
            }
            PatchPath::Values {
                path,
                filter,
                sub_attribute,
            } => {
                let attribute = path.resolve(self.core, self.extensions)?;
                let Some(sub_attribute) = sub_attribute else {
                    return Some((attribute, true, false));
                };
                let definition = find_by_name(&attribute.sub_attributes, sub_attribute)?;
                let values = existing_key(object, path.name()).and_then(|name| object.get(&name));
                let has_value = values.and_then(Value::as_array).is_some_and(|values| {
                    values.iter().any(|record| {
                        filter.matches_record(record, &attribute.sub_attributes)
                            && record
                                .as_object()
                                .and_then(|fields| existing_key(fields, sub_attribute))
                                .is_some()
                    })
                });
                Some((definition, has_value, false))
            }
            PatchPath::Expression(filter) => {
                let (Filter::Present(path) | Filter::Compare { path, .. }) = filter else {
                    return None;
                };
                Some((path.resolve(self.core, self.extensions)?, true, false))
            }
        }
    }
}

// Returns the value of a whole attribute made to conform: an array of values
// when the attribute is multi-valued, one value otherwise.
fn conform_attribute(value: &Value, attribute: &SchemaAttribute) -> Result<Value, Error> {
    match value {
        Value::Array(values) if attribute.multi_valued => Ok(Value::Array(
            values
                .iter()
                .map(|value| conform(value, attribute))
                .collect::<Result<_, _>>()?,
        )),
        value => conform(value, attribute),
    }
}

// Returns one value of an attribute made to conform to its type, or an error
// when the type does not accept it. RFC 7643 §2.5: null makes an attribute
// unassigned, whatever its type.
fn conform(value: &Value, attribute: &SchemaAttribute) -> Result<Value, Error> {
    let refuse = || {
        Err(Error::InvalidValue(format!(
            "{value} is not a value of {}",
            attribute.name
        )))
    };
    match (attribute.r#type, value) {
        (_, Value::Null) => Ok(Value::Null),
        // Not in RFC 7644: the text "true" or "false", whatever its case,
        // stands for a boolean, as some clients send it so (conformance:
        // patch-a-boolean-with-a-text).
        (AttributeType::Boolean, Value::String(text)) => match boolean_from_text(text) {
            Some(boolean) => Ok(Value::Bool(boolean)),
            None => refuse(),
        },
        // RFC 7643 §2.3.5: the value is an xsd:dateTime.
        (AttributeType::DateTime, Value::String(text)) if parse_date_time(text).is_some() => {
            Ok(value.clone())
        }
        (AttributeType::Boolean, Value::Bool(_))
        | (
            AttributeType::String | AttributeType::Reference | AttributeType::Binary,
            Value::String(_),
        )
        | (AttributeType::Decimal, Value::Number(_)) => Ok(value.clone()),
        // Each sub-attribute conforms to its own type. RFC 7644 §3.5.2: an
        // operation "MUST be compatible with the attribute's … schema", so a
        // sub-attribute that the schema does not define gets "invalidValue".
        (AttributeType::Complex, Value::Object(fields)) => {
            let mut conformed = Map::new();
            for (name, value) in fields {
                let Some(sub_attribute) = find_by_name(&attribute.sub_attributes, name) else {
                    return Err(Error::InvalidValue(format!(
                        "{name} is not a sub-attribute of {}",
                        attribute.name
                    )));
                };
                conformed.insert(name.clone(), conform_attribute(value, sub_attribute)?);
            }
            Ok(Value::Object(conformed))
        }
        (AttributeType::Integer, Value::Number(number)) if number.is_i64() || number.is_u64() => {
            Ok(value.clone())
        }
        _ => refuse(),
    }
}

// Adds `uri` to the "schemas" of a resource, or removes it.
fn set_schema(object: &mut Map<String, Value>, uri: &str, present: bool) {
    let name = key(object, "schemas", None);
    let entry = object
        .entry(name)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(schemas) = entry else {
        return;
    };
    let listed = schemas.iter().any(|schema| {
        schema
            .as_str()
            .is_some_and(|schema| schema.eq_ignore_ascii_case(uri))
    });
    if present && !listed {
        schemas.push(Value::String(uri.into()));
    }
    if !present {
        schemas.retain(|schema| {
            !schema
                .as_str()
                .is_some_and(|schema| schema.eq_ignore_ascii_case(uri))
        });
    }
}

// Returns the values of a multi-valued attribute whose "primary" is true.
fn primaries(object: &Map<String, Value>, name: &str) -> Vec<Value> {
    object
        .get(name)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter(|value| is_primary(value))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn is_primary(value: &Value) -> bool {
    value.get("primary") == Some(&Value::Bool(true))
}

// RFC 7644 §3.5.2: "a PATCH operation that sets a value's "primary"
// sub-attribute to "true" SHALL cause the server to automatically set
// "primary" to "false" for any other values in the array". `before` holds the
// primary values before the operation.
fn keep_one_primary(object: &mut Map<String, Value>, name: &str, before: &[Value]) {
    let Some(Value::Array(values)) = object.get_mut(name) else {
        return;
    };
    let set: Vec<Value> = values
        .iter()
        .filter(|value| is_primary(value) && !before.contains(value))
        .cloned()
        .collect();
    if set.is_empty() {
        return;
    }
    for value in values.iter_mut() {
        if is_primary(value) && !set.contains(value) {
            if let Value::Object(fields) = value {
                fields.insert("primary".into(), Value::Bool(false));
            }
        }
    }
}

// Adds the values of `value`, one value or an array of them, to the array of
// `target`, which becomes an array if it was unassigned.
fn append(target: &mut Value, value: Value) {
    let values = match value {
        Value::Array(values) => values,
        value => vec![value],
    };
    match target {
        // RFC 7644 §3.5.2.1: "If the target location already contains the
        // value specified, no changes SHOULD be made to the resource".
        Value::Array(existing) => {
            for value in values {
                if !existing.contains(&value) {
                    existing.push(value);
                }
            }
        }
        target => *target = Value::Array(values),
    }
}

// Returns the key of an attribute in a JSON object: the key already there,
// whatever its case (RFC 7644 §3.10), else the name the schema gives, else
// the name of the path.
fn key(object: &Map<String, Value>, name: &str, schema_name: Option<&str>) -> String {
    existing_key(object, name).unwrap_or_else(|| schema_name.unwrap_or(name).to_owned())
}

// Returns whether `value` is the value that `item` lists: each member of a
// listed object equals the member of the value with the same name.
fn is_listed(value: &Value, item: &Value) -> bool {
    match (value, item) {
        (Value::Object(value), Value::Object(item)) => item.iter().all(|(name, expected)| {
            existing_key(value, name).and_then(|key| value.get(&key)) == Some(expected)
        }),
        (value, item) => value == item,
    }
}

// Returns the key of an attribute already in a JSON object, whatever its case.
fn existing_key(object: &Map<String, Value>, name: &str) -> Option<String> {
    object
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name))
        .cloned()
}

#[cfg(test)]
mod tests;

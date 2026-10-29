use http::Method;

// An endpoint of RFC 7644 §3.2 and §4, with the id of its resource when the
// path gives one.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Route {
    ServiceProviderConfig,
    ResourceTypes,
    ResourceType(String),
    Schemas,
    Schema(String),
    Users,
    User(String),
    Groups,
    Group(String),
    // An endpoint of RFC 7644 that the service does not serve: "/Me"
    // (§3.11), "/Bulk" (§3.7) and the searches with POST (§3.4.3).
    NotImplemented,
}

impl Route {
    // Returns the endpoint of a path, or `None` when no endpoint has it. The
    // id of a resource is percent-decoded.
    pub(super) fn of(path: &str) -> Option<Self> {
        let path = path.strip_prefix('/')?;
        // RFC 7644 gives no rule on the case of the endpoint names, nor on a
        // trailing slash: the names are compared without case, and a trailing
        // slash is ignored, as clients send "/users" or "/Users/". The id of
        // a resource keeps its case.
        let path = path.strip_suffix('/').unwrap_or(path);
        let segments: Vec<&str> = path.split('/').collect();
        let names: Vec<String> = segments
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let route = match (names.as_slice(), segments.as_slice()) {
            (["serviceproviderconfig"], _) => Self::ServiceProviderConfig,
            (["resourcetypes"], _) => Self::ResourceTypes,
            (["schemas"], _) => Self::Schemas,
            (["users"], _) => Self::Users,
            (["groups"], _) => Self::Groups,
            (["me" | "bulk" | ".search"], _) | (["users" | "groups", ".search"], _) => {
                Self::NotImplemented
            }
            (["resourcetypes", _], [_, id]) => Self::ResourceType(decoded(id)?),
            (["schemas", _], [_, id]) => Self::Schema(decoded(id)?),
            (["users", _], [_, id]) => Self::User(decoded(id)?),
            (["groups", _], [_, id]) => Self::Group(decoded(id)?),
            _ => return None,
        };
        Some(route)
    }

    // Returns the methods that the endpoint accepts.
    pub(super) fn methods(&self) -> &'static [Method] {
        match self {
            Self::ServiceProviderConfig
            | Self::ResourceTypes
            | Self::ResourceType(_)
            | Self::Schemas
            | Self::Schema(_) => &[Method::GET],
            Self::Users | Self::Groups => &[Method::GET, Method::POST],
            Self::User(_) | Self::Group(_) => {
                &[Method::GET, Method::PUT, Method::PATCH, Method::DELETE]
            }
            Self::NotImplemented => &[],
        }
    }
}

// Returns a percent-decoded id, or `None` when it is empty or is not UTF-8.
fn decoded(id: &str) -> Option<String> {
    if id.is_empty() {
        return None;
    }
    percent_encoding::percent_decode_str(id)
        .decode_utf8()
        .ok()
        .map(|id| id.into_owned())
}

#[cfg(test)]
mod tests;

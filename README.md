# scim2-rfc

SCIM 2.0 building blocks for a service provider: the resources of
RFC 7643, and the filter and PATCH semantics of RFC 7644.

The core of the crate does no I/O. The application stores the users and
the groups behind two traits, `ScimUserStore` and `ScimGroupStore`. The
crate applies the rules of the RFCs around these stores.

## Example

The example evaluates a filter on a user, then applies a PATCH request
to it:

```rust
use scim2_rfc::{Filter, PatchRequest, ResourceDefinition};
use serde_json::json;

let users = ResourceDefinition::user();
let user = json!({
    "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
    "userName": "bjensen",
    "emails": [{"value": "bjensen@example.com", "type": "work"}],
    "active": true
});

let filter = Filter::parse(r#"emails[type eq "work" and value ew "example.com"]"#)?
    .check(users.core(), users.extensions())?;
assert!(filter.matches(&user, users.core(), users.extensions()));

let patch = PatchRequest::try_from(json!({
    "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
    "Operations": [{"op": "replace", "path": "active", "value": false}]
}))?;
let patched = patch.apply(&user, users.core(), users.extensions())?;
assert_eq!(patched["active"], false);
# Ok::<(), Box<dyn std::error::Error>>(())
```

To serve SCIM requests, implement `ScimUserStore` and `ScimGroupStore`.
Functions such as `create_user` and `patch_user` apply the RFC rules
around these stores. With the `http` feature, `ScimService` routes the
HTTP requests to these functions.

## Features

No feature is active by default. Without features, the crate has no HTTP
dependency.

- `http`: `ScimService`, which serves the users, the groups and the
  discovery endpoints with the request and response types of the `http`
  crate. Any HTTP framework can call it.
- `tower`: implements the `Service` trait of `tower` for `ScimService`,
  for the frameworks built on `tower`. It enables `http`.

## Examples of servers

The repository has four examples:

- `axum`, `actix_web` and `warp` serve `ScimService` with these
  frameworks.
- `sqlite` implements the two stores on a SQLite database. It issues the
  ids, keeps the user names unique, hashes the passwords and computes the
  groups of each user.

Start one with its token:

```sh
SCIM_TOKEN=secret cargo run --example axum --features tower
```

## Minimum supported Rust version

The crate compiles with Rust 1.85 or later.

## License

Licensed under the [Apache License, Version 2.0](LICENSE).

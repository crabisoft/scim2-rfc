# Changelog

All notable changes to this crate are listed here. The crate follows
semantic versioning.

## [0.1.0] - 2026-12-03

The first release. The crate gives the building blocks of a SCIM 2.0
service provider. Its core does no I/O. It compiles with Rust 1.85 or
later. No feature is enabled by default.

### Added

- Resources:
  - `ScimUser`, with the enterprise extension ([RFC 7643 §4.1],
    [RFC 7643 §4.3]).
  - `Group` ([RFC 7643 §4.2]).
  - Unknown attributes and extensions survive a round trip.
  - `Debug` hides the personal data.
- Passwords ([RFC 7643 §4.1.1]):
  - `Password` never serializes, and `Debug` hides it.
  - The stores receive the password apart from the user, as a
    `PasswordChange`.
- Discovery: `ServiceProviderConfig`, `ResourceType` and `Schema`
  ([RFC 7643 §5], [RFC 7643 §6], [RFC 7643 §7]).
- Filters ([RFC 7644 §3.4.2.2]):
  - `Filter::parse` reads a filter.
  - `Filter::check` checks it against the schemas.
  - `Filter::matches` evaluates it on a resource.
- PATCH ([RFC 7644 §3.5.2]):
  - `PatchRequest::apply` applies `add`, `replace` and `remove`.
  - The operations are atomic.
  - The mutability of each attribute applies.
- Queries:
  - Pagination by index ([RFC 7644 §3.4.2.4]), with the page sizes of
    [RFC 9865 §4].
  - Sorting ([RFC 7644 §3.4.2.3]).
  - `attributes` and `excludedAttributes` ([RFC 7644 §3.4.2.5]).
- Stores:
  - The `ScimUserStore` and `ScimGroupStore` traits.
  - Functions such as `create_user`, `replace_user`, `patch_user` and
    `list_users` apply the RFC rules around the stores.
- Errors: `Error` and `ScimErrorResponse` give the SCIM error types
  ([RFC 7644 §3.12]).
- Feature `http`: `ScimService` serves `/Users`, `/Groups` and the
  discovery endpoints ([RFC 7644 §4]) with the types of the `http` crate.
- Feature `tower`: `ScimService` is a `tower` service.

### Limits

- `ScimService` answers 501 to these requests:
  - `/Me` ([RFC 7644 §3.11]);
  - `/Bulk` ([RFC 7644 §3.7]);
  - searches with POST ([RFC 7644 §3.4.3]).
- No `ETag` on the resources ([RFC 7644 §3.14]).
- No pagination by cursor ([RFC 9865]).

[RFC 7643 §4.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1
[RFC 7643 §4.1.1]: https://www.rfc-editor.org/rfc/rfc7643#section-4.1.1
[RFC 7643 §4.2]: https://www.rfc-editor.org/rfc/rfc7643#section-4.2
[RFC 7643 §4.3]: https://www.rfc-editor.org/rfc/rfc7643#section-4.3
[RFC 7643 §5]: https://www.rfc-editor.org/rfc/rfc7643#section-5
[RFC 7643 §6]: https://www.rfc-editor.org/rfc/rfc7643#section-6
[RFC 7643 §7]: https://www.rfc-editor.org/rfc/rfc7643#section-7
[RFC 7644 §3.4.2.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.2
[RFC 7644 §3.4.2.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.3
[RFC 7644 §3.4.2.4]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.4
[RFC 7644 §3.4.2.5]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.2.5
[RFC 7644 §3.4.3]: https://www.rfc-editor.org/rfc/rfc7644#section-3.4.3
[RFC 7644 §3.5.2]: https://www.rfc-editor.org/rfc/rfc7644#section-3.5.2
[RFC 7644 §3.7]: https://www.rfc-editor.org/rfc/rfc7644#section-3.7
[RFC 7644 §3.11]: https://www.rfc-editor.org/rfc/rfc7644#section-3.11
[RFC 7644 §3.12]: https://www.rfc-editor.org/rfc/rfc7644#section-3.12
[RFC 7644 §3.14]: https://www.rfc-editor.org/rfc/rfc7644#section-3.14
[RFC 7644 §4]: https://www.rfc-editor.org/rfc/rfc7644#section-4
[RFC 9865 §4]: https://www.rfc-editor.org/rfc/rfc9865#section-4
[RFC 9865]: https://www.rfc-editor.org/rfc/rfc9865

use super::Route;

#[test]
fn gives_the_endpoint_of_each_path() {
    let paths = [
        ("/ServiceProviderConfig", Route::ServiceProviderConfig),
        ("/ResourceTypes", Route::ResourceTypes),
        ("/ResourceTypes/User", Route::ResourceType("User".into())),
        ("/Schemas", Route::Schemas),
        ("/Users", Route::Users),
        ("/Users/2819c223", Route::User("2819c223".into())),
        ("/Groups", Route::Groups),
        ("/Groups/e9e30dba", Route::Group("e9e30dba".into())),
        ("/Me", Route::NotImplemented),
        ("/Bulk", Route::NotImplemented),
        ("/.search", Route::NotImplemented),
        ("/Users/.search", Route::NotImplemented),
        ("/Groups/.search", Route::NotImplemented),
    ];

    for (path, route) in paths {
        assert_eq!(Route::of(path), Some(route), "{path}");
    }
}

#[test]
fn percent_decodes_the_id_of_a_resource() {
    assert_eq!(
        Route::of("/Schemas/urn%3Aietf%3Aparams%3Ascim%3Aschemas%3Acore%3A2.0%3AUser"),
        Some(Route::Schema(
            "urn:ietf:params:scim:schemas:core:2.0:User".into()
        ))
    );
    assert_eq!(
        Route::of("/Users/user%201"),
        Some(Route::User("user 1".into()))
    );
}

#[test]
fn gives_no_endpoint_to_an_unknown_path() {
    // An id that is not UTF-8 names no resource that a store can hold.
    let paths = [
        "",
        "/",
        "Users",
        "//",
        "/Users//",
        "/Users/user-1/emails",
        "/Devices",
        "/Users/%FF",
    ];

    for path in paths {
        assert_eq!(Route::of(path), None, "{path}");
    }
}

#[test]
fn reads_the_name_of_an_endpoint_whatever_its_case_and_a_trailing_slash() {
    let paths = [
        ("/users", Route::Users),
        ("/USERS", Route::Users),
        ("/Users/", Route::Users),
        ("/groups/", Route::Groups),
        ("/serviceproviderconfig", Route::ServiceProviderConfig),
        ("/resourcetypes/User", Route::ResourceType("User".into())),
        ("/me", Route::NotImplemented),
        ("/users/.SEARCH", Route::NotImplemented),
        ("/Users/2819c223/", Route::User("2819c223".into())),
    ];

    for (path, route) in paths {
        assert_eq!(Route::of(path), Some(route), "{path}");
    }
}

#[test]
fn keeps_the_case_of_the_id_of_a_resource() {
    assert_eq!(Route::of("/users/ABC"), Some(Route::User("ABC".into())));
    assert_eq!(
        Route::of("/schemas/urn:Example:X"),
        Some(Route::Schema("urn:Example:X".into()))
    );
}

//! A SCIM server with warp and stores in memory.
//!
//! Run it with `SCIM_TOKEN=secret cargo run --example warp --features http`,
//! then call `http://localhost:8080/scim/v2/Users` with the header
//! `Authorization: Bearer secret`.

use warp::Filter;
use warp::http::HeaderMap;

#[path = "../common/memory.rs"]
mod memory;
mod scim;
#[path = "../common/server.rs"]
mod server;

use memory::memory_service;
use server::{PREFIX, Settings, is_authorized, unauthorized};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    let token = settings.token.clone();
    // Answers the SCIM error 401 to a request without the bearer token, and
    // lets the other requests through to the next filter.
    let unauthenticated = warp::header::headers_cloned().and_then(move |headers: HeaderMap| {
        let authorized = is_authorized(
            headers
                .get(warp::http::header::AUTHORIZATION)
                .map(|value| value.as_bytes()),
            &token,
        );
        async move {
            if authorized {
                Err(warp::reject())
            } else {
                Ok(unauthorized())
            }
        }
    });
    let app = unauthenticated.or(scim::scim_filter(
        PREFIX,
        memory_service(&settings.base_url),
    ));

    println!("SCIM server on {}", settings.base_url);
    warp::serve(app).run(([127, 0, 0, 1], settings.port)).await;
    Ok(())
}

//! A SCIM server with axum and stores in a SQLite database in memory.
//!
//! Run it with `SCIM_TOKEN=secret cargo run --example sqlite --features tower`,
//! then call `http://localhost:8080/scim/v2/Users` with the header
//! `Authorization: Bearer secret`.

use axum::Router;
use axum::extract::Request;
use axum::http::header;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use scim2_rfc::ScimService;

#[path = "../common/server.rs"]
mod server;
mod store;

use server::{PREFIX, Settings, is_authorized, service_provider_config, unauthorized};
use store::{SqliteGroups, SqliteUsers, open_in_memory};

// Lets through the requests that carry the bearer token.
async fn authenticate(token: String, request: Request, next: Next) -> Response {
    let authorization = request.headers().get(header::AUTHORIZATION);
    if is_authorized(authorization.map(|value| value.as_bytes()), &token) {
        return next.run(request).await;
    }
    unauthorized().map(axum::body::Body::from).into_response()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    let token = settings.token;
    let pool = open_in_memory().await?;
    let service = ScimService::new(
        SqliteUsers::new(pool.clone()),
        SqliteGroups::new(pool),
        &settings.base_url,
    )
    .service_provider_config(service_provider_config());
    let app = Router::new()
        .nest_service(PREFIX, service)
        .layer(middleware::from_fn(move |request, next| {
            authenticate(token.clone(), request, next)
        }));

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", settings.port)).await?;
    println!("SCIM server on {}", settings.base_url);
    axum::serve(listener, app).await?;
    Ok(())
}

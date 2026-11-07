//! A SCIM server with actix-web and stores in memory.
//!
//! Run it with `SCIM_TOKEN=secret cargo run --example actix_web --features http`,
//! then call `http://localhost:8080/scim/v2/Users` with the header
//! `Authorization: Bearer secret`.

use actix_web::body::{BoxBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header;
use actix_web::middleware::{Next, from_fn};
use actix_web::{App, HttpServer};

#[path = "../common/memory.rs"]
mod memory;
mod scim;
#[path = "../common/server.rs"]
mod server;

use memory::memory_service;
use server::{PREFIX, Settings, is_authorized, unauthorized};

// Lets through the requests that carry the bearer token.
async fn authenticate(
    token: String,
    request: ServiceRequest,
    next: Next<impl MessageBody + 'static>,
) -> Result<ServiceResponse<BoxBody>, actix_web::Error> {
    let authorization = request.headers().get(header::AUTHORIZATION);
    if is_authorized(authorization.map(|value| value.as_bytes()), &token) {
        return Ok(next.call(request).await?.map_into_boxed_body());
    }
    let (parts, body) = unauthorized().into_parts();
    let mut response = actix_web::HttpResponse::Unauthorized();
    for (name, value) in &parts.headers {
        response.insert_header((name.as_str(), value.as_bytes()));
    }
    Ok(request.into_response(response.body(body)))
}

#[actix_web::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    let service = memory_service(&settings.base_url);
    let token = settings.token.clone();
    println!("SCIM server on {}", settings.base_url);
    HttpServer::new(move || {
        let token = token.clone();
        App::new()
            .wrap(from_fn(move |request, next| {
                authenticate(token.clone(), request, next)
            }))
            .service(scim::scim_scope(PREFIX, service.clone()))
    })
    .bind(("127.0.0.1", settings.port))?
    .run()
    .await?;
    Ok(())
}

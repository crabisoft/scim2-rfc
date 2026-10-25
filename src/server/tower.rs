//! The `tower` service: collects the request body under the limit of the
//! service, then answers with [`ScimService::handle`].

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Request, Response};
use http_body::{Body, Frame, SizeHint};
use http_body_util::{BodyExt, Limited};

use super::ScimService;
use super::message::scim_error;
use crate::{Error, ScimGroupStore, ScimUserStore};

/// The body of a response of [`ScimService`] as a `tower` service: the
/// whole body, in one frame.
#[derive(Debug, Default)]
pub struct ScimBody(Option<Bytes>);

impl Body for ScimBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.get_mut().0.take().map(|bytes| Ok(Frame::data(bytes))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_none()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.0.as_ref().map_or(0, |bytes| bytes.len() as u64))
    }
}

impl<U, G, B> tower_service::Service<Request<B>> for ScimService<U, G>
where
    U: ScimUserStore + Clone + Send + Sync + 'static,
    G: ScimGroupStore + Clone + Send + Sync + 'static,
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: std::error::Error + Send + Sync + 'static,
{
    type Response = Response<ScimBody>;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<Response<ScimBody>, Infallible>> + Send>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request<B>) -> Self::Future {
        let service = self.clone();
        Box::pin(async move {
            let (parts, body) = request.into_parts();
            let limit = service.settings.max_body_bytes;
            let response = match Limited::new(body, limit).collect().await {
                Ok(body) => {
                    service
                        .handle(Request::from_parts(parts, body.to_bytes()))
                        .await
                }
                Err(error) if error.is::<http_body_util::LengthLimitError>() => scim_error(
                    &Error::PayloadTooLarge(format!("the body exceeds the limit of {limit} bytes")),
                ),
                Err(error) => scim_error(&Error::InvalidSyntax(error.to_string())),
            };
            Ok(response.map(|body| ScimBody(Some(body))))
        })
    }
}

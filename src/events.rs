//! The package's events: `Spatie\WebhookClient\Events`.

use laravel::event::Event;
use laravel::http::{HeaderMap, Request};

use crate::WebhookConfig;

/// A webhook call arrived with an invalid signature: `InvalidWebhookSignatureEvent`.
///
/// PHP passes the request itself; a Rust request can't be kept after the response, so the event
/// carries a copy of what a listener can read from it.
#[derive(Debug, Clone, Event)]
pub struct InvalidWebhookSignatureEvent {
    /// The request's method.
    pub method: String,
    /// The request's full URL.
    pub url: String,
    /// The request's headers.
    pub headers: HeaderMap,
    /// The raw body.
    pub content: Vec<u8>,
    /// The config of the route that received the call.
    pub config: WebhookConfig,
}

impl InvalidWebhookSignatureEvent {
    pub(crate) fn new(request: &Request, config: &WebhookConfig) -> Self {
        Self {
            method: request.method().to_string(),
            url: request.full_url(),
            headers: request.headers().clone(),
            content: request.content().map(|bytes| bytes.to_vec()).unwrap_or_default(),
            config: config.clone(),
        }
    }
}

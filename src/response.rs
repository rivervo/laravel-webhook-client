//! The response to a valid webhook call: `RespondsToWebhook`.

use laravel::http::{IntoResponse, Json, Request, Response};
use serde_json::json;

use crate::WebhookConfig;

/// Builds the response to a validly signed webhook call: `RespondsToWebhook`.
pub trait RespondsToWebhook: Send + Sync + 'static {
    /// `respondToValidWebhook`.
    fn respond_to_valid_webhook(&self, request: &Request, config: &WebhookConfig) -> Response;
}

/// Responds with `{"message": "ok"}`: `DefaultRespondsTo`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultRespondsTo;

impl RespondsToWebhook for DefaultRespondsTo {
    fn respond_to_valid_webhook(&self, _request: &Request, _config: &WebhookConfig) -> Response {
        Json(json!({ "message": "ok" })).into_response()
    }
}

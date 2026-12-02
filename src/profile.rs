//! Deciding whether a webhook is stored and processed: `WebhookProfile`.

use futures_util::future::BoxFuture;
use laravel::http::Request;

/// Decides whether a validly signed webhook call should be stored and processed:
/// `WebhookProfile`. A call that isn't processed still gets the config's response.
///
/// ```ignore
/// struct OnlyPaidEvents;
///
/// impl WebhookProfile for OnlyPaidEvents {
///     fn should_process<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>> {
///         Box::pin(async move {
///             let payload: serde_json::Value = request.parse()?;
///             Ok(payload["type"] == "invoice.paid")
///         })
///     }
/// }
/// ```
pub trait WebhookProfile: Send + Sync + 'static {
    /// `shouldProcess`.
    fn should_process<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>>;
}

/// Processes every webhook call: `ProcessEverythingWebhookProfile`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessEverythingWebhookProfile;

impl WebhookProfile for ProcessEverythingWebhookProfile {
    fn should_process<'a>(&'a self, _request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(async { Ok(true) })
    }
}

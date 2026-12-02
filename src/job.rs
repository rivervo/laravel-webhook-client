//! The job that processes a stored webhook call: `ProcessWebhookJob`.

use std::sync::Arc;

use futures_util::future::BoxFuture;
use laravel::queue::Job;

use crate::WebhookCall;

/// A queued job that processes a stored [`WebhookCall`]: PHP's abstract `ProcessWebhookJob`.
///
/// Derive `Queueable`, keep the call in a field (the queue stores its key and reloads the row,
/// like `SerializesModels`), write the `#[job]` handler, and say how to build the job from a call:
///
/// ```ignore
/// use laravel::queue::{Queueable, job};
/// use laravel_webhook_client::{ProcessWebhookJob, WebhookCall};
///
/// #[derive(Queueable)]
/// pub struct ProcessStripeWebhook {
///     pub webhook_call: WebhookCall,
/// }
///
/// #[job]
/// impl ProcessStripeWebhook {
///     async fn handle(self) -> laravel::Result<()> {
///         let payload = self.webhook_call.payload.clone().unwrap_or_default();
///         // Process the payload...
///         Ok(())
///     }
/// }
///
/// impl ProcessWebhookJob for ProcessStripeWebhook {
///     fn new(webhook_call: WebhookCall) -> Self {
///         Self { webhook_call }
///     }
/// }
/// ```
pub trait ProcessWebhookJob: Job {
    /// The job for a stored webhook call: `new $job($webhookCall)`.
    fn new(webhook_call: WebhookCall) -> Self;
}

type Dispatch = Arc<dyn Fn(WebhookCall) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

/// Dispatches the configured job for a webhook call.
#[derive(Clone)]
pub(crate) struct DispatchJob {
    name: &'static str,
    dispatch: Dispatch,
}

impl DispatchJob {
    pub(crate) fn of<J: ProcessWebhookJob>() -> Self {
        Self {
            name: J::NAME,
            dispatch: Arc::new(|webhook_call| {
                Box::pin(async move {
                    laravel::queue::dispatch(J::new(webhook_call)).await?;
                    Ok(())
                })
            }),
        }
    }

    pub(crate) const fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) async fn dispatch(&self, webhook_call: WebhookCall) -> laravel::Result<()> {
        (self.dispatch)(webhook_call).await
    }
}

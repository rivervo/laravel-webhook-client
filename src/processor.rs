//! Handling an incoming webhook call: `WebhookProcessor` and `WebhookController`.

use laravel::http::{Request, Response};

use crate::errors::{InvalidConfig, InvalidWebhookSignature};
use crate::events::InvalidWebhookSignatureEvent;
use crate::{WebhookCall, WebhookConfig, WebhookConfigRepository};

/// Validates, stores, and queues one webhook call: `WebhookProcessor`.
pub struct WebhookProcessor<'a> {
    request: &'a Request,
    config: &'a WebhookConfig,
}

impl<'a> WebhookProcessor<'a> {
    /// A processor for `request`, received for `config`.
    pub const fn new(request: &'a Request, config: &'a WebhookConfig) -> Self {
        Self { request, config }
    }

    /// Checks the signature, stores the call and dispatches its job when the profile says so,
    /// and builds the response: `process()`.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidWebhookSignature`] (after dispatching
    /// [`InvalidWebhookSignatureEvent`]) when the signature is invalid, and with the error of
    /// storing the call or dispatching its job.
    pub async fn process(&self) -> laravel::Result<Response> {
        self.ensure_valid_signature().await?;

        if !self.config.webhook_profile.should_process(self.request).await? {
            return Ok(self.create_response());
        }

        let webhook_call = self.store_webhook().await?;

        self.process_webhook(webhook_call).await?;

        Ok(self.create_response())
    }

    async fn ensure_valid_signature(&self) -> laravel::Result<()> {
        if !self.config.signature_validator.is_valid(self.request, self.config)? {
            InvalidWebhookSignatureEvent::new(self.request, self.config)
                .dispatch()
                .await?;

            return Err(InvalidWebhookSignature::make().into());
        }

        Ok(())
    }

    async fn store_webhook(&self) -> laravel::Result<WebhookCall> {
        self.config.webhook_model.store_webhook(self.config, self.request).await
    }

    async fn process_webhook(&self, mut webhook_call: WebhookCall) -> laravel::Result<()> {
        let Some(job) = &self.config.process_webhook_job else {
            return Err(InvalidConfig::invalid_process_webhook_job("").into());
        };

        let result = async {
            webhook_call.clear_exception().await?;
            job.dispatch(webhook_call.clone()).await
        }
        .await;

        if let Err(exception) = result {
            webhook_call.save_exception(&exception).await?;
            return Err(exception);
        }

        Ok(())
    }

    fn create_response(&self) -> Response {
        self.config
            .webhook_response
            .respond_to_valid_webhook(self.request, self.config)
    }
}

/// The handler of every webhook route: `WebhookController`. Finds the route's config and
/// processes the call.
pub(crate) async fn handle(config_name: String, request: Request) -> laravel::Result<Response> {
    let repository = laravel::resolve::<WebhookConfigRepository>().await?;
    let config = repository
        .get_config(&config_name)
        .ok_or_else(|| InvalidConfig::could_not_find_config(&config_name))?;

    WebhookProcessor::new(&request, &config).process().await
}

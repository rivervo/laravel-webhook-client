#![allow(dead_code)]

use futures_util::future::BoxFuture;
use laravel::foundation::ApplicationBuilder;
use laravel::http::{IntoResponse, Json, Request, Response};
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use laravel_webhook_client::{
    RespondsToWebhook, SignatureValidator, WebhookCall, WebhookClientServiceProvider, WebhookConfig, WebhookModel,
    WebhookProfile, WebhookRoutes, compute_signature,
};
use serde_json::json;

pub const SECRET: &str = "abc123";
pub const PAYLOAD: &str = r#"{"a":1}"#;

/// `ProcessWebhookJobTestClass`.
#[derive(Queueable)]
pub struct ProcessWebhookJobTestClass {
    pub webhook_call: WebhookCall,
}

#[job]
impl ProcessWebhookJobTestClass {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}

impl laravel_webhook_client::ProcessWebhookJob for ProcessWebhookJobTestClass {
    fn new(webhook_call: WebhookCall) -> Self {
        Self { webhook_call }
    }
}

pub struct EverythingIsValidSignatureValidator;

impl SignatureValidator for EverythingIsValidSignatureValidator {
    fn is_valid(&self, _request: &Request, _config: &WebhookConfig) -> laravel::Result<bool> {
        Ok(true)
    }
}

pub struct NothingIsValidSignatureValidator;

impl SignatureValidator for NothingIsValidSignatureValidator {
    fn is_valid(&self, _request: &Request, _config: &WebhookConfig) -> laravel::Result<bool> {
        Ok(false)
    }
}

pub struct ProcessNothingWebhookProfile;

impl WebhookProfile for ProcessNothingWebhookProfile {
    fn should_process<'a>(&'a self, _request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(async { Ok(false) })
    }
}

pub struct CustomRespondsToWebhook;

impl RespondsToWebhook for CustomRespondsToWebhook {
    fn respond_to_valid_webhook(&self, _request: &Request, _config: &WebhookConfig) -> Response {
        Json(json!({ "foo": "bar" })).into_response()
    }
}

/// `WebhookModelWithoutPayloadSaved`.
pub struct WebhookModelWithoutPayloadSaved;

impl WebhookModel for WebhookModelWithoutPayloadSaved {
    fn store_webhook<'a>(
        &'a self,
        config: &'a WebhookConfig,
        request: &'a Request,
    ) -> BoxFuture<'a, laravel::Result<WebhookCall>> {
        Box::pin(async move {
            let name = config.name.clone();
            let url = request.full_url();
            let payload = json!([]);
            laravel::model::create!(WebhookCall { name, url, payload }).await
        })
    }
}

/// The `default` config of the test case: `signing_secret` `abc123` and the test job.
pub fn default_config() -> WebhookConfig {
    WebhookConfig::new("default")
        .signing_secret(SECRET)
        .process_webhook_job::<ProcessWebhookJobTestClass>()
}

pub fn configure_with(config: WebhookConfig) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", "sqlite::memory:")])
        .with_providers(move |providers| {
            providers.add(WebhookClientServiceProvider::new().config(config));
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.webhooks("/incoming-webhooks", "default");
                route.webhooks("/incoming-webhooks-alternative-config", "alternative-config");
                route
                    .webhooks_with_methods("/incoming-webhooks-multiple-methods", "default", &["post", "put"])
                    .expect("post and put are allowed");
            });
        })
        .refresh_database()
}

pub fn configure() -> ApplicationBuilder {
    configure_with(default_config())
}

pub fn create() -> Application {
    configure().create()
}

/// `determineSignature`.
pub fn determine_signature(payload: &str) -> String {
    compute_signature(payload.as_bytes(), SECRET)
}

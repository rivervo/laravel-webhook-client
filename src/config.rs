//! The configuration: the `webhook-client` config file's settings, each receiving endpoint's
//! [`WebhookConfig`], and the [`WebhookConfigRepository`] that holds them.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, RwLock};

use laravel::config::Section;

use crate::job::{DispatchJob, ProcessWebhookJob};
use crate::model::{DefaultWebhookModel, WebhookModel};
use crate::profile::{ProcessEverythingWebhookProfile, WebhookProfile};
use crate::response::{DefaultRespondsTo, RespondsToWebhook};
use crate::signature::{DefaultSignatureValidator, SignatureValidator};

/// The settings of `config/webhook-client.php` outside the `configs` list.
///
/// ```ignore
/// Application::configure()
///     .with_config(|config, _| {
///         config.section_mut::<WebhookClientConfig>().delete_after_days = Some(90);
///     })
/// ```
#[derive(Debug, Clone, Section)]
pub struct WebhookClientConfig {
    /// The secret of the [`WebhookConfig`] named `default` when it doesn't set its own
    /// `signing_secret`:
    /// `env('WEBHOOK_CLIENT_SECRET')` in the published config's `default` entry.
    #[env("WEBHOOK_CLIENT_SECRET")]
    pub signing_secret: Option<String>,

    /// The amount of days after which webhook calls are deleted by
    /// [`WebhookCall::prune`](crate::WebhookCall::prune) and `webhook-client:clean`.
    /// `None` keeps them, and pruning then fails like PHP's `prunable()`.
    /// `webhook-client.delete_after_days`.
    #[section(default = 30)]
    pub delete_after_days: Option<i64>,
}

/// Which request headers are stored on the [`WebhookCall`](crate::WebhookCall):
/// `store_headers`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreHeaders {
    /// The headers with these names, compared without case. An empty list stores none, the
    /// default (`[]`).
    Only(Vec<String>),
    /// Every header (`'*'`).
    All,
}

impl Default for StoreHeaders {
    fn default() -> Self {
        Self::Only(Vec::new())
    }
}

/// One receiving endpoint's settings: an entry of `webhook-client.configs`.
///
/// The classes PHP names in the config are values here: implement the trait and pass the value.
///
/// ```ignore
/// WebhookConfig::new("default")
///     .signing_secret("secret")
///     .signature_header_name("Signature")
///     .process_webhook_job::<ProcessStripeWebhook>()
/// ```
#[derive(Clone)]
pub struct WebhookConfig {
    /// The config's name, which [`webhooks`](crate::WebhookRoutes::webhooks) routes use.
    pub name: String,
    /// The secret every call is signed with. `None` uses `WEBHOOK_CLIENT_SECRET` for the config
    /// named `default`, and leaves other configs without a secret.
    pub signing_secret: Option<String>,
    /// The name of the header containing the signature. Defaults to `Signature`.
    pub signature_header_name: String,
    /// Verifies that the signature header is valid. Defaults to [`DefaultSignatureValidator`].
    pub signature_validator: Arc<dyn SignatureValidator>,
    /// Determines if the webhook call should be stored and processed. Defaults to
    /// [`ProcessEverythingWebhookProfile`].
    pub webhook_profile: Arc<dyn WebhookProfile>,
    /// Determines the response to a valid webhook call. Defaults to [`DefaultRespondsTo`].
    pub webhook_response: Arc<dyn RespondsToWebhook>,
    /// Stores the webhook call. Defaults to [`DefaultWebhookModel`], which stores a
    /// [`WebhookCall`](crate::WebhookCall).
    pub webhook_model: Arc<dyn WebhookModel>,
    /// The headers stored on the webhook call. Defaults to none.
    pub store_headers: StoreHeaders,
    pub(crate) process_webhook_job: Option<DispatchJob>,
}

impl WebhookConfig {
    /// A config named `name` with the published config's defaults. Set the job with
    /// [`process_webhook_job`](Self::process_webhook_job) before registering it.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            signing_secret: None,
            signature_header_name: "Signature".to_owned(),
            signature_validator: Arc::new(DefaultSignatureValidator),
            webhook_profile: Arc::new(ProcessEverythingWebhookProfile),
            webhook_response: Arc::new(DefaultRespondsTo),
            webhook_model: Arc::new(DefaultWebhookModel),
            store_headers: StoreHeaders::default(),
            process_webhook_job: None,
        }
    }

    /// `signing_secret`.
    #[must_use]
    pub fn signing_secret(mut self, secret: impl Into<String>) -> Self {
        self.signing_secret = Some(secret.into());
        self
    }

    /// `signature_header_name`.
    #[must_use]
    pub fn signature_header_name(mut self, name: impl Into<String>) -> Self {
        self.signature_header_name = name.into();
        self
    }

    /// `signature_validator`.
    #[must_use]
    pub fn signature_validator(mut self, validator: impl SignatureValidator) -> Self {
        self.signature_validator = Arc::new(validator);
        self
    }

    /// `webhook_profile`.
    #[must_use]
    pub fn webhook_profile(mut self, profile: impl WebhookProfile) -> Self {
        self.webhook_profile = Arc::new(profile);
        self
    }

    /// `webhook_response`.
    #[must_use]
    pub fn webhook_response(mut self, response: impl RespondsToWebhook) -> Self {
        self.webhook_response = Arc::new(response);
        self
    }

    /// `webhook_model`.
    #[must_use]
    pub fn webhook_model(mut self, model: impl WebhookModel) -> Self {
        self.webhook_model = Arc::new(model);
        self
    }

    /// `store_headers`: store the headers with these names.
    #[must_use]
    pub fn store_headers<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.store_headers = StoreHeaders::Only(names.into_iter().map(Into::into).collect());
        self
    }

    /// `store_headers => '*'`: store every header.
    #[must_use]
    pub fn store_all_headers(mut self) -> Self {
        self.store_headers = StoreHeaders::All;
        self
    }

    /// `process_webhook_job`: the job that processes the stored [`WebhookCall`](crate::WebhookCall)
    /// on the queue.
    #[must_use]
    pub fn process_webhook_job<J: ProcessWebhookJob>(mut self) -> Self {
        self.process_webhook_job = Some(DispatchJob::of::<J>());
        self
    }

    /// The name of the job that processes this config's webhooks, if one is set.
    pub fn process_webhook_job_name(&self) -> Option<&'static str> {
        self.process_webhook_job.as_ref().map(DispatchJob::name)
    }

    /// The secret the default validator checks against, empty when none is set.
    pub fn secret(&self) -> &str {
        self.signing_secret.as_deref().unwrap_or_default()
    }
}

impl fmt::Debug for WebhookConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WebhookConfig")
            .field("name", &self.name)
            .field("signing_secret", &self.signing_secret.as_ref().map(|_| "[redacted]"))
            .field("signature_header_name", &self.signature_header_name)
            .field("store_headers", &self.store_headers)
            .field("process_webhook_job", &self.process_webhook_job_name())
            .finish_non_exhaustive()
    }
}

/// The registered configs by name: `WebhookConfigRepository`. Resolve it to add or replace a
/// config at runtime.
#[derive(Debug, Default)]
pub struct WebhookConfigRepository {
    configs: RwLock<HashMap<String, WebhookConfig>>,
}

impl WebhookConfigRepository {
    /// An empty repository.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a config, replacing one with the same name: `addConfig`.
    pub fn add_config(&self, webhook_config: WebhookConfig) {
        self.configs
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(webhook_config.name.clone(), webhook_config);
    }

    /// The config named `name`: `getConfig`.
    pub fn get_config(&self, name: &str) -> Option<WebhookConfig> {
        self.configs
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
            .cloned()
    }
}

//! The package's errors: `Spatie\WebhookClient\Exceptions`.

/// A webhook config is missing or invalid: `InvalidConfig`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct InvalidConfig {
    message: String,
}

impl InvalidConfig {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// No config is registered under the name a route uses: `couldNotFindConfig`.
    pub fn could_not_find_config(not_found_config_name: &str) -> Self {
        Self::new(format!(
            "Could not find the configuration for `{not_found_config_name}`"
        ))
    }

    /// The config doesn't name the job that processes its webhooks: `invalidProcessWebhookJob`.
    pub fn invalid_process_webhook_job(process_webhook_job: &str) -> Self {
        Self::new(format!(
            "`{process_webhook_job}` is not a valid process webhook job class. A valid class should implement `laravel_webhook_client::ProcessWebhookJob`."
        ))
    }

    /// The default signature validator has no secret to check against: `signingSecretNotSet`.
    pub fn signing_secret_not_set() -> Self {
        Self::new(
            "The webhook signing secret is not set. Make sure that the `signing_secret` config key is set to the correct value.",
        )
    }

    /// `delete_after_days` isn't a number of days, so old calls can't be pruned:
    /// `invalidPrunable`.
    pub fn invalid_prunable(value: &str) -> Self {
        Self::new(format!("`{value}` is not a valid amount of days."))
    }
}

/// The webhook's signature didn't match: `InvalidWebhookSignature`. Like the uncaught PHP
/// exception, it responds with `500`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("The signature is invalid.")]
pub struct InvalidWebhookSignature;

impl InvalidWebhookSignature {
    /// `InvalidWebhookSignature::make()`.
    pub fn make() -> Self {
        Self
    }
}

/// A webhook route was registered for a method webhooks can't use: `InvalidMethod`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("The method {method} is not allowed.")]
pub struct InvalidMethod {
    /// The method that was refused, as it was passed.
    pub method: String,
}

impl InvalidMethod {
    /// `InvalidMethod::make($method)`.
    pub fn make(method: &str) -> Self {
        Self {
            method: method.to_owned(),
        }
    }
}

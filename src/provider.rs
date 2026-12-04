//! The service provider: `WebhookClientServiceProvider`.

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::errors::InvalidConfig;
use crate::{WebhookClientConfig, WebhookConfig, WebhookConfigRepository};

/// Registers the configuration, the `webhook_calls` migration, the `webhook-client:clean`
/// command, and the [`WebhookConfig`]s, the entries of `webhook-client.configs`.
///
/// ```ignore
/// use laravel_webhook_client::{WebhookClientServiceProvider, WebhookConfig};
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(
///             WebhookClientServiceProvider::new()
///                 .config(WebhookConfig::new("default").process_webhook_job::<ProcessWebhook>()),
///         );
///     })
/// ```
#[derive(Debug, Clone, Default)]
pub struct WebhookClientServiceProvider {
    configs: Vec<WebhookConfig>,
    registers_migrations: bool,
}

impl WebhookClientServiceProvider {
    /// A provider without configs.
    pub fn new() -> Self {
        Self {
            configs: Vec::new(),
            registers_migrations: true,
        }
    }

    /// Add a receiving endpoint's config: an entry of `webhook-client.configs`.
    #[must_use]
    pub fn config(mut self, config: WebhookConfig) -> Self {
        self.configs.push(config);
        self
    }

    /// Don't register the package's migrations, because the application ships its own copy.
    #[must_use]
    pub fn ignore_migrations(mut self) -> Self {
        self.registers_migrations = false;
        self
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");

impl ServiceProvider for WebhookClientServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let secret = app.config().section::<WebhookClientConfig>().signing_secret.clone();
        let repository = WebhookConfigRepository::new();
        for config in &self.configs {
            let mut config = config.clone();
            // Like `env('WEBHOOK_CLIENT_SECRET')` in the published config's `default` entry...
            if config.name == "default" && config.signing_secret.is_none() {
                config.signing_secret.clone_from(&secret);
            }
            repository.add_config(config);
        }
        app.instance(repository);

        if self.registers_migrations {
            app.migrations().add(migrations());
        }
        app.discover(env!("CARGO_CRATE_NAME"));
    }

    async fn boot(&self, _app: &Container) -> laravel::Result<()> {
        // PHP checks each config's job class when it builds the config...
        if self.configs.iter().any(|config| config.process_webhook_job.is_none()) {
            return Err(InvalidConfig::invalid_process_webhook_job("").into());
        }

        Ok(())
    }
}

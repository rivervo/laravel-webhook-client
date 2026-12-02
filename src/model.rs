//! The stored webhook call: `Spatie\WebhookClient\Models\WebhookCall`.

use futures_util::future::BoxFuture;
use laravel::http::header::HeaderName;
use laravel::http::{HeaderMap, HeaderValue, Request};
use laravel::model::{create, model, update};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Map, Value as Json, json};

use crate::WebhookConfig;
use crate::config::{StoreHeaders, WebhookClientConfig};
use crate::errors::InvalidConfig;

/// A received webhook call: a row of the `webhook_calls` table.
///
/// `headers` holds the stored headers as `{"name": ["value", ...]}` with lowercase names, as
/// PHP's `HeaderBag::all()` stores them, and `payload` the request's input.
#[model(table = "webhook_calls")]
pub struct WebhookCall {
    pub id: i64,
    /// The name of the config that received the call.
    pub name: String,
    /// The full URL the call was sent to.
    pub url: String,
    pub headers: Option<Json>,
    pub payload: Option<Json>,
    pub attachments: Option<Json>,
    /// The error of the last attempt to dispatch the processing job, as
    /// `{"code", "message", "trace"}`, or `None`.
    pub exception: Option<Json>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl WebhookCall {
    /// Stores the webhook call of `request` for `config`: `storeWebhook`.
    ///
    /// # Errors
    ///
    /// Fails when the request's input can't be read or the row can't be written.
    pub async fn store_webhook(config: &WebhookConfig, request: &Request) -> laravel::Result<WebhookCall> {
        let name = config.name.clone();
        let url = request.full_url();
        let headers = Json::Object(Self::headers_to_store(config, request));
        let payload = Json::Object(Self::build_payload_from_request(request)?);

        create!(WebhookCall {
            name,
            url,
            headers,
            payload,
        })
        .await
    }

    /// The request's input: `$request->input()`, the query string's parameters with the body's
    /// input on top.
    ///
    /// # Errors
    ///
    /// Fails when the body's input can't be read as an object.
    pub fn build_payload_from_request(request: &Request) -> laravel::Result<Map<String, Json>> {
        crate::query_input::input(request)
    }

    /// The headers the config stores, as `{"lowercase-name": ["value", ...]}`: `headersToStore`.
    pub fn headers_to_store(config: &WebhookConfig, request: &Request) -> Map<String, Json> {
        let mut all = Map::new();
        for (name, value) in request.headers() {
            let values = all
                .entry(name.as_str().to_owned())
                .or_insert_with(|| Json::Array(Vec::new()));
            if let Json::Array(values) = values {
                values.push(Json::String(String::from_utf8_lossy(value.as_bytes()).into_owned()));
            }
        }

        match &config.store_headers {
            StoreHeaders::All => all,
            StoreHeaders::Only(names) => {
                let names: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
                all.into_iter().filter(|(name, _)| names.contains(name)).collect()
            }
        }
    }

    /// The stored headers as a header map: `headerBag()` / `headers()`.
    pub fn header_bag(&self) -> HeaderMap {
        let mut bag = HeaderMap::new();
        let Some(Json::Object(headers)) = &self.headers else {
            return bag;
        };
        for (name, values) in headers {
            let Ok(name) = HeaderName::from_bytes(name.as_bytes()) else {
                continue;
            };
            let values = match values {
                Json::Array(values) => values.clone(),
                value => vec![value.clone()],
            };
            for value in values {
                if let Some(value) = value.as_str().and_then(|value| HeaderValue::from_str(value).ok()) {
                    bag.append(name.clone(), value);
                }
            }
        }
        bag
    }

    /// The first stored value of the header `name`, compared without case:
    /// `headerBag()->get($name)`.
    pub fn header(&self, name: &str) -> Option<String> {
        self.header_bag()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    }

    /// Records the error of dispatching the processing job: `saveException`.
    ///
    /// Rust errors have no code or trace, so `code` is `0` and `trace` is empty.
    ///
    /// # Errors
    ///
    /// Fails when the row can't be written.
    pub async fn save_exception(&mut self, exception: &laravel::Error) -> laravel::Result<&mut Self> {
        let exception = json!({
            "code": 0,
            "message": exception.to_string(),
            "trace": "",
        });
        update!(self {
            exception: Some(exception)
        })
        .await?;
        Ok(self)
    }

    /// Clears the recorded error: `clearException`.
    ///
    /// # Errors
    ///
    /// Fails when the row can't be written.
    pub async fn clear_exception(&mut self) -> laravel::Result<&mut Self> {
        update!(self {
            exception: None::<Json>
        })
        .await?;
        Ok(self)
    }

    /// Deletes the calls created more than `delete_after_days` days ago, and returns how many it
    /// deleted: the model's `prunable()`, which `model:prune` runs in PHP. Run it with
    /// `webhook-client:clean`, or call it from your schedule.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidConfig::invalid_prunable`] when `delete_after_days` is `None`, and
    /// when the query fails.
    pub async fn prune() -> laravel::Result<u64> {
        let days = laravel::config().section::<WebhookClientConfig>().delete_after_days;
        let Some(days) = days else {
            return Err(InvalidConfig::invalid_prunable("").into());
        };
        let cut_off = laravel::now().minus(days.days()).timestamp();

        Self::query().filter(Self::created_at.lt(cut_off)).delete().await
    }
}

/// Stores a webhook call: the `webhook_model` setting.
///
/// PHP names a subclass of `WebhookCall` whose static `storeWebhook` stores the call. Rust models
/// can't extend each other, so implement this trait to change what is stored; the call is still a
/// [`WebhookCall`] row.
pub trait WebhookModel: Send + Sync + 'static {
    /// `storeWebhook`.
    fn store_webhook<'a>(
        &'a self,
        config: &'a WebhookConfig,
        request: &'a Request,
    ) -> BoxFuture<'a, laravel::Result<WebhookCall>>;
}

/// Stores the call with [`WebhookCall::store_webhook`]: `webhook_model => WebhookCall::class`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultWebhookModel;

impl WebhookModel for DefaultWebhookModel {
    fn store_webhook<'a>(
        &'a self,
        config: &'a WebhookConfig,
        request: &'a Request,
    ) -> BoxFuture<'a, laravel::Result<WebhookCall>> {
        Box::pin(WebhookCall::store_webhook(config, request))
    }
}

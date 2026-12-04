# Receive webhooks in Laravel Rust

`laravel-webhook-client` is a port of [spatie/laravel-webhook-client](https://github.com/spatie/laravel-webhook-client) to [Laravel Rust](https://crates.io/crates/laravel-rust). It receives webhooks: it verifies the signature of each call, stores the call in the `webhook_calls` table, and processes it in a queued job.

> [!NOTE]
> This is a community port maintained by [Rivervo](https://github.com/rivervo). It is not an official Spatie package. It follows spatie/laravel-webhook-client **3.7.0**: the same table, settings, signature, profile, response, job, events and errors, with Rust naming. All credit for the design goes to [Spatie](https://spatie.be) and the package's contributors.

To send webhooks, take a look at [laravel-webhook-server](https://github.com/rivervo/laravel-webhook-server).

- [Installation](#installation)
- [Usage](#usage)
- [Verifying the signature of incoming webhooks](#verifying-the-signature-of-incoming-webhooks)
- [Determining which webhook requests should be stored and processed](#determining-which-webhook-requests-should-be-stored-and-processed)
- [Storing and processing webhooks](#storing-and-processing-webhooks)
- [Creating your own webhook response](#creating-your-own-webhook-response)
- [Handling incoming webhook requests for multiple apps](#handling-incoming-webhook-requests-for-multiple-apps)
- [Change route method](#change-route-method)
- [Using the package without a route](#using-the-package-without-a-route)
- [Deleting models](#deleting-models)
- [Testing](#testing)
- [Differences from PHP](#differences-from-php)
- [Not yet ported (planned for a later release)](#not-yet-ported-planned-for-a-later-release)
- [License](#license)

## Installation

```shell
cargo add laravel-webhook-client
```

Register the service provider in `src/app.rs` with one config per receiving endpoint, the entries of PHP's `webhook-client.configs`. Each config names the job that processes its webhooks:

```rust
use laravel_webhook_client::{WebhookClientServiceProvider, WebhookConfig};

use crate::jobs::ProcessWebhookJob;

Application::configure()
    .with_providers(|providers| {
        providers.add(
            WebhookClientServiceProvider::new()
                .config(WebhookConfig::new("default").process_webhook_job::<ProcessWebhookJob>()),
        );
    })
```

`WebhookConfig::new` starts from the published config's defaults:

| Setting | Default |
| --- | --- |
| `signing_secret` | `WEBHOOK_CLIENT_SECRET` for the config named `default`, as in the published config; other configs set their own |
| `signature_header_name` | `Signature` |
| `signature_validator` | `DefaultSignatureValidator` |
| `webhook_profile` | `ProcessEverythingWebhookProfile` |
| `webhook_response` | `DefaultRespondsTo` |
| `webhook_model` | `DefaultWebhookModel` (stores a `WebhookCall`) |
| `store_headers` | none; `.store_headers(["Signature"])` or `.store_all_headers()` (`'*'`) |
| `process_webhook_job` | required: the application doesn't boot without it, as PHP throws `InvalidConfig` |

Set the secret in `.env`:

```ini
WEBHOOK_CLIENT_SECRET=your-secret
```

Run the migrations to create the `webhook_calls` table (the same columns as the PHP migration):

```shell
laravel migrate
```

The other settings of `config/webhook-client.php` live in `WebhookClientConfig`:

```rust
Application::configure()
    .with_config(|config, _| {
        config.section_mut::<laravel_webhook_client::WebhookClientConfig>().delete_after_days = Some(90);
    })
```

### Taking care of routing

Register a webhook route with `webhooks`, the counterpart of the `Route::webhooks` macro:

```rust
use laravel_webhook_client::WebhookRoutes;

Application::configure()
    .with_routing(|routing, _| {
        routing.api(|route| {
            route.webhooks("/webhook-receiving-url", "default");
        });
    })
```

Behind the scenes this registers a `POST` route that hands the call to the config named `default`. Webhook senders can't send a CSRF token, so register the route in the `api` group (or with `routing.routes`), not in the `web` group.

## Usage

With the installation done, the package receives webhooks. Each call to the route:

1. has its signature verified, or gets a `500` response and dispatches `InvalidWebhookSignatureEvent`;
2. goes through the webhook profile, which decides whether it's stored and processed;
3. is stored as a `WebhookCall`;
4. is passed to the queued job, and the response from the webhook response is returned.

## Verifying the signature of incoming webhooks

The package assumes the signature header holds the hex HMAC-SHA256 of the raw request body, keyed with the config's signing secret: what `DefaultSignatureValidator` checks, and what [laravel-webhook-server](https://github.com/rivervo/laravel-webhook-server) and spatie/laravel-webhook-server send. An invalid signature responds with `500`, as PHP's uncaught `InvalidWebhookSignature` does.

### Creating your own signature validator

Implement `SignatureValidator`:

```rust
use laravel::http::Request;
use laravel_webhook_client::{SignatureValidator, WebhookConfig};

pub struct GitHubSignatureValidator;

impl SignatureValidator for GitHubSignatureValidator {
    fn is_valid(&self, request: &Request, config: &WebhookConfig) -> laravel::Result<bool> {
        // ...
        Ok(true)
    }
}

WebhookConfig::new("github").signature_validator(GitHubSignatureValidator)
```

## Determining which webhook requests should be stored and processed

After the signature is verified, the webhook profile decides whether the call is stored and processed. `ProcessEverythingWebhookProfile` processes every call. Implement `WebhookProfile` for your own rules; it's async, so it may query the database:

```rust
use futures_util::future::BoxFuture;
use laravel::http::Request;
use laravel_webhook_client::WebhookProfile;

pub struct OnlyPaidInvoices;

impl WebhookProfile for OnlyPaidInvoices {
    fn should_process<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(async move {
            let payload: serde_json::Value = request.parse()?;
            Ok(payload["type"] == "invoice.paid")
        })
    }
}
```

## Storing and processing webhooks

The call is stored in the `webhook_calls` table as a `WebhookCall`: the config's `name`, the full `url`, the stored `headers` (`{"lowercase-name": ["value"]}`), the request input as `payload`, and `exception`. To change what is stored, implement `WebhookModel` and set it with `.webhook_model(..)`, the counterpart of overriding `storeWebhook` in a `WebhookCall` subclass.

Next, the call is passed to the queued job. Any `Queueable` job that implements `ProcessWebhookJob` works:

```rust
use laravel::queue::{Queueable, job};
use laravel_webhook_client::{ProcessWebhookJob as SpatieProcessWebhookJob, WebhookCall};

#[derive(Queueable)]
pub struct ProcessWebhookJob {
    pub webhook_call: WebhookCall,
}

#[job]
impl ProcessWebhookJob {
    async fn handle(self) -> laravel::Result<()> {
        // self.webhook_call contains the stored `WebhookCall`

        // perform the work here
        Ok(())
    }
}

impl SpatieProcessWebhookJob for ProcessWebhookJob {
    fn new(webhook_call: WebhookCall) -> Self {
        Self { webhook_call }
    }
}
```

The queue stores the call's key and reloads the row when the job runs, like `SerializesModels`. If dispatching the job fails, the error is saved on the call (`save_exception`) and returned; before dispatching, `clear_exception` resets it.

`WebhookCall::header("Signature")` and `header_bag()` read the stored headers, `headerBag()` in PHP.

## Creating your own webhook response

Implement `RespondsToWebhook`; `DefaultRespondsTo` responds with `{"message": "ok"}`:

```rust
use laravel::http::{IntoResponse, Json, Request, Response};
use laravel_webhook_client::{RespondsToWebhook, WebhookConfig};

pub struct Accepted;

impl RespondsToWebhook for Accepted {
    fn respond_to_valid_webhook(&self, _request: &Request, _config: &WebhookConfig) -> Response {
        Json(serde_json::json!({ "accepted": true })).into_response()
    }
}
```

## Handling incoming webhook requests for multiple apps

Add a config for each app, and pass the config's name to `webhooks`:

```rust
WebhookClientServiceProvider::new()
    .config(
        WebhookConfig::new("webhook-sending-app-1")
            .signing_secret("secret-for-webhook-sending-app-1")
            .signature_header_name("Signature-for-app-1")
            .process_webhook_job::<ProcessApp1Webhook>(),
    )
    .config(
        WebhookConfig::new("webhook-sending-app-2")
            .signing_secret("secret-for-webhook-sending-app-2")
            .signature_header_name("Signature-for-app-2")
            .process_webhook_job::<ProcessApp2Webhook>(),
    )
```

```rust
route.webhooks("/receiving-url-for-app-1", "webhook-sending-app-1");
route.webhooks("/receiving-url-for-app-2", "webhook-sending-app-2");
```

Configs can also be added or replaced at runtime through the `WebhookConfigRepository` service.

## Change route method

`webhooks` registers a `POST` route. For `get`, `put`, `patch` or `delete`, or several methods on one route, use `webhooks_with_methods`; any other method fails with `InvalidMethod`:

```rust
route.webhooks_with_methods("/receiving-url-for-app-1", "webhook-sending-app-1", &["post", "put"])?;
```

## Using the package without a route

`WebhookProcessor` verifies the signature, calls the profile, stores the call, and dispatches the job. Use it from your own handler:

```rust
use laravel::http::{Request, Response};
use laravel_webhook_client::{WebhookConfig, WebhookProcessor};

pub async fn receive(request: Request) -> laravel::Result<Response> {
    let config = WebhookConfig::new("webhook-sending-app-1")
        .signing_secret("secret-for-webhook-sending-app-1")
        .process_webhook_job::<ProcessApp1Webhook>();

    WebhookProcessor::new(&request, &config).process().await
}
```

## Deleting models

Calls older than `delete_after_days` (30 by default) are deleted by `webhook-client:clean`, or by `WebhookCall::prune()` from your own code. Schedule it like `model:prune` in PHP:

```rust
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("webhook-client:clean").daily();
}
```

With `delete_after_days` set to `None`, pruning fails with `InvalidConfig`, as PHP's `prunable()` does.

## Testing

```shell
cargo test
```

The tests port the PHP package's `WebhookControllerTest`, `WebhooksRouteMacroTest` and the non-file parts of `WebhookCallModelTest`, with SQLite and the queue and event fakes.

## Differences from PHP

- Configs are `WebhookConfig` values registered on the provider instead of a config file; the classes PHP names (validator, profile, response, model, job) are trait implementations.
- `webhook_model`: Rust models can't extend `WebhookCall`, so `WebhookModel` changes how a call is stored, but the call is always a row of `webhook_calls`.
- `WebhookProfile::should_process` is async and returns a `Result`.
- Routes have no names in Laravel Rust, so there is no `webhook-client-{name}` route name and no `add_unique_token_to_route_name` setting; each route carries its config name itself, so several routes can share a config.
- The `QUERY` method isn't supported: Laravel Rust's router has no `QUERY` routes.
- `InvalidWebhookSignatureEvent` carries the request's method, URL, headers and body instead of the request object, plus the config.
- `save_exception` stores `code` `0` and an empty `trace`: Rust errors have neither.
- Pruning is the `webhook-client:clean` command and `WebhookCall::prune()`: Laravel Rust has no `model:prune`.

## Not yet ported (planned for a later release)

- Attachments: `store_attachments`, storing multipart file uploads in the `attachments` column, and `getAttachments()`. The column exists (the migration matches PHP), but the port leaves it `NULL`.
- A migration publish command (`vendor:publish --tag=webhook-client-migrations`); `ignore_migrations()` already lets an application ship its own copy.

## License

MIT. See [LICENSE.md](LICENSE.md).

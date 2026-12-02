//! Receive webhooks in Laravel Rust: a port of
//! [spatie/laravel-webhook-client](https://github.com/spatie/laravel-webhook-client) 3.7.0. See the
//! [README](https://github.com/rivervo/laravel-webhook-client) for the guide.
//!
//! A webhook route checks the call's signature, stores it in the `webhook_calls` table as a
//! [`WebhookCall`], and queues the config's [`ProcessWebhookJob`] to process it.

mod commands;
mod config;
pub mod errors;
pub mod events;
mod job;
mod model;
mod processor;
mod profile;
mod provider;
mod query_input;
mod response;
mod routes;
mod signature;

pub use crate::commands::clean;
pub use crate::config::{StoreHeaders, WebhookClientConfig, WebhookConfig, WebhookConfigRepository};
pub use crate::errors::{InvalidConfig, InvalidMethod, InvalidWebhookSignature};
pub use crate::events::InvalidWebhookSignatureEvent;
pub use crate::job::ProcessWebhookJob;
pub use crate::model::{DefaultWebhookModel, WebhookCall, WebhookModel};
pub use crate::processor::WebhookProcessor;
pub use crate::profile::{ProcessEverythingWebhookProfile, WebhookProfile};
pub use crate::provider::WebhookClientServiceProvider;
pub use crate::response::{DefaultRespondsTo, RespondsToWebhook};
pub use crate::routes::WebhookRoutes;
pub use crate::signature::{DefaultSignatureValidator, SignatureValidator, compute_signature};

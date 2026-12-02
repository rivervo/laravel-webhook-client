//! Verifying the signature of an incoming webhook: `SignatureValidator`.

use hmac::{Hmac, KeyInit, Mac};
use laravel::http::Request;
use sha2::Sha256;

use crate::WebhookConfig;
use crate::errors::InvalidConfig;

/// Decides whether a webhook request is signed correctly: `SignatureValidator`.
pub trait SignatureValidator: Send + Sync + 'static {
    /// Whether the request's signature is valid: `isValid`.
    ///
    /// # Errors
    ///
    /// Fails when the config can't be used to check the signature, such as
    /// [`InvalidConfig::signing_secret_not_set`].
    fn is_valid(&self, request: &Request, config: &WebhookConfig) -> laravel::Result<bool>;
}

/// Checks that the signature header holds the hex HMAC-SHA256 of the raw body, keyed with the
/// config's signing secret: `DefaultSignatureValidator`. This is the signature
/// `spatie/laravel-webhook-server` and `laravel-webhook-server` send.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultSignatureValidator;

impl SignatureValidator for DefaultSignatureValidator {
    fn is_valid(&self, request: &Request, config: &WebhookConfig) -> laravel::Result<bool> {
        let Some(signature) = request
            .header(config.signature_header_name.as_str())
            .filter(|signature| !signature.is_empty())
        else {
            return Ok(false);
        };

        let signing_secret = config.secret();
        if signing_secret.is_empty() {
            return Err(InvalidConfig::signing_secret_not_set().into());
        }

        let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
        let computed_signature = compute_signature(body, signing_secret);

        Ok(hash_equals(&computed_signature, signature))
    }
}

/// `hash_hmac('sha256', $body, $secret)`: the lowercase hex HMAC-SHA256 of `body`.
pub fn compute_signature(body: &[u8], secret: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).expect("HMAC takes keys of any length");
    mac.update(body);
    hex::encode(mac.finalize().into_bytes())
}

/// `hash_equals`: compares two strings in time that doesn't depend on where they differ.
fn hash_equals(known: &str, user: &str) -> bool {
    let (known, user) = (known.as_bytes(), user.as_bytes());
    if known.len() != user.len() {
        return false;
    }
    known
        .iter()
        .zip(user)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

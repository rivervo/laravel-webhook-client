//! The package's console commands.

use laravel::console::{Console, command};

use crate::WebhookCall;

/// Delete the webhook calls older than `delete_after_days` days: what `model:prune` does for the
/// `WebhookCall` model in PHP.
#[command("webhook-client:clean")]
pub async fn clean(console: &mut Console) -> laravel::Result<()> {
    let deleted = WebhookCall::prune().await?;

    console.info(format!("Deleted {deleted} webhook call(s)."));

    Ok(())
}

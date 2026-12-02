//! `WebhookCallModelTest`, the pruning of `WebhookCall`, and `WebhooksRouteMacroTest`.

mod common;

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel_webhook_client::{InvalidMethod, WebhookCall, WebhookClientConfig, WebhookRoutes};
use serde_json::json;

async fn seed_calls(app: &Application) -> laravel::Result<()> {
    app.travel_to("2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap());

    for index in 1..=40 {
        let created_at = laravel::now().checked_sub(index.days()).unwrap().timestamp();
        create!(WebhookCall {
            name: "default",
            url: "http://localhost/webhooks",
            created_at: created_at,
        })
        .await?;
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_prunes_calls_older_than_delete_after_days(app: Application) -> laravel::Result<()> {
    seed_calls(&app).await?;

    app.command("webhook-client:clean").await.assert_successful();

    assert_eq!(WebhookCall::query().count().await?, 30);

    Ok(())
}

#[laravel::test]
async fn pruning_fails_without_delete_after_days() -> laravel::Result<()> {
    let app = common::configure()
        .with_config(|config, _| config.section_mut::<WebhookClientConfig>().delete_after_days = None)
        .create();

    let error = app
        .scope(async || WebhookCall::prune().await)
        .await
        .expect_err("pruning should fail");
    assert_eq!(error.to_string(), "`` is not a valid amount of days.");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_saves_and_clears_an_exception(_app: Application) -> laravel::Result<()> {
    let mut call = create!(WebhookCall {
        name: "default",
        url: "http://localhost/webhooks",
    })
    .await?;

    call.save_exception(&laravel::Error::msg("Webhook call failed")).await?;
    let stored = WebhookCall::find_or_fail(call.id).await?;
    assert_eq!(stored.exception.as_ref().unwrap()["message"], "Webhook call failed");

    call.clear_exception().await?;
    let stored = WebhookCall::find_or_fail(call.id).await?;
    assert_eq!(stored.exception, None);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_header_bag_reads_stored_headers_without_case(_app: Application) -> laravel::Result<()> {
    let headers = json!({ "signature": ["abc"], "x-many": ["1", "2"] });
    let call = create!(WebhookCall {
        name: "default",
        url: "http://localhost/webhooks",
        headers,
    })
    .await?;

    assert_eq!(call.header("Signature").as_deref(), Some("abc"));
    assert_eq!(call.header_bag().get_all("x-many").iter().count(), 2);

    Ok(())
}

#[laravel::test]
async fn it_throws_when_a_method_is_not_supported() {
    let app = common::configure()
        .with_routing(|routing, _| {
            routing.routes(|route| {
                assert_eq!(
                    route.webhooks_with_methods("/single", "default", &["options"]).err(),
                    Some(InvalidMethod::make("options"))
                );
                assert_eq!(
                    route
                        .webhooks_with_methods("/multiple", "default", &["post", "options"])
                        .err()
                        .map(|error| error.to_string()),
                    Some("The method options is not allowed.".to_owned())
                );
                route
                    .webhooks_with_methods("/get", "default", &["get"])
                    .expect("get is allowed");
            });
        })
        .create();

    app.get("/get").await.assert_status(500);
    app.post("/single").await.assert_not_found();
}

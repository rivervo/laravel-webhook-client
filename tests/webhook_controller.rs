//! `WebhookControllerTest`.

mod common;

use common::*;
use laravel::event;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel_webhook_client::{InvalidWebhookSignatureEvent, WebhookCall, WebhookConfig, WebhookConfigRepository};
use serde_json::json;

async fn post(app: &Application, uri: &str, signature: Option<&str>) -> laravel::testing::TestResponse {
    let mut request = app.post(uri).header("content-type", "application/json").body(PAYLOAD);
    if let Some(signature) = signature {
        request = request.header("Signature", signature);
    }
    request.await
}

async fn calls() -> Vec<WebhookCall> {
    WebhookCall::query().get().await.unwrap()
}

async fn refresh_webhook_config_repository(config: WebhookConfig) {
    laravel::resolve::<WebhookConfigRepository>()
        .await
        .unwrap()
        .add_config(config);
}

#[laravel::test(app = common::create)]
async fn it_can_process_a_webhook_request(app: Application) {
    let jobs = queue::fake();
    let _events = event::fake();

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful()
        .assert_json(json!({ "message": "ok" }));

    let calls = calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].name, "default");
    assert_eq!(calls[0].payload, Some(json!({ "a": 1 })));
    assert_eq!(calls[0].exception, None);
    assert_eq!(calls[0].url, "http://localhost/incoming-webhooks");

    jobs.assert_pushed_where::<ProcessWebhookJobTestClass>(|job| job.job().webhook_call.id == calls[0].id);
}

/// The payload is `$request->input()`: the query string's parameters, with the body on top.
#[laravel::test(app = common::create)]
async fn the_payload_holds_the_query_string_too(app: Application) {
    let _jobs = queue::fake();
    let _events = event::fake();

    post(
        &app,
        "/incoming-webhooks?source=shop&a=2",
        Some(&determine_signature(PAYLOAD)),
    )
    .await
    .assert_successful();

    let calls = calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].payload, Some(json!({ "source": "shop", "a": 1 })));
}

#[laravel::test(app = common::create)]
async fn it_will_not_process_a_request_with_an_invalid_payload(app: Application) {
    let jobs = queue::fake();
    let events = event::fake();

    let signature = format!("{}invalid", determine_signature(PAYLOAD));
    post(&app, "/incoming-webhooks", Some(&signature))
        .await
        .assert_status(500);

    assert!(calls().await.is_empty());
    jobs.assert_nothing_pushed();
    events.assert_dispatched::<InvalidWebhookSignatureEvent>();
}

#[laravel::test(app = common::create)]
async fn a_request_without_a_signature_is_invalid(app: Application) {
    let jobs = queue::fake();
    let events = event::fake();

    post(&app, "/incoming-webhooks", None).await.assert_status(500);

    jobs.assert_nothing_pushed();
    events.assert_dispatched_where::<InvalidWebhookSignatureEvent>(|event| event.config.name == "default");
}

#[laravel::test(app = common::create)]
async fn it_can_work_with_an_alternative_signature_validator(app: Application) {
    let _jobs = queue::fake();
    let _events = event::fake();

    refresh_webhook_config_repository(default_config().signature_validator(EverythingIsValidSignatureValidator)).await;
    post(&app, "/incoming-webhooks", None).await.assert_status(200);

    refresh_webhook_config_repository(default_config().signature_validator(NothingIsValidSignatureValidator)).await;
    post(&app, "/incoming-webhooks", None).await.assert_status(500);
}

#[laravel::test(app = common::create)]
async fn it_can_work_with_an_alternative_profile(app: Application) {
    let jobs = queue::fake();
    let events = event::fake();

    refresh_webhook_config_repository(default_config().webhook_profile(ProcessNothingWebhookProfile)).await;

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();

    jobs.assert_nothing_pushed();
    events.assert_not_dispatched::<InvalidWebhookSignatureEvent>();
    assert!(calls().await.is_empty());
}

#[laravel::test(app = common::create)]
async fn it_can_work_with_an_alternative_config(app: Application) {
    let _jobs = queue::fake();
    let _events = event::fake();
    let signature = determine_signature(PAYLOAD);

    post(&app, "/incoming-webhooks-alternative-config", Some(&signature))
        .await
        .assert_status(500);

    let mut config = default_config();
    config.name = "alternative-config".to_owned();
    refresh_webhook_config_repository(config).await;

    post(&app, "/incoming-webhooks-alternative-config", Some(&signature))
        .await
        .assert_successful();
}

#[laravel::test(app = common::create)]
async fn it_can_work_with_an_alternative_model(app: Application) {
    let _jobs = queue::fake();

    refresh_webhook_config_repository(default_config().webhook_model(WebhookModelWithoutPayloadSaved)).await;

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();

    let calls = calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].payload, Some(json!([])));
}

#[laravel::test(app = common::create)]
async fn it_can_respond_with_custom_response(app: Application) {
    let _jobs = queue::fake();

    refresh_webhook_config_repository(default_config().webhook_response(CustomRespondsToWebhook)).await;

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful()
        .assert_json(json!({ "foo": "bar" }));
}

#[laravel::test(app = common::create)]
async fn it_can_store_a_specific_header(app: Application) {
    let _jobs = queue::fake();
    let signature = determine_signature(PAYLOAD);

    refresh_webhook_config_repository(default_config().store_headers(["Signature"])).await;

    post(&app, "/incoming-webhooks", Some(&signature))
        .await
        .assert_successful();

    let calls = calls().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].headers.as_ref().unwrap().as_object().unwrap().len(), 1);
    assert_eq!(calls[0].header("Signature"), Some(signature));
}

#[laravel::test(app = common::create)]
async fn it_can_store_all_headers(app: Application) {
    let _jobs = queue::fake();

    refresh_webhook_config_repository(default_config().store_all_headers()).await;

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();

    let calls = calls().await;
    assert!(calls[0].headers.as_ref().unwrap().as_object().unwrap().len() > 1);
}

#[laravel::test(app = common::create)]
async fn it_can_store_none_of_the_headers(app: Application) {
    let _jobs = queue::fake();

    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();

    let calls = calls().await;
    assert_eq!(calls[0].headers, Some(json!({})));
}

#[laravel::test(app = common::create)]
async fn it_can_process_a_webhook_request_for_each_of_the_registered_methods(app: Application) {
    let _jobs = queue::fake();
    let signature = determine_signature(PAYLOAD);

    app.post("/incoming-webhooks-multiple-methods")
        .header("content-type", "application/json")
        .header("Signature", &signature)
        .body(PAYLOAD)
        .await
        .assert_successful();
    app.put("/incoming-webhooks-multiple-methods")
        .header("content-type", "application/json")
        .header("Signature", &signature)
        .body(PAYLOAD)
        .await
        .assert_successful();

    assert_eq!(calls().await.len(), 2);
}

#[laravel::test(app = common::create)]
async fn the_job_runs_on_the_queue_with_the_stored_call(app: Application) {
    // Without a fake, the testing queue runs the job, which reloads the call from its key...
    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();

    assert_eq!(calls().await.len(), 1);
}

#[laravel::test]
async fn a_config_without_a_job_stops_the_application_from_booting() {
    let error = configure_with(WebhookConfig::new("default").signing_secret(SECRET))
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("is not a valid process webhook job class"), "{error}");
}

#[laravel::test]
async fn the_signing_secret_defaults_to_the_environment() {
    let app = configure_with(WebhookConfig::new("default").process_webhook_job::<ProcessWebhookJobTestClass>())
        .with_envs([("WEBHOOK_CLIENT_SECRET", SECRET)])
        .create();
    post(&app, "/incoming-webhooks", Some(&determine_signature(PAYLOAD)))
        .await
        .assert_successful();
}

#[laravel::test]
async fn only_the_default_config_uses_the_environment_secret() {
    let app =
        configure_with(WebhookConfig::new("alternative-config").process_webhook_job::<ProcessWebhookJobTestClass>())
            .with_envs([("WEBHOOK_CLIENT_SECRET", SECRET)])
            .create();

    // Without its own secret, a config other than `default` can't check signatures...
    post(
        &app,
        "/incoming-webhooks-alternative-config",
        Some(&determine_signature(PAYLOAD)),
    )
    .await
    .assert_status(500);
    assert!(app.scope(async || calls().await).await.is_empty());
}

#[laravel::test]
async fn a_missing_signing_secret_is_an_invalid_config() {
    let app =
        configure_with(WebhookConfig::new("default").process_webhook_job::<ProcessWebhookJobTestClass>()).create();

    post(&app, "/incoming-webhooks", Some("anything"))
        .await
        .assert_status(500);
}

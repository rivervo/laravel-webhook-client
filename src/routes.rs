//! The `webhooks` route macro: `Route::webhooks($url, $name, $methods)`.

use laravel::http::{Method, Request};
use laravel::routing::{Route, Router};

use crate::errors::InvalidMethod;

/// Adds [`webhooks`](Self::webhooks) to the router: PHP's `Route::webhooks` macro.
///
/// ```ignore
/// use laravel_webhook_client::WebhookRoutes;
///
/// Application::configure()
///     .with_routing(|routing, _| {
///         routing.api(|route| {
///             route.webhooks("/webhook-receiving-url", "default");
///         });
///     })
/// ```
pub trait WebhookRoutes {
    /// A `POST` route at `uri` that receives the webhooks of the config named `name`.
    fn webhooks(&mut self, uri: &str, name: &str) -> &mut Route;

    /// A route at `uri` for each of `methods` (`get`, `post`, `put`, `patch`, `delete`, in any
    /// case) that receives the webhooks of the config named `name`.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidMethod`] when a method isn't one of those, without registering a route.
    fn webhooks_with_methods(&mut self, uri: &str, name: &str, methods: &[&str]) -> Result<&mut Route, InvalidMethod>;
}

impl WebhookRoutes for Router {
    #[track_caller]
    fn webhooks(&mut self, uri: &str, name: &str) -> &mut Route {
        register(self, uri, name, vec![Method::POST])
    }

    #[track_caller]
    fn webhooks_with_methods(&mut self, uri: &str, name: &str, methods: &[&str]) -> Result<&mut Route, InvalidMethod> {
        let methods = methods
            .iter()
            .map(|method| match method.to_ascii_lowercase().as_str() {
                "get" => Ok(Method::GET),
                "post" => Ok(Method::POST),
                "put" => Ok(Method::PUT),
                "patch" => Ok(Method::PATCH),
                "delete" => Ok(Method::DELETE),
                _ => Err(InvalidMethod::make(method)),
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(register(self, uri, name, methods))
    }
}

#[track_caller]
fn register<'a>(router: &'a mut Router, uri: &str, name: &str, methods: Vec<Method>) -> &'a mut Route {
    let name = name.to_owned();
    router.on(&methods, uri, move |request: Request| {
        let name = name.clone();
        crate::processor::handle(name, request)
    })
}

use std::collections::BTreeMap;

use laravel::Application;
use laravel::http::client::Request;
use swissecho::SwissechoServiceProvider;
use swissecho::config::{Place, Settings};

/// A live test app with these variables set, and a `usa` place routed through Twilio.
pub fn app(envs: &[(&str, &str)]) -> Application {
    let mut all = vec![("SWISSECHO_ENABLED", "true")];
    all.extend_from_slice(envs);
    let all: Vec<(String, String)> = all
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(all)
        .with_providers(|providers| {
            providers.add(SwissechoServiceProvider);
        })
        .with_config(|config, _| {
            let settings = config.section_mut::<Settings>();
            settings
                .places
                .insert("usa", Place::new("+1").via("twilio"));
            settings
                .places
                .insert("gbr", Place::new("44").via("vonage"));
        })
        .create()
}

/// A GET request's query, by name.
#[allow(dead_code, reason = "not every test file checks a query")]
pub fn query(request: &Request) -> BTreeMap<String, String> {
    url::Url::parse(request.url())
        .expect("the request has a full URL")
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

/// An HTTP fake that refuses any request it has no answer for, so no test reaches a real gateway.
pub fn fake() -> laravel::http::client::HttpFake {
    laravel::http::client::fake().prevent_stray_requests()
}

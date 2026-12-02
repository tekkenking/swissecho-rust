use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

use crate::config::Settings;
use crate::gateways::Gateway;

/// Loads Swissecho's config. Register it in `src/app.rs`:
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(swissecho::SwissechoServiceProvider);
/// })
/// ```
pub struct SwissechoServiceProvider;

impl ServiceProvider for SwissechoServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    /// Stops the app from starting with a gateway or place that doesn't exist, rather than
    /// failing on the first message.
    #[allow(clippy::unused_async_trait_impl, reason = "the trait's boot is async")]
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let settings = app.config().section::<Settings>();
        check_gateway(&settings.gateway, "SWISSECHO_SMS_GATEWAY")?;
        for code in settings.places.codes() {
            let place = settings
                .places
                .get(code)
                .expect("the code comes from the table");
            if let Some(gateway) = &place.gateway {
                check_gateway(gateway, &format!("the place `{code}`"))?;
            }
        }
        if let Some(code) = settings
            .default_place
            .as_deref()
            .filter(|code| !code.is_empty())
            && settings.places.get(code).is_none()
        {
            return Err(laravel::Error::msg(format!(
                "swissecho: SWISSECHO_DEFAULT_PLACE is `{code}`, which isn't a configured place"
            )));
        }

        Ok(())
    }
}

fn check_gateway(name: &str, set_by: &str) -> laravel::Result<()> {
    if Gateway::named(name).is_some() {
        return Ok(());
    }
    let known: Vec<&str> = Gateway::ALL.iter().map(|gateway| gateway.name()).collect();

    Err(laravel::Error::msg(format!(
        "swissecho: {set_by} names the gateway `{name}`, which doesn't exist (known: {})",
        known.join(", ")
    )))
}

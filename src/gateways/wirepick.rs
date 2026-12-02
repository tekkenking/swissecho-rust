use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Wirepick;
use crate::result::Verdict;

const NAME: &str = "wirepick";

/// Wirepick's reply isn't documented, so only the HTTP status decides.
pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Wirepick>();
    let url = required(config.url.as_ref(), "WIREPICK_SMS_URL", NAME)?;
    let query = [
        (
            "client",
            required(config.client.as_ref(), "WIREPICK_SMS_CLIENT", NAME)?,
        ),
        (
            "password",
            required(config.password.as_ref(), "WIREPICK_SMS_PASSWORD", NAME)?,
        ),
        ("affiliate", config.affiliate.clone().unwrap_or_default()),
        ("phone", outgoing.numbers.join(",")),
        ("text", outgoing.text.clone()),
        ("from", outgoing.sender.clone().unwrap_or_default()),
    ];
    let request = client::get(url).query(query).timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), |status, _| {
            Verdict::by_status(status)
        })
        .await?,
    ])
}

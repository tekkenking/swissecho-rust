use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Vonage;
use crate::result::{Verdict, join_ids, json, text};

const NAME: &str = "vonage";

/// One request per number, as Vonage's SMS API takes one `to` at a time.
pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Vonage>();
    let key = required(config.api_key.as_ref(), "VONAGE_API_KEY", NAME)?;
    let secret = required(config.api_secret.as_ref(), "VONAGE_API_SECRET", NAME)?;
    let from = required(outgoing.sender.as_ref(), "VONAGE_FROM", NAME)?;

    let mut deliveries = Vec::new();
    for number in &outgoing.numbers {
        let form = [
            ("api_key", key.clone()),
            ("api_secret", secret.clone()),
            ("to", number.clone()),
            ("from", from.clone()),
            ("text", outgoing.text.clone()),
        ];
        let request = client::post(&config.url)
            .form(form)
            .timeout(outgoing.timeout);
        deliveries.push(deliver(NAME, request, vec![number.clone()], read).await?);
    }

    Ok(deliveries)
}

/// Vonage answers 200 with a `messages` list; each part needs `status` `"0"`.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let parts = json(body)
        .and_then(|data| data["messages"].as_array().cloned())
        .unwrap_or_default();
    if parts.is_empty() {
        return Verdict::by_status(status);
    }

    let mut ids = Vec::new();
    for part in &parts {
        let code = text(&part["status"]).unwrap_or_default();
        if code != "0" {
            let message = text(&part["error-text"])
                .unwrap_or_else(|| "Vonage rejected the message".to_owned());
            return Verdict::refused(Some(code), message);
        }
        ids.push(text(&part["message-id"]));
    }

    Verdict::sent(join_ids(ids))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_vonage_replies() {
        let sent = read(
            200,
            r#"{"message-count":"1","messages":[{"to":"447700900000","message-id":"0A0000000123ABCD1","status":"0"}]}"#,
        );
        assert_eq!(sent.message_id.as_deref(), Some("0A0000000123ABCD1"));

        let refused = read(
            200,
            r#"{"message-count":"1","messages":[{"status":"4","error-text":"Bad Credentials"}]}"#,
        );
        assert_eq!(refused.error_code.as_deref(), Some("4"));
        assert_eq!(refused.error_message.as_deref(), Some("Bad Credentials"));
    }
}

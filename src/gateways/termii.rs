use laravel::http::client;
use serde_json::json;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Termii;
use crate::result::{Verdict, json, text};

const NAME: &str = "termii";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Termii>();
    let api_key = required(config.api_key.as_ref(), "TERMII_API_KEY", NAME)?;
    let body = json!({
        "api_key": api_key,
        "channel": config.channel,
        "to": outgoing.numbers,
        "from": outgoing.sender,
        "sms": outgoing.text,
        "type": "plain",
    });
    let request = client::post(&config.url)
        .json(body)
        .timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// A 4xx or 5xx is a refusal with Termii's `message`; otherwise the ID is `message_id_str`,
/// which keeps every digit, or `message_id`.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let verdict = Verdict::by_status(status);
    let Some(data) = json(body) else {
        return verdict;
    };
    if !verdict.success {
        let message = data["message"].as_str().map(str::to_owned);
        return Verdict {
            error_message: message.or(verdict.error_message),
            ..verdict
        };
    }

    Verdict::sent(text(&data["message_id_str"]).or_else(|| text(&data["message_id"])))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_termii_replies() {
        let sent = read(
            200,
            r#"{"message_id_str":"3017544054459","message_id":3017544054459,"message":"Successfully Sent","balance":9,"user":"Ada"}"#,
        );
        assert!(sent.success);
        assert_eq!(sent.message_id.as_deref(), Some("3017544054459"));

        let refused = read(400, r#"{"message":"ApplicationSenderId not found"}"#);
        assert!(!refused.success);
        assert_eq!(refused.error_code.as_deref(), Some("400"));
        assert_eq!(
            refused.error_message.as_deref(),
            Some("ApplicationSenderId not found")
        );
    }
}

use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::NigerianBulkSms;
use crate::result::{Verdict, json, text};

const NAME: &str = "nigerianbulksms";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<NigerianBulkSms>();
    let username = required(config.username.as_ref(), "NIGERIANBULKSMS_USERNAME", NAME)?;
    let password = required(config.password.as_ref(), "NIGERIANBULKSMS_PASSWORD", NAME)?;
    let query = [
        ("username", username),
        ("password", password),
        ("message", outgoing.text.clone()),
        ("sender", outgoing.sender.clone().unwrap_or_default()),
        ("mobiles", outgoing.numbers.join(",")),
        ("verbose", "true".to_owned()),
    ];
    let request = client::get(&config.url)
        .query(query)
        .timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// The API answers 200 either way; a JSON `error` (with `errno`) is a refusal.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let error = json(body).filter(|data| !data["error"].is_null());
    match error {
        Some(data) => Verdict::refused(
            text(&data["errno"]),
            text(&data["error"])
                .unwrap_or_else(|| "Nigeria Bulk SMS refused the message".to_owned()),
        ),
        None => Verdict::by_status(status),
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_nigerianbulksms_replies() {
        assert!(read(200, r#"{"status":"OK","count":1,"price":2}"#).success);

        let refused = read(200, r#"{"error":"Login denied.","errno":"103"}"#);
        assert!(!refused.success);
        assert_eq!(refused.error_code.as_deref(), Some("103"));
        assert_eq!(refused.error_message.as_deref(), Some("Login denied."));
    }
}

use std::fmt::Write as _;

use laravel::http::client;
use md5::{Digest, Md5};
use serde_json::json;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Montnets;
use crate::result::{Verdict, json, text};

const NAME: &str = "montnets";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Montnets>();
    let url = required(config.url.as_ref(), "MONTNETS_SMS_URL", NAME)?;
    let username = required(config.username.as_ref(), "MONTNETS_SMS_USERNAME", NAME)?;
    let password = required(config.password.as_ref(), "MONTNETS_SMS_PASSWORD", NAME)?;
    let timestamp = laravel::now().strftime("%m%d%H%M%S").to_string();
    let body = json!({
        "userid": username,
        "pwd": signed_password(&username, &password, &timestamp),
        "content": outgoing.text,
        "exno": outgoing.sender.clone().unwrap_or_default(),
        "mobile": outgoing.numbers.join(","),
        "timestamp": timestamp,
    });
    let request = client::post(url).json(body).timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// md5 of the uppercased user ID, eight zeros, the password and the `MMDDhhmmss` timestamp.
pub(super) fn signed_password(username: &str, password: &str, timestamp: &str) -> String {
    let digest = Md5::digest(format!(
        "{}00000000{password}{timestamp}",
        username.to_uppercase()
    ));
    digest
        .iter()
        .fold(String::with_capacity(32), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// `result` of `0` is success, with the ID in `msgid`; any other `result` is a refusal.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let Some(data) = json(body).filter(|data| !data["result"].is_null()) else {
        return Verdict::by_status(status);
    };
    let result = text(&data["result"]).unwrap_or_default();
    if result != "0" {
        let message = text(&data["desc"])
            .unwrap_or_else(|| format!("Montnets rejected the message with result {result}"));
        return Verdict::refused(Some(result), message);
    }

    Verdict::sent(text(&data["msgid"]))
}

#[cfg(test)]
mod tests {
    use super::{read, signed_password};

    #[test]
    fn signs_the_password_like_montnets() {
        // What PHP's md5(strtoupper("j10000") . "00000000" . "secret" . "0803192415") gives.
        assert_eq!(
            signed_password("j10000", "secret", "0803192415"),
            "9027a0bf5a563375065fac004dd33c56"
        );
    }

    #[test]
    fn reads_montnets_replies() {
        let sent = read(
            200,
            r#"{"result":0,"msgid":9223372036854775807,"custid":""}"#,
        );
        assert_eq!(sent.message_id.as_deref(), Some("9223372036854775807"));

        let refused = read(
            200,
            r#"{"result":-100002,"desc":"user id or password error"}"#,
        );
        assert_eq!(refused.error_code.as_deref(), Some("-100002"));
        assert_eq!(
            refused.error_message.as_deref(),
            Some("user id or password error")
        );
    }
}

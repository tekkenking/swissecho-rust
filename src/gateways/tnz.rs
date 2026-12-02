use laravel::http::client;
use serde_json::{Value, json};

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Tnz;
use crate::result::{Verdict, json, text};

const NAME: &str = "tnz";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Tnz>();
    let token = required(config.auth_token.as_ref(), "TNZ_AUTH_TOKEN", NAME)?;
    let request = client::post(&config.url)
        .token(token)
        .accept_json()
        .json(body(outgoing))
        .timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// TNZ takes numbers with `+`, and a `FromNumber` only when the sender is a number.
fn body(outgoing: &Outgoing) -> Value {
    let destinations: Vec<Value> = outgoing
        .numbers
        .iter()
        .map(|number| json!({ "ToNumber": format!("+{number}") }))
        .collect();
    let mut body = json!({ "Message": outgoing.text, "Destinations": destinations });
    let from = outgoing
        .sender
        .as_deref()
        .map(|sender| sender.trim_start_matches('+'));
    if let Some(from) =
        from.filter(|from| !from.is_empty() && from.bytes().all(|byte| byte.is_ascii_digit()))
    {
        body["FromNumber"] = from.into();
    }

    body
}

/// `Result` of `Failed` or `Unauthorized` is a refusal, with `ErrorMessage` as a string or a list.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let verdict = Verdict::by_status(status);
    let Some(data) = json(body) else {
        return verdict;
    };
    let result = data["Result"].as_str().unwrap_or_default();
    if result == "Failed" || result == "Unauthorized" {
        let reason = match &data["ErrorMessage"] {
            Value::Array(reasons) => reasons
                .iter()
                .filter_map(text)
                .collect::<Vec<_>>()
                .join("; "),
            other => text(other).unwrap_or_else(|| result.to_owned()),
        };
        return Verdict::refused(verdict.error_code, reason);
    }

    Verdict::by_status_with_id(status, text(&data["MessageID"]))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_tnz_replies() {
        let sent = read(
            200,
            r#"{"Result":"Success","MessageID":"AAAAAAAA-BBBB-BBBB-CCCC-DDDDDDDDDDDD"}"#,
        );
        assert_eq!(
            sent.message_id.as_deref(),
            Some("AAAAAAAA-BBBB-BBBB-CCCC-DDDDDDDDDDDD")
        );

        let failed = read(
            400,
            r#"{"Result":"Failed","ErrorMessage":["Missing Destinations","Missing Message"]}"#,
        );
        assert_eq!(failed.error_code.as_deref(), Some("400"));
        assert_eq!(
            failed.error_message.as_deref(),
            Some("Missing Destinations; Missing Message")
        );
    }
}

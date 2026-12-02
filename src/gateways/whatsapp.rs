use laravel::http::client;
use serde_json::{Value, json};

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::WhatsApp;
use crate::result::{Verdict, json, text};

pub(crate) const NAME: &str = "whatsapp";

/// One request per number to the Cloud API's messages endpoint.
pub(crate) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<WhatsApp>();
    let token = required(config.access_token.as_ref(), "WHATSAPP_ACCESS_TOKEN", NAME)?;
    let url = endpoint(&config)?;

    let mut deliveries = Vec::new();
    for number in &outgoing.numbers {
        let request = client::post(&url)
            .token(&token)
            .json(body(&config, number, &outgoing.text))
            .timeout(outgoing.timeout);
        deliveries.push(deliver(NAME, request, vec![number.clone()], read).await?);
    }

    Ok(deliveries)
}

fn endpoint(config: &WhatsApp) -> laravel::Result<String> {
    if let Some(url) = config.url.clone().filter(|url| !url.is_empty()) {
        return Ok(url);
    }
    let phone_number_id = required(
        config.phone_number_id.as_ref(),
        "WHATSAPP_PHONE_NUMBER_ID",
        NAME,
    )?;

    Ok(format!(
        "{}/{}/{phone_number_id}/messages",
        config.host.trim_end_matches('/'),
        config.version.trim_matches('/'),
    ))
}

/// Free text, or the configured template with the text as its one body parameter.
pub(crate) fn body(config: &WhatsApp, number: &str, text: &str) -> Value {
    let mut body = json!({
        "messaging_product": "whatsapp",
        "recipient_type": "individual",
        "to": number,
    });
    if let Some(name) = config.template.as_deref().filter(|name| !name.is_empty()) {
        body["type"] = "template".into();
        body["template"] = json!({
            "name": name,
            "language": { "code": config.template_language },
            "components": [{ "type": "body", "parameters": [{ "type": "text", "text": text }] }],
        });
    } else {
        body["type"] = "text".into();
        body["text"] = json!({ "preview_url": config.preview_url, "body": text });
    }

    body
}

/// An `error` object is a refusal, with its `error_data.details` added to the message; otherwise
/// the ID is `messages[0].id`.
pub(crate) fn read(status: u16, body: &str) -> Verdict {
    let verdict = Verdict::by_status(status);
    let Some(data) = json(body) else {
        return verdict;
    };
    let error = &data["error"];
    if error.is_object() {
        let message =
            text(&error["message"]).unwrap_or_else(|| "WhatsApp rejected the message".to_owned());
        let details = text(&error["error_data"]["details"]).map(|details| format!(" {details}"));
        let code = text(&error["code"]).or(verdict.error_code);
        return Verdict::refused(
            code,
            format!("{message}{}", details.unwrap_or_default()).trim(),
        );
    }

    Verdict::by_status_with_id(status, text(&data["messages"][0]["id"]))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_whatsapp_replies() {
        let sent = read(
            200,
            r#"{"messaging_product":"whatsapp","contacts":[{"input":"2348031234567","wa_id":"2348031234567"}],"messages":[{"id":"wamid.HBgLMjM0ODAzMTIzNDU2NxUCABEYEjQ1"}]}"#,
        );
        assert_eq!(
            sent.message_id.as_deref(),
            Some("wamid.HBgLMjM0ODAzMTIzNDU2NxUCABEYEjQ1")
        );

        let refused = read(
            400,
            r#"{"error":{"message":"(#131030) Recipient phone number not in allowed list","type":"OAuthException","code":131030,"error_data":{"messaging_product":"whatsapp","details":"Recipient phone number not in allowed list: Add recipient phone number to recipient list and try again."}}}"#,
        );
        assert_eq!(refused.error_code.as_deref(), Some("131030"));
        assert!(refused.error_message.unwrap().ends_with("and try again."));
    }
}

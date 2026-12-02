use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::Twilio;
use crate::result::{Verdict, json, text};

const NAME: &str = "twilio";

/// One request per number, as Twilio takes one `To` at a time.
pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<Twilio>();
    let sid = required(config.account_sid.as_ref(), "TWILIO_ACCOUNT_SID", NAME)?;
    let token = required(config.auth_token.as_ref(), "TWILIO_AUTH_TOKEN", NAME)?;
    let url = config
        .url
        .clone()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| {
            format!("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json")
        });
    let origin = origin(&config, outgoing)?;

    let mut deliveries = Vec::new();
    for number in &outgoing.numbers {
        let form = [
            ("To", format!("+{number}")),
            ("Body", outgoing.text.clone()),
            origin.clone(),
        ];
        let request = client::post(&url)
            .basic_auth(&sid, &token)
            .form(form)
            .timeout(outgoing.timeout);
        deliveries.push(deliver(NAME, request, vec![number.clone()], read).await?);
    }

    Ok(deliveries)
}

/// The Messaging Service, unless the message or recipient chose a sender; else `From`.
fn origin(config: &Twilio, outgoing: &Outgoing) -> laravel::Result<(&'static str, String)> {
    let service = config
        .messaging_service_sid
        .clone()
        .filter(|sid| !sid.is_empty());
    if let Some(service) = service.filter(|_| !outgoing.sender_chosen) {
        return Ok(("MessagingServiceSid", service));
    }

    match outgoing.sender.clone() {
        Some(sender) => Ok(("From", sender)),
        None => Err(laravel::Error::msg(
            "swissecho: set TWILIO_FROM or TWILIO_MESSAGING_SERVICE_SID, or a sender on the message",
        )),
    }
}

/// A 4xx or 5xx is a refusal with Twilio's `code` and `message`; otherwise the ID is `sid`.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let verdict = Verdict::by_status(status);
    let Some(data) = json(body) else {
        return verdict;
    };
    if !verdict.success {
        return Verdict {
            error_code: text(&data["code"]).or(verdict.error_code),
            error_message: text(&data["message"]).or(verdict.error_message),
            ..verdict
        };
    }

    Verdict::sent(text(&data["sid"]))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_twilio_replies() {
        let sent = read(
            201,
            r#"{"sid":"SM1f0e8ae6ade43cb3c0ce4525424e404f","status":"queued"}"#,
        );
        assert_eq!(
            sent.message_id.as_deref(),
            Some("SM1f0e8ae6ade43cb3c0ce4525424e404f")
        );

        let refused = read(
            400,
            r#"{"code":21211,"message":"The 'To' number +1555 is not a valid phone number.","status":400}"#,
        );
        assert_eq!(refused.error_code.as_deref(), Some("21211"));
        assert!(
            refused
                .error_message
                .unwrap()
                .contains("not a valid phone number")
        );
    }
}

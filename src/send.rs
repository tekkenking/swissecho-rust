//! Settles a message's place, gateway and sender, formats its numbers, and hands it over.

use laravel::http::client;

use crate::config::{Place, Settings};
use crate::gateways::{Delivery, Gateway, Outgoing, section, whatsapp};
use crate::message::{Message, Recipient};
use crate::phone::normalise;
use crate::result::SendResult;

/// Send an SMS now, outside a notification, and get each gateway request's result.
///
/// It returns `Err` only when nothing could be tried: no place, an unknown gateway, a missing
/// setting, or a gateway that couldn't be reached. A gateway that refused the message gives a
/// result with `success` false.
///
/// ```ignore
/// let results = swissecho::sms("08031234567", "Your code is 4821").await?;
/// ```
///
/// # Errors
///
/// When the message can't be routed or the gateway can't be reached.
pub async fn sms(
    to: impl Into<Recipient>,
    message: impl Into<Message>,
) -> laravel::Result<Vec<SendResult>> {
    Ok(results(deliver_sms(to.into(), message.into()).await?))
}

/// Send a WhatsApp message now through the Cloud API, outside a notification.
///
/// # Errors
///
/// When the message can't be routed or the Cloud API can't be reached.
pub async fn whatsapp(
    to: impl Into<Recipient>,
    message: impl Into<Message>,
) -> laravel::Result<Vec<SendResult>> {
    Ok(results(deliver_whatsapp(to.into(), message.into()).await?))
}

fn results(deliveries: Vec<Delivery>) -> Vec<SendResult> {
    deliveries
        .into_iter()
        .map(|delivery| delivery.result)
        .collect()
}

pub(crate) async fn deliver_sms(
    recipient: Recipient,
    message: Message,
) -> laravel::Result<Vec<Delivery>> {
    let settings = section::<Settings>();
    let place = place(&settings, &recipient, &message)?;
    let gateway = gateway(&settings, &message, place)?;
    let (sender, chosen) = sender(&settings, &recipient, &message, gateway.sender());
    if gateway.requires_sender() && sender.is_none() {
        return Err(laravel::Error::msg(format!(
            "swissecho: the {} gateway needs a sender ID and none is set; set SWISSECHO_SENDER, \
             the gateway's own sender, or a sender on the message",
            gateway.name()
        )));
    }

    let outgoing = outgoing(&settings, &recipient, &message, place, sender, chosen)?;
    if !settings.live {
        return Ok(vec![logged(gateway.name(), outgoing)]);
    }

    gateway.send(&outgoing).await
}

pub(crate) async fn deliver_whatsapp(
    recipient: Recipient,
    message: Message,
) -> laravel::Result<Vec<Delivery>> {
    let settings = section::<Settings>();
    let place = place(&settings, &recipient, &message)?;
    let outgoing = outgoing(&settings, &recipient, &message, place, None, false)?;
    if !settings.live {
        return Ok(vec![logged(whatsapp::NAME, outgoing)]);
    }

    whatsapp::send(&outgoing).await
}

/// The message's place, else the recipient's, else `SWISSECHO_DEFAULT_PLACE`.
fn place<'a>(
    settings: &'a Settings,
    recipient: &Recipient,
    message: &Message,
) -> laravel::Result<&'a Place> {
    let known = || settings.places.codes().collect::<Vec<_>>().join(", ");
    let code = [&message.place, &recipient.place, &settings.default_place]
        .into_iter()
        .flatten()
        .find(|code| !code.trim().is_empty())
        .ok_or_else(|| {
            laravel::Error::msg(format!(
                "swissecho: no place for this message; set SWISSECHO_DEFAULT_PLACE, or a place on the \
                 recipient or the message (configured: {})",
                known()
            ))
        })?;

    settings.places.get(code).ok_or_else(|| {
        laravel::Error::msg(format!(
            "swissecho: the place `{code}` isn't configured (configured: {})",
            known()
        ))
    })
}

/// The message's gateway, else the place's, else `SWISSECHO_SMS_GATEWAY`.
fn gateway(settings: &Settings, message: &Message, place: &Place) -> laravel::Result<Gateway> {
    let name = [&message.gateway, &place.gateway]
        .into_iter()
        .flatten()
        .find(|name| !name.trim().is_empty())
        .unwrap_or(&settings.gateway);

    Gateway::named(name).ok_or_else(|| {
        let known: Vec<&str> = Gateway::ALL.iter().map(|gateway| gateway.name()).collect();
        laravel::Error::msg(format!(
            "swissecho: there's no gateway named `{name}` (known: {})",
            known.join(", ")
        ))
    })
}

/// The message's sender, else the recipient's, else the gateway's, else `SWISSECHO_SENDER`, and
/// whether the message or recipient chose it.
fn sender(
    settings: &Settings,
    recipient: &Recipient,
    message: &Message,
    gateway_sender: Option<String>,
) -> (Option<String>, bool) {
    let usable =
        |sender: &Option<String>| sender.clone().filter(|sender| !sender.trim().is_empty());
    if let Some(chosen) = usable(&message.sender).or_else(|| usable(&recipient.sender)) {
        return (Some(chosen), true);
    }

    (gateway_sender.or_else(|| usable(&settings.sender)), false)
}

fn outgoing(
    settings: &Settings,
    recipient: &Recipient,
    message: &Message,
    place: &Place,
    sender: Option<String>,
    sender_chosen: bool,
) -> laravel::Result<Outgoing> {
    let numbers: Vec<String> = recipient
        .numbers
        .iter()
        .map(|number| normalise(number, &place.phonecode))
        .filter(|number| !number.is_empty())
        .collect();
    if numbers.is_empty() {
        return Err(laravel::Error::msg(
            "swissecho: the recipient has no phone number",
        ));
    }
    if message.text.trim().is_empty() {
        return Err(laravel::Error::msg("swissecho: the message has no text"));
    }

    Ok(Outgoing {
        numbers,
        text: message.text.clone(),
        sender,
        sender_chosen,
        timeout: settings.timeout,
    })
}

/// What a send does while `SWISSECHO_ENABLED` is off: log the message and report it sent.
fn logged(gateway: &str, outgoing: Outgoing) -> Delivery {
    tracing::info!(
        gateway,
        to = ?outgoing.numbers,
        sender = outgoing.sender.as_deref().unwrap_or(""),
        text = %outgoing.text,
        "swissecho isn't live (SWISSECHO_ENABLED is off), so the message was logged, not sent"
    );
    let result = SendResult {
        success: true,
        message_id: None,
        error_code: None,
        error_message: None,
        status: None,
        response: None,
        to: outgoing.numbers,
        gateway: gateway.to_owned(),
        mocked: true,
    };

    Delivery {
        result,
        response: None,
    }
}

/// `Ok` when every request succeeded; else the first refusal as an error. A refusal with a 4xx
/// status carries the response, so a queued notification isn't retried for it, except for 408,
/// 409 and 429.
pub(crate) fn ensure_sent(deliveries: Vec<Delivery>) -> laravel::Result<()> {
    let Some(failed) = deliveries
        .into_iter()
        .find(|delivery| !delivery.result.success)
    else {
        return Ok(());
    };
    let result = &failed.result;
    let message = format!(
        "swissecho: the {} gateway refused the message: {}",
        result.gateway,
        result.error_message.as_deref().unwrap_or("no reason given")
    );

    Err(match failed.response {
        Some(response) if response.status().is_client_error() => {
            laravel::Error::from(client::Error::Status(Box::new(response))).context(message)
        }
        _ => laravel::Error::msg(message),
    })
}

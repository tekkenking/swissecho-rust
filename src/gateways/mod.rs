//! One module per provider. Each builds its request from its config section and reads its
//! provider's reply into a [`Verdict`].

use laravel::http::client::{PendingRequest, Response};
use laravel::time::ExactDuration;

use crate::result::{SendResult, Verdict};

mod montnets;
mod nigerianbulksms;
mod routemobile;
mod smsbroadcast;
mod termii;
mod tnz;
mod twilio;
mod vonage;
pub(crate) mod whatsapp;
mod wirepick;

/// A message ready for a gateway: its place, gateway and sender are settled and its numbers
/// formatted.
#[derive(Debug, Clone)]
pub(crate) struct Outgoing {
    /// Digits only, country code first.
    pub numbers: Vec<String>,
    pub text: String,
    pub sender: Option<String>,
    /// Whether the message or the recipient named the sender, rather than the config.
    pub sender_chosen: bool,
    pub timeout: ExactDuration,
}

/// A result, with the response it came from so a failure can carry it.
pub(crate) struct Delivery {
    pub result: SendResult,
    pub response: Option<Response>,
}

/// The SMS gateways Swissecho can send through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gateway {
    Termii,
    Twilio,
    Vonage,
    NigerianBulkSms,
    RouteMobile,
    SmsBroadcast,
    Tnz,
    Montnets,
    Wirepick,
}

impl Gateway {
    /// Every gateway, in the order error messages list them.
    pub const ALL: [Self; 9] = [
        Self::Termii,
        Self::Twilio,
        Self::Vonage,
        Self::NigerianBulkSms,
        Self::RouteMobile,
        Self::SmsBroadcast,
        Self::Tnz,
        Self::Montnets,
        Self::Wirepick,
    ];

    /// The name config and messages use, such as `termii`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Termii => "termii",
            Self::Twilio => "twilio",
            Self::Vonage => "vonage",
            Self::NigerianBulkSms => "nigerianbulksms",
            Self::RouteMobile => "routemobile",
            Self::SmsBroadcast => "smsbroadcast",
            Self::Tnz => "tnz",
            Self::Montnets => "montnets",
            Self::Wirepick => "wirepick",
        }
    }

    /// The gateway with this name, in any case.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|gateway| gateway.name().eq_ignore_ascii_case(name.trim()))
    }

    /// Whether the provider refuses a message with no sender, so Swissecho stops it first.
    pub(crate) fn requires_sender(self) -> bool {
        matches!(
            self,
            Self::Termii | Self::RouteMobile | Self::SmsBroadcast | Self::Vonage
        )
    }

    /// The sender set on the gateway's own config, if it has one.
    pub(crate) fn sender(self) -> Option<String> {
        match self {
            Self::Termii => section::<crate::config::Termii>().sender,
            Self::Twilio => section::<crate::config::Twilio>().sender,
            Self::Vonage => section::<crate::config::Vonage>().sender,
            Self::RouteMobile => section::<crate::config::RouteMobile>().sender,
            _ => None,
        }
        .filter(|sender| !sender.is_empty())
    }

    pub(crate) async fn send(self, outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
        match self {
            Self::Termii => termii::send(outgoing).await,
            Self::Twilio => twilio::send(outgoing).await,
            Self::Vonage => vonage::send(outgoing).await,
            Self::NigerianBulkSms => nigerianbulksms::send(outgoing).await,
            Self::RouteMobile => routemobile::send(outgoing).await,
            Self::SmsBroadcast => smsbroadcast::send(outgoing).await,
            Self::Tnz => tnz::send(outgoing).await,
            Self::Montnets => montnets::send(outgoing).await,
            Self::Wirepick => wirepick::send(outgoing).await,
        }
    }
}

/// A copy of a config section.
pub(crate) fn section<T: Clone + Send + Sync + 'static>() -> T {
    laravel::config().section::<T>().clone()
}

/// The setting's value, or an error naming the variable to set.
pub(crate) fn required(
    value: Option<&String>,
    variable: &str,
    gateway: &str,
) -> laravel::Result<String> {
    value
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or_else(|| {
            laravel::Error::msg(format!(
                "swissecho: set {variable} for the {gateway} gateway"
            ))
        })
}

/// Send the request and read the reply with the gateway's rules. Only a request that got no
/// reply at all is an error; a refusal is a result with `success` false.
pub(crate) async fn deliver(
    gateway: &str,
    request: PendingRequest,
    to: Vec<String>,
    read: impl FnOnce(u16, &str) -> Verdict,
) -> laravel::Result<Delivery> {
    let response = request.send().await.map_err(|error| {
        laravel::Error::from(error)
            .context(format!("swissecho couldn't reach the {gateway} gateway"))
    })?;
    let status = response.status().as_u16();
    let body = response.text().into_owned();
    let verdict = read(status, &body);
    let result = SendResult {
        success: verdict.success,
        message_id: verdict.message_id,
        error_code: verdict.error_code,
        error_message: verdict.error_message,
        status: Some(status),
        response: Some(body),
        to,
        gateway: gateway.to_owned(),
        mocked: false,
    };

    Ok(Delivery {
        result,
        response: Some(response),
    })
}

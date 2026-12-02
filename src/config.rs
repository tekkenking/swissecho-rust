//! Swissecho's configuration sections. Each reads its environment variables at startup, and an
//! application may change any field in `with_config`:
//!
//! ```ignore
//! Application::configure().with_config(|config, _| {
//!     let swissecho = config.section_mut::<swissecho::config::Settings>();
//!     swissecho.places.insert("gbr", swissecho::config::Place::new("44").via("twilio"));
//! })
//! ```

use std::collections::BTreeMap;

use laravel::config::Section;
use laravel::time::ExactDuration;

/// The settings every send shares.
#[derive(Debug, Clone, Section)]
pub struct Settings {
    /// Send for real. Off, each message is written to the log and reported as sent.
    #[env("SWISSECHO_ENABLED", default = false)]
    pub live: bool,

    /// The sender when no message, recipient or gateway names one.
    #[env("SWISSECHO_SENDER")]
    pub sender: Option<String>,

    /// The SMS gateway for a place that names none of its own.
    #[env("SWISSECHO_SMS_GATEWAY", default = "termii")]
    pub gateway: String,

    /// The place for a message and recipient that name none.
    #[env("SWISSECHO_DEFAULT_PLACE")]
    pub default_place: Option<String>,

    /// How long to wait for a gateway.
    #[env("SWISSECHO_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,

    /// The places a message can be routed as, by code such as `nga`.
    pub places: Places,
}

/// One place: its dialling code and, optionally, the gateway its messages go through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The dialling code, such as `234`, with or without `+`.
    pub phonecode: String,
    /// The gateway for this place, over `SWISSECHO_SMS_GATEWAY`.
    pub gateway: Option<String>,
}

impl Place {
    /// A place with this dialling code, using the default gateway.
    #[must_use]
    pub fn new(phonecode: impl Into<String>) -> Self {
        Self {
            phonecode: phonecode.into(),
            gateway: None,
        }
    }

    /// Send this place's messages through `gateway`.
    #[must_use]
    pub fn via(mut self, gateway: impl Into<String>) -> Self {
        self.gateway = Some(gateway.into());
        self
    }
}

/// The places table, keyed by lowercase code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places(BTreeMap<String, Place>);

impl Default for Places {
    /// The same places the PHP package ships with.
    fn default() -> Self {
        Self::empty()
            .with("nga", Place::new("234").via("nigerianbulksms"))
            .with("gha", Place::new("233").via("wirepick"))
            .with("ken", Place::new("254").via("wirepick"))
            .with("aus", Place::new("61").via("smsbroadcast"))
            .with("nzl", Place::new("64").via("tnz"))
    }
}

impl Places {
    /// A table with no places.
    #[must_use]
    pub fn empty() -> Self {
        Self(BTreeMap::new())
    }

    /// The table with `place` added or replaced under `code`.
    #[must_use]
    pub fn with(mut self, code: &str, place: Place) -> Self {
        self.insert(code, place);
        self
    }

    /// Add or replace the place under `code`.
    pub fn insert(&mut self, code: &str, place: Place) {
        self.0.insert(code.to_lowercase(), place);
    }

    /// Remove the place under `code`.
    pub fn remove(&mut self, code: &str) -> Option<Place> {
        self.0.remove(&code.to_lowercase())
    }

    /// The place under `code`, in any case.
    #[must_use]
    pub fn get(&self, code: &str) -> Option<&Place> {
        self.0.get(&code.to_lowercase())
    }

    /// The codes, for error messages.
    pub fn codes(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// [Termii](https://developers.termii.com/messaging-api).
#[derive(Debug, Clone, Section)]
pub struct Termii {
    #[env("TERMII_API_KEY")]
    pub api_key: Option<String>,
    /// Termii gives each account a base URL; this is the send endpoint on it.
    #[env("TERMII_URL", default = "https://api.ng.termii.com/api/sms/send")]
    pub url: String,
    #[env("TERMII_SENDER_ID")]
    pub sender: Option<String>,
    /// `dnd`, `generic` or `whatsapp`.
    #[env("TERMII_CHANNEL", default = "dnd")]
    pub channel: String,
}

/// [Twilio Programmable Messaging](https://www.twilio.com/docs/messaging/api/message-resource).
#[derive(Debug, Clone, Section)]
pub struct Twilio {
    #[env("TWILIO_ACCOUNT_SID")]
    pub account_sid: Option<String>,
    #[env("TWILIO_AUTH_TOKEN")]
    pub auth_token: Option<String>,
    /// A Twilio number to send from.
    #[env("TWILIO_FROM")]
    pub sender: Option<String>,
    /// A Messaging Service, used in place of `TWILIO_FROM` unless the message or recipient
    /// names a sender.
    #[env("TWILIO_MESSAGING_SERVICE_SID")]
    pub messaging_service_sid: Option<String>,
    /// Only to pin a proxy. Unset, the account's Messages endpoint is used.
    #[env("TWILIO_URL")]
    pub url: Option<String>,
}

/// [Vonage SMS API](https://developer.vonage.com/en/api/sms).
#[derive(Debug, Clone, Section)]
pub struct Vonage {
    #[env("VONAGE_API_KEY")]
    pub api_key: Option<String>,
    #[env("VONAGE_API_SECRET")]
    pub api_secret: Option<String>,
    #[env("VONAGE_FROM")]
    pub sender: Option<String>,
    #[env("VONAGE_URL", default = "https://rest.nexmo.com/sms/json")]
    pub url: String,
}

/// [Nigeria Bulk SMS](https://nigeriabulksms.com/sms-gateway-api-in-nigeria/).
#[derive(Debug, Clone, Section)]
pub struct NigerianBulkSms {
    #[env("NIGERIANBULKSMS_USERNAME")]
    pub username: Option<String>,
    #[env("NIGERIANBULKSMS_PASSWORD", "NIGERIANBULKSM_PASSWORD")]
    pub password: Option<String>,
    #[env(
        "NIGERIANBULKSMS_URL",
        default = "https://portal.nigeriabulksms.com/api/"
    )]
    pub url: String,
}

/// [Route Mobile](https://www.routemobile.com/) HTTP API.
#[derive(Debug, Clone, Section)]
pub struct RouteMobile {
    #[env("ROUTEMOBILE_USERNAME")]
    pub username: Option<String>,
    #[env("ROUTEMOBILE_PASSWORD")]
    pub password: Option<String>,
    /// Route Mobile gives each account its own URL.
    #[env("ROUTEMOBILE_URL")]
    pub url: Option<String>,
    #[env("ROUTEMOBILE_SENDER_ID")]
    pub sender: Option<String>,
}

/// [SMS Broadcast](https://www.smsbroadcast.com.au/Advanced%20HTTP%20API.pdf) (Australia).
#[derive(Debug, Clone, Section)]
pub struct SmsBroadcast {
    #[env("SMSBRC_DOTCOM_DOT_AU_USERNAME")]
    pub username: Option<String>,
    #[env("SMSBRC_DOTCOM_DOT_AU_PASSWORD")]
    pub password: Option<String>,
    #[env(
        "SMSBRC_DOTCOM_DOT_AU_URL",
        default = "https://api.smsbroadcast.com.au/api-adv.php"
    )]
    pub url: String,
}

/// [TNZ](https://www.tnz.co.nz/Docs/RESTAPI/) REST API v3 (New Zealand).
#[derive(Debug, Clone, Section)]
pub struct Tnz {
    /// The v3 JWT auth token from the TNZ dashboard.
    #[env("TNZ_AUTH_TOKEN", "TNZ_API_KEY")]
    pub auth_token: Option<String>,
    #[env("TNZ_URL", default = "https://api.tnz.co.nz/api/v3.00/sms")]
    pub url: String,
}

/// [Montnets](https://www.montnets.com/) JSON API.
#[derive(Debug, Clone, Section)]
pub struct Montnets {
    #[env("MONTNETS_SMS_USERNAME")]
    pub username: Option<String>,
    #[env("MONTNETS_SMS_PASSWORD")]
    pub password: Option<String>,
    #[env("MONTNETS_SMS_URL")]
    pub url: Option<String>,
}

/// [Wirepick](https://www.wirepick.com/) (Ghana, Kenya).
#[derive(Debug, Clone, Section)]
pub struct Wirepick {
    #[env("WIREPICK_SMS_CLIENT")]
    pub client: Option<String>,
    #[env("WIREPICK_SMS_PASSWORD")]
    pub password: Option<String>,
    #[env("WIREPICK_SMS_AFFILIATE", "WIREPICK_SMS_AFFLIATE")]
    pub affiliate: Option<String>,
    #[env("WIREPICK_SMS_URL")]
    pub url: Option<String>,
}

/// [WhatsApp Cloud API](https://developers.facebook.com/docs/whatsapp/cloud-api/), Meta's own
/// endpoint.
#[derive(Debug, Clone, Section)]
pub struct WhatsApp {
    #[env("WHATSAPP_ACCESS_TOKEN")]
    pub access_token: Option<String>,
    #[env("WHATSAPP_PHONE_NUMBER_ID")]
    pub phone_number_id: Option<String>,
    #[env("WHATSAPP_CLOUD_HOST", default = "https://graph.facebook.com")]
    pub host: String,
    #[env("WHATSAPP_CLOUD_API_VERSION", default = "v21.0")]
    pub version: String,
    /// Only to pin a proxy or another host. Unset, the endpoint is built from the host, the
    /// version and the phone number ID.
    #[env("WHATSAPP_CLOUD_URL")]
    pub url: Option<String>,
    /// Whether WhatsApp shows a preview card for a link in the text.
    #[env("WHATSAPP_PREVIEW_URL", default = false)]
    pub preview_url: bool,
    /// An approved template to send every message as, with the text as its one body parameter.
    /// Needed to reach someone outside the 24-hour customer service window.
    #[env("WHATSAPP_TEMPLATE_NAME")]
    pub template: Option<String>,
    #[env("WHATSAPP_TEMPLATE_LANGUAGE", default = "en_US")]
    pub template_language: String,
}

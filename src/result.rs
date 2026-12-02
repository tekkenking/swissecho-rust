use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What one request to a gateway came back with, in the same fields for every provider.
///
/// A gateway that takes several numbers in one request gives one result for all of them; one
/// that takes a single number per request, such as Twilio, gives one result per number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendResult {
    /// Whether the gateway accepted the message.
    pub success: bool,
    /// The gateway's ID for the message, comma-separated when it gave one per number.
    pub message_id: Option<String>,
    /// The gateway's error code, or the HTTP status when it gave none.
    pub error_code: Option<String>,
    /// Why the gateway refused the message.
    pub error_message: Option<String>,
    /// The HTTP status, or `None` for a message that wasn't sent because Swissecho isn't live.
    pub status: Option<u16>,
    /// The gateway's reply as it came.
    pub response: Option<String>,
    /// The numbers this request went to, as the gateway received them.
    pub to: Vec<String>,
    /// The gateway's name, such as `termii`.
    pub gateway: String,
    /// Whether the message was only logged, because `SWISSECHO_ENABLED` is off.
    pub mocked: bool,
}

/// A gateway's reading of its reply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub success: bool,
    pub message_id: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

impl Verdict {
    pub fn sent(message_id: Option<String>) -> Self {
        Self {
            success: true,
            message_id: message_id.filter(|id| !id.is_empty()),
            ..Self::default()
        }
    }

    pub fn refused(code: Option<String>, message: impl Into<String>) -> Self {
        Self {
            success: false,
            error_code: code,
            error_message: Some(message.into()),
            ..Self::default()
        }
    }

    /// The reading for a reply the gateway's own rules can't place: a 4xx or 5xx is a refusal.
    pub fn by_status(status: u16) -> Self {
        if status >= 400 {
            return Self::refused(
                Some(status.to_string()),
                format!("Gateway rejected the message with HTTP {status}"),
            );
        }

        Self::sent(None)
    }

    /// The status verdict, with the message ID added when it passed.
    pub fn by_status_with_id(status: u16, message_id: Option<String>) -> Self {
        let verdict = Self::by_status(status);
        if verdict.success {
            return Self::sent(message_id);
        }

        verdict
    }
}

/// The body as a JSON object or array, or `None`.
pub(crate) fn json(body: &str) -> Option<Value> {
    serde_json::from_str::<Value>(body)
        .ok()
        .filter(|value| value.is_object() || value.is_array())
}

/// A JSON value as text: strings as they are, numbers written out, anything else `None`.
pub(crate) fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The IDs that are there, comma-separated, or `None`.
pub(crate) fn join_ids(ids: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let ids: Vec<String> = ids
        .into_iter()
        .flatten()
        .filter(|id| !id.is_empty())
        .collect();
    (!ids.is_empty()).then(|| ids.join(","))
}

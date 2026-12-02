use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::RouteMobile;
use crate::result::{Verdict, join_ids};

const NAME: &str = "routemobile";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<RouteMobile>();
    let url = required(config.url.as_ref(), "ROUTEMOBILE_URL", NAME)?;
    let query = [
        (
            "username",
            required(config.username.as_ref(), "ROUTEMOBILE_USERNAME", NAME)?,
        ),
        (
            "password",
            required(config.password.as_ref(), "ROUTEMOBILE_PASSWORD", NAME)?,
        ),
        ("type", "0".to_owned()),
        ("source", outgoing.sender.clone().unwrap_or_default()),
        ("destination", outgoing.numbers.join(",")),
        ("dlr", "0".to_owned()),
        ("message", outgoing.text.clone()),
    ];
    let request = client::get(url).query(query).timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// What each reply code means, from Route Mobile's HTTP API guide.
fn meaning(code: &str) -> Option<&'static str> {
    Some(match code {
        "1702" => "Invalid URL or a missing parameter",
        "1703" => "Invalid username or password",
        "1704" => "Invalid message type",
        "1705" => "Invalid message",
        "1706" => "Invalid destination",
        "1707" => "Invalid source (sender)",
        "1708" => "Invalid dlr value",
        "1709" => "User validation failed",
        "1710" => "Internal error",
        "1715" => "Response timeout",
        "1025" => "Insufficient credit",
        "1032" => "Destination is on the do-not-disturb list",
        "1028" => "Rejected as spam",
        _ => return None,
    })
}

/// The reply is `code|number|id` per number, comma-separated; `1701` is success. A reply in
/// another shape falls back to the HTTP status.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let items: Vec<&str> = body
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();
    let coded = items.first().is_some_and(|first| {
        let code = first.split('|').next().unwrap_or_default();
        code.len() == 4 && code.bytes().all(|byte| byte.is_ascii_digit())
    });
    if !coded {
        return Verdict::by_status(status);
    }

    let mut ids = Vec::new();
    for item in items {
        let fields: Vec<&str> = item.split('|').collect();
        if fields[0] != "1701" {
            let message = meaning(fields[0]).map_or_else(
                || format!("Route Mobile rejected the message with code {}", fields[0]),
                str::to_owned,
            );
            return Verdict::refused(Some(fields[0].to_owned()), message);
        }
        ids.push(fields.get(2).map(|id| (*id).to_owned()));
    }

    Verdict::sent(join_ids(ids))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_routemobile_replies() {
        let sent = read(200, "1701|2348031234567|a1b2,1701|2348097654321|c3d4");
        assert!(sent.success);
        assert_eq!(sent.message_id.as_deref(), Some("a1b2,c3d4"));

        let refused = read(200, "1701|2348031234567|a1b2,1032|2348097654321");
        assert_eq!(refused.error_code.as_deref(), Some("1032"));
        assert_eq!(
            refused.error_message.as_deref(),
            Some("Destination is on the do-not-disturb list")
        );

        assert!(!read(500, "Server Error").success);
    }
}

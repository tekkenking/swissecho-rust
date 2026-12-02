use laravel::http::client;

use super::{Delivery, Outgoing, deliver, required, section};
use crate::config::SmsBroadcast;
use crate::result::{Verdict, join_ids};

const NAME: &str = "smsbroadcast";

pub(super) async fn send(outgoing: &Outgoing) -> laravel::Result<Vec<Delivery>> {
    let config = section::<SmsBroadcast>();
    let form = [
        (
            "username",
            required(
                config.username.as_ref(),
                "SMSBRC_DOTCOM_DOT_AU_USERNAME",
                NAME,
            )?,
        ),
        (
            "password",
            required(
                config.password.as_ref(),
                "SMSBRC_DOTCOM_DOT_AU_PASSWORD",
                NAME,
            )?,
        ),
        ("to", outgoing.numbers.join(",")),
        ("from", outgoing.sender.clone().unwrap_or_default()),
        ("message", outgoing.text.clone()),
        ("ref", laravel::str::random(10)),
    ];
    let request = client::post(&config.url)
        .form(form)
        .timeout(outgoing.timeout);

    Ok(vec![
        deliver(NAME, request, outgoing.numbers.clone(), read).await?,
    ])
}

/// The reply is a line per number: `OK:number:id`, `BAD:number:reason`, or one `ERROR:reason`
/// for the whole request.
pub(super) fn read(status: u16, body: &str) -> Verdict {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let kind = |line: &str| {
        line.split(':')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase()
    };
    if lines.is_empty()
        || !["OK", "BAD", "ERROR"].contains(&kind(lines[0]).as_str())
        || !lines[0].contains(':')
    {
        return Verdict::by_status(status);
    }

    let mut ids = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.splitn(3, ':').map(str::trim).collect();
        match kind(line).as_str() {
            "ERROR" => {
                return Verdict::refused(
                    None,
                    line.split_once(':').map_or("", |(_, rest)| rest).trim(),
                );
            }
            "BAD" => {
                return Verdict::refused(
                    None,
                    *fields
                        .get(2)
                        .unwrap_or(&"SMS Broadcast rejected the number"),
                );
            }
            _ => ids.push(fields.get(2).map(|id| (*id).to_owned())),
        }
    }

    Verdict::sent(join_ids(ids))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn reads_smsbroadcast_replies() {
        let sent = read(200, "OK: 61400111222: 2942263\nOK: 61400111333: 2942264");
        assert!(sent.success);
        assert_eq!(sent.message_id.as_deref(), Some("2942263,2942264"));

        let bad = read(200, "OK: 61400111222: 2942263\nBAD:0400abc:Invalid Number");
        assert_eq!(bad.error_message.as_deref(), Some("Invalid Number"));

        let error = read(200, "ERROR: Username or password is incorrect");
        assert_eq!(
            error.error_message.as_deref(),
            Some("Username or password is incorrect")
        );
    }
}

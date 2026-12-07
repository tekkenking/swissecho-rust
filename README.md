# Swissecho for Laravel Rust

SMS and WhatsApp notifications for [Laravel Rust](https://laravel.com/rust), routed per country.

Each message has a **place**, such as `nga` or `aus`. The place picks the gateway and the dialling code. That lets one app send Nigerian numbers through Nigeria Bulk SMS, Australian numbers through SMS Broadcast, and US numbers through Twilio, all from the same notification.

This is a port of the [Swissecho Laravel package](https://github.com/tekkenking/swissecho). It reads the same environment variables, so an existing `.env` carries over.

## Gateways

| Gateway | Name | Countries it suits | Request |
| --- | --- | --- | --- |
| [Termii](https://developers.termii.com/messaging-api) | `termii` | Nigeria and Africa | JSON |
| [Twilio](https://www.twilio.com/docs/messaging/api/message-resource) | `twilio` | Worldwide | Form, one request per number |
| [Vonage](https://developer.vonage.com/en/api/sms) | `vonage` | Worldwide | Form, one request per number |
| [Nigeria Bulk SMS](https://nigeriabulksms.com/sms-gateway-api-in-nigeria/) | `nigerianbulksms` | Nigeria | GET |
| [Route Mobile](https://www.routemobile.com/) | `routemobile` | Worldwide | GET |
| [SMS Broadcast](https://www.smsbroadcast.com.au/) | `smsbroadcast` | Australia | Form |
| [TNZ](https://www.tnz.co.nz/Docs/RESTAPI/) | `tnz` | New Zealand | JSON, v3 API |
| [Montnets](https://www.montnets.com/) | `montnets` | China and Asia | JSON |
| [Wirepick](https://www.wirepick.com/) | `wirepick` | Ghana, Kenya | GET |

WhatsApp goes through Meta's own [Cloud API](https://developers.facebook.com/docs/whatsapp/cloud-api/), not a reseller.

## Installation

```shell
cargo add swissecho
```

Each Swissecho version works with one Laravel Rust version, because Cargo treats Laravel Rust 0.1 and 0.2 as different crates:

| Your app's `laravel-rust` | Swissecho |
| --- | --- |
| 0.2 | 0.2 |
| 0.1 | 0.1 (`cargo add swissecho@0.1`) |

With a mismatched pair, the app doesn't compile: Rust says `SwissechoServiceProvider: ServiceProvider` or `Swissecho: laravel::notification::Channel` is not satisfied, and notes that there are multiple different versions of crate `laravel`. Change the versions to a matching pair from the table.

Register the provider in `src/app.rs`:

```rust
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(swissecho::SwissechoServiceProvider);
    })
```

Then turn it on and choose a default place in `.env`:

```ini
SWISSECHO_ENABLED=true
SWISSECHO_DEFAULT_PLACE=nga
SWISSECHO_SENDER=MyShop
```

Until `SWISSECHO_ENABLED` is `true`, nothing is sent. Each message, text included, is written to the log at INFO instead and reported as sent, which is what you want on a development machine. Make sure it is `true` in production, or one-time codes end up in your logs instead of on phones.

Set `SWISSECHO_DEFAULT_PLACE` only when every user without a place of their own is in that one country. A number with no place is sent with the default place's dialling code and gateway.

If a value has a space or `#` in it, put it in double quotes: `NIGERIANBULKSMS_PASSWORD="p@ss word"`. Otherwise Laravel Rust refuses to start and names the line.

## Sending a notification

Add a method marked `#[via(Swissecho)]` to the notification:

```rust
use laravel::notification;
use swissecho::{Message, Swissecho};

pub struct LoginCode(pub String);

#[notification]
impl LoginCode {
    #[via(Swissecho)]
    fn sms(&self, _: &User) -> laravel::Result<Message> {
        Ok(Message::new(format!("Your login code is {}", self.0)))
    }
}
```

The model says where it receives SMS by implementing `Receives<Swissecho>`. Return `None` to skip it:

```rust
use laravel::notification::Receives;
use swissecho::{Recipient, Swissecho};

impl Receives<Swissecho> for User {
    fn route(&self) -> Option<Recipient> {
        Some(Recipient::new(self.phone.clone()?).place(&self.country))
    }
}
```

The place must be a configured place code, such as `nga`. If you store countries another way, such as ISO codes (`NG`), map them in `route`, and return `None` for a country you don't send to.

Then send it as you would any notification:

```rust
notification::to(&user).send(LoginCode("4821".into())).await?;
```

Numbers can be written the way users type them: `0803 123 4567`, `(0803) 123-4567` or `+234 803 123 4567`. Swissecho formats each one with the place's dialling code, using libphonenumber's rules for each country. A number written with `+` keeps its own country code.

If the gateway refuses the message, the send fails with the gateway's reason, for example `the tnz gateway refused the message: Invalid token`.

## WhatsApp

Add a `#[via(WhatsApp)]` method and implement `Receives<WhatsApp>` the same way. The place still supplies the dialling code:

```rust
use swissecho::WhatsApp;

#[notification]
impl LoginCode {
    #[via(WhatsApp)]
    fn whatsapp(&self, _: &User) -> laravel::Result<String> {
        Ok(format!("Your login code is {}", self.0))
    }
}
```

```ini
WHATSAPP_ACCESS_TOKEN=
WHATSAPP_PHONE_NUMBER_ID=
```

WhatsApp only delivers free text to someone who has messaged you in the last 24 hours. To reach anyone else, set an approved template. Every message then goes out as that template, with the text as its one body parameter:

```ini
WHATSAPP_TEMPLATE_NAME=login_code
WHATSAPP_TEMPLATE_LANGUAGE=en_US
```

## Places

A place has a dialling code and, optionally, its own gateway. These come built in, the same as the PHP package:

| Place | Dialling code | Gateway |
| --- | --- | --- |
| `nga` | 234 | `nigerianbulksms` |
| `gha` | 233 | `wirepick` |
| `ken` | 254 | `wirepick` |
| `aus` | 61 | `smsbroadcast` |
| `nzl` | 64 | `tnz` |

Add, change or remove places in `src/app.rs`:

```rust
use swissecho::config::{Place, Settings};

Application::configure()
    .with_config(|config, _| {
        let swissecho = config.section_mut::<Settings>();
        swissecho.places.insert("usa", Place::new("1").via("twilio"));
        swissecho.places.insert("nga", Place::new("234").via("termii"));
        swissecho.places.remove("ken");
    })
```

A place with no gateway uses `SWISSECHO_SMS_GATEWAY`, which defaults to `termii`.

Each choice is made from the most specific setting down:

| | First | Then | Then | Last |
| --- | --- | --- | --- | --- |
| Place | the message's `.place()` | the recipient's `.place()` | `SWISSECHO_DEFAULT_PLACE` | an error that lists the places |
| Gateway | the message's `.gateway()` | the place's gateway | `SWISSECHO_SMS_GATEWAY` | |
| Sender | the message's `.sender()` | the recipient's `.sender()` | the gateway's own sender, such as `TERMII_SENDER_ID` | `SWISSECHO_SENDER` |

The app refuses to start if `SWISSECHO_SMS_GATEWAY`, a place's gateway, or `SWISSECHO_DEFAULT_PLACE` names something that doesn't exist. That way a typo shows up when you deploy, not on the first message.

## Sending without a notification

`swissecho::sms` and `swissecho::whatsapp` send straight away and give you each gateway request's result:

```rust
use swissecho::{Message, Recipient};

let results = swissecho::sms(
    Recipient::new("0412 345 678").place("aus"),
    Message::new("Your order has shipped").sender("MyShop"),
).await?;

if let Some(refused) = results.iter().find(|result| !result.success) {
    println!("{} refused it: {:?}", refused.gateway, refused.error_message);
}
```

`SendResult` has the same fields for every gateway:

| Field | Holds |
| --- | --- |
| `success` | Whether the gateway accepted the message |
| `message_id` | The gateway's ID for it, comma-separated when it gave one per number |
| `error_code`, `error_message` | The gateway's own code and reason, or the HTTP status |
| `status` | The HTTP status, or `None` while not live |
| `response` | The gateway's reply as it came |
| `to` | The numbers, as the gateway received them |
| `gateway` | The gateway's name |
| `mocked` | `true` when `SWISSECHO_ENABLED` is off and the message was only logged |

A refusal is a result with `success` set to `false`, not an error. These functions return `Err` only when nothing could be tried: no place, an unknown gateway, a missing setting, or a gateway that couldn't be reached.

Gateways that take several numbers in one request (all except Twilio, Vonage and WhatsApp) give one result for the whole request. The others give one result per number.

## Gateway replies

Each gateway answers in its own way. This is how Swissecho reads each one, and where each request carries the number and the text, which you need when you fake a gateway in tests:

| Gateway | Number and text go in | Accepted | Refused |
| --- | --- | --- | --- |
| `termii` | JSON `to` (a list) and `sms` | 2xx, ID in `message_id_str` | 4xx or 5xx, reason in `message` |
| `twilio` | Form `To` and `Body` | 2xx, ID in `sid` | 4xx or 5xx, with `code` and `message` |
| `vonage` | Form `to` and `text` | Every `messages[].status` is `"0"` | Any other status, reason in `error-text` |
| `nigerianbulksms` | Query string `mobiles` and `message` | `{"status":"OK",...}` | `{"error":"Login denied.","errno":"103"}`, even with a 200 |
| `routemobile` | Query string `destination` and `message` | `1701\|number\|id` for each number | Any other four-digit code, such as `1032` |
| `smsbroadcast` | Form `to` and `message` | `OK: number: id` lines | `BAD:number:reason` or `ERROR: reason` |
| `tnz` | JSON `Destinations[].ToNumber` and `Message` | 2xx, ID in `MessageID` | `"Result":"Failed"` or `"Unauthorized"`, reason in `ErrorMessage` |
| `montnets` | JSON `mobile` and `content` | `"result":0`, ID in `msgid` | Any other `result`, reason in `desc` |
| `wirepick` | Query string `phone` and `text` | 2xx | 4xx or 5xx |
| `whatsapp` | JSON `to`, and `text.body` or the template's parameter | 2xx, ID in `messages[0].id` | An `error` object |

Any other 2xx reply counts as accepted, as in the PHP package. In tests, fake a refusal with the gateway's own error shape, not an empty body.

Nigeria Bulk SMS, Route Mobile and Wirepick take the username and password in the query string, because their APIs are built that way. Keep that in mind if a proxy in front of your app logs full request URLs.

## Queued notifications and retries

Queued notifications work as they do for Laravel Rust's own channels. If a gateway refuses a message with a 4xx status, the worker doesn't retry it, except for 408, 409 and 429. A refusal that comes back as 200 with an error in the body is retried, because Swissecho can't yet mark it as final (see [Limits](#limits)).

A queued notification's refusal happens on the worker, so the person who asked for the text never hears about it. When someone is waiting for the text, such as a login code, `send` it instead: it waits for the gateway, up to `SWISSECHO_TIMEOUT`, and returns the refusal so you can show an error. Put a rate limit on routes like that, because every text costs money.

## Testing

In tests, `notification::fake()` records Swissecho messages like any other channel:

```rust
let notifications = notification::fake();

notification::to(&user).send(LoginCode("4821".into())).await?;

notifications.assert_sent_where::<LoginCode>(|sent| {
    sent.message::<Swissecho>() == Some(&Message::new("Your login code is 4821"))
});
```

To test the request a gateway gets, fake the HTTP client instead. Set `SWISSECHO_ENABLED=true` in the test app, or the message is only logged:

```rust
let http = client::fake()
    .with("api.ng.termii.com/*", client::response().json(json!({ "message_id_str": "301" })))
    .prevent_stray_requests();

swissecho::sms("08031234567", Message::new("Hi").gateway("termii")).await?;

http.assert_sent(|request| request.data()["to"] == json!(["2348031234567"]));
```

Keep the value `client::fake()` returns in a variable. If it's dropped, the fake stops, and requests go to the real gateway.

For the gateways that use GET, the number is in the URL and `request.data()` is `Null`, so check the URL instead:

```rust
http.assert_sent(|request| request.url().contains("mobiles=2348031234567"));
```

## Coding agents

New Laravel Rust apps give coding agents skills in `.agents/skills/`. Swissecho ships one too. It teaches an agent:

- to use swissecho instead of the built-in `Sms` channel;
- to set up places and `.env`;
- to write tests that can't send a real message;
- not to promise features swissecho doesn't have yet.

Copy it from the version you installed, from the app's root:

```shell
cp -R "$(cargo metadata --format-version 1 | python3 -c 'import json,os,sys; print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == "swissecho"))')/skills/sending-sms-with-swissecho" .agents/skills/
```

Copy it again after you upgrade swissecho, so the skill matches the new version.

## Configuration reference

| Variable | Default | Means |
| --- | --- | --- |
| `SWISSECHO_ENABLED` | `false` | Send for real; off, log instead |
| `SWISSECHO_SENDER` | | The sender when nothing else names one |
| `SWISSECHO_SMS_GATEWAY` | `termii` | The gateway for a place that names none |
| `SWISSECHO_DEFAULT_PLACE` | | The place when the message and recipient name none |
| `SWISSECHO_TIMEOUT` | `30` | Seconds to wait for a gateway |
| `TERMII_API_KEY`, `TERMII_SENDER_ID` | | |
| `TERMII_URL` | `https://api.ng.termii.com/api/sms/send` | Termii gives each account a base URL; use yours |
| `TERMII_CHANNEL` | `dnd` | `dnd`, `generic` or `whatsapp` |
| `TWILIO_ACCOUNT_SID`, `TWILIO_AUTH_TOKEN` | | |
| `TWILIO_FROM` | | A Twilio number to send from |
| `TWILIO_MESSAGING_SERVICE_SID` | | Used instead of `TWILIO_FROM`, unless the message or recipient names a sender |
| `VONAGE_API_KEY`, `VONAGE_API_SECRET`, `VONAGE_FROM` | | `VONAGE_FROM` or a sender is required |
| `NIGERIANBULKSMS_USERNAME`, `NIGERIANBULKSMS_PASSWORD` | | |
| `NIGERIANBULKSMS_URL` | `https://portal.nigeriabulksms.com/api/` | |
| `ROUTEMOBILE_URL`, `ROUTEMOBILE_USERNAME`, `ROUTEMOBILE_PASSWORD`, `ROUTEMOBILE_SENDER_ID` | | Route Mobile gives each account its own URL |
| `SMSBRC_DOTCOM_DOT_AU_USERNAME`, `SMSBRC_DOTCOM_DOT_AU_PASSWORD` | | |
| `SMSBRC_DOTCOM_DOT_AU_URL` | `https://api.smsbroadcast.com.au/api-adv.php` | |
| `TNZ_AUTH_TOKEN` (or `TNZ_API_KEY`) | | The v3 JWT token from the TNZ dashboard |
| `TNZ_URL` | `https://api.tnz.co.nz/api/v3.00/sms` | |
| `MONTNETS_SMS_URL`, `MONTNETS_SMS_USERNAME`, `MONTNETS_SMS_PASSWORD` | | |
| `WIREPICK_SMS_URL`, `WIREPICK_SMS_CLIENT`, `WIREPICK_SMS_PASSWORD`, `WIREPICK_SMS_AFFILIATE` | | |
| `WHATSAPP_ACCESS_TOKEN`, `WHATSAPP_PHONE_NUMBER_ID` | | |
| `WHATSAPP_CLOUD_HOST` | `https://graph.facebook.com` | |
| `WHATSAPP_CLOUD_API_VERSION` | `v21.0` | |
| `WHATSAPP_CLOUD_URL` | | A full URL, to pin a proxy |
| `WHATSAPP_PREVIEW_URL` | `false` | Show a preview card for a link |
| `WHATSAPP_TEMPLATE_NAME`, `WHATSAPP_TEMPLATE_LANGUAGE` | `en_US` for the language | See [WhatsApp](#whatsapp) |

Termii, SMS Broadcast, Route Mobile and Vonage refuse a message with no sender. For these, Swissecho stops before sending and says which variable to set, even while `SWISSECHO_ENABLED` is off. Only Termii, Twilio, Vonage and Route Mobile have a sender variable of their own; every other gateway uses `SWISSECHO_SENDER` or the message's `.sender()`.

## Limits

These are the gaps in 0.1. They are listed so you can plan around them:

- **No voice calls, delivery-report webhooks, or after-send event yet.** The PHP package has all three.
- **Some refusals are retried when queued.** Laravel Rust doesn't yet let a package mark a 200-with-error refusal as final.
- **A queued retry resends to every number.** For per-number gateways, that includes numbers that already got the message.
- **Swissecho is a channel beside Laravel Rust's built-in `Sms`, not a sender inside it.** Laravel Rust's SMS senders are a closed list. So `laravel::sms::to(..)` doesn't reach these gateways; use `swissecho::sms` instead.
- **Tested against each provider's documented request and reply formats.** Every gateway is tested that way, and the whole package has been run in a Laravel Rust app over real HTTP. No live provider account has been used yet, so please open an issue if a provider replies differently.

## License

MIT

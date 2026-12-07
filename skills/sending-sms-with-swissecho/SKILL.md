---
name: sending-sms-with-swissecho
description: Sends SMS and WhatsApp messages from a Laravel for Rust application with the swissecho crate, which routes each message by country ("place") across Termii, Twilio, Vonage, Nigeria Bulk SMS, Route Mobile, SMS Broadcast, TNZ, Montnets, Wirepick, and Meta's WhatsApp Cloud API. Use when adding or changing SMS or WhatsApp notifications, login or one-time codes by text, per-country gateway routing, swissecho configuration or `.env` values, or tests that involve any of these.
---

# Sending SMS and WhatsApp with Swissecho

## 1. Read the Installed README First

This skill covers the patterns and the traps. The swissecho crate's README is the full reference for the exact version this application depends on: every gateway, every environment variable, and the current limits. Find it with:

```sh
.agents/skills/sending-sms-with-swissecho/scripts/readme-path.sh
```

Never guess swissecho APIs from the PHP package of the same name. The Rust crate is a different API.

## 2. Swissecho or the Built-in `laravel::sms`?

| Need | Use |
| --- | --- |
| Telnyx only | Laravel's built-in `laravel::sms` and `#[via(Sms)]` |
| Any swissecho gateway, per-country routing, or WhatsApp | `swissecho::Swissecho` / `swissecho::WhatsApp` channels, or `swissecho::sms` / `swissecho::whatsapp` |

If the application already depends on swissecho, use it for every SMS unless the user asks otherwise. `laravel::sms::to(..)`, `SMS_SENDER`, and `sms::fake()` never reach swissecho's gateways, because swissecho is a separate notification channel, not a sender inside `laravel::sms`.

## 3. Setup

1. `cargo add swissecho`. Swissecho 0.2 needs `laravel-rust` 0.2; on `laravel-rust` 0.1, use `cargo add swissecho@0.1`. A mismatch builds two copies of `laravel-rust`, and the provider then fails to compile.
2. Register the provider in `src/app.rs`, inside `configure()`:

   ```rust
   Application::configure()
       .with_providers(|providers| {
           providers.add(swissecho::SwissechoServiceProvider);
       })
       // ...the rest of the existing chain
   ```

3. Add the settings to `.env` and `.env.example`. Leave secret values empty in `.env.example`:

   ```ini
   SWISSECHO_ENABLED=false
   SWISSECHO_DEFAULT_PLACE=
   SWISSECHO_SENDER=MyShop
   NIGERIANBULKSMS_USERNAME=
   NIGERIANBULKSMS_PASSWORD=
   ```

   - While `SWISSECHO_ENABLED` is not `true`, nothing is sent. Each message, text included, is written to the log at INFO and reported as sent (`mocked: true`). Tell the user it must be `true` in production. Otherwise the feature looks finished, nobody receives a text, and one-time codes end up in the logs.
   - Set `SWISSECHO_DEFAULT_PLACE` only when every user without a place of their own is in that one country. A recipient with no place is sent with the default place's dialling code and gateway, so a default of `nga` sends a foreign number written without `+` to Nigeria.
   - Termii, SMS Broadcast, Route Mobile, and Vonage need a sender ID. Without one, swissecho returns an error before it checks `SWISSECHO_ENABLED`, so set the sender on development machines too. Only Termii (`TERMII_SENDER_ID`), Twilio (`TWILIO_FROM`), Vonage (`VONAGE_FROM`), and Route Mobile (`ROUTEMOBILE_SENDER_ID`) have a sender variable of their own; every other gateway uses `SWISSECHO_SENDER` or the message's `.sender()`.
   - Quote any value that contains a space or `#`: `NIGERIANBULKSMS_PASSWORD="p@ss word"`. Unquoted, the app refuses to start.
   - Each gateway needs its own credentials. Get the variable names from the README's configuration reference; don't invent them.
4. In `src/testing.rs`, add `("SWISSECHO_ENABLED", "false")` to `with_envs`, so no test can send a real message even if `.env` turns sending on.

## 4. Notifications (the Usual Path)

Put the notification in `src/notifications.rs`. Import the `notification` attribute on its own line. `use laravel::notification::{self, ...}` does not bring in the attribute and fails to compile.

```rust
use laravel::notification;
use swissecho::{Message, Swissecho, WhatsApp};

use crate::models::User;

pub struct LoginCode(pub String);

#[notification]
impl LoginCode {
    #[via(Swissecho)]
    fn sms(&self, _: &User) -> laravel::Result<Message> {
        Ok(Message::new(format!("Your login code is {}", self.0)))
    }

    #[via(WhatsApp)]
    fn whatsapp(&self, _: &User) -> laravel::Result<String> {
        Ok(format!("Your login code is {}", self.0))
    }
}
```

The model says where it receives messages. The place must be a configured place code such as `nga`, so map however the app stores countries (here, ISO codes in a `country` field). Return `None` to skip the channel for a user with no number or a country you don't send to; never send a recipient with no place, which falls back to `SWISSECHO_DEFAULT_PLACE`. Keep this next to the model in `src/models/`:

```rust
use laravel::notification::Receives;
use swissecho::{Recipient, Swissecho};

impl Receives<Swissecho> for User {
    fn route(&self) -> Option<Recipient> {
        let place = match self.country.to_uppercase().as_str() {
            "NG" => "nga",
            "AU" => "aus",
            _ => return None,
        };

        Some(Recipient::new(self.phone.clone()?).place(place))
    }
}
```

If the notification has a WhatsApp method, implement `Receives<WhatsApp>` too. When users get WhatsApp on the same number, return `<Self as Receives<Swissecho>>::route(self)` from it, so both channels share the one mapping.

Choose between sending and queueing:

- `notification::to(&user).queue(..)` keeps the response fast, but the caller never learns about a rejection: it fails on the worker. Use it for receipts, alerts, and reminders.
- `notification::to(&user).send(..)` waits for the gateway (up to `SWISSECHO_TIMEOUT`, 30 seconds by default) and returns its rejection as `Err`. Use it when the user is waiting for the text, such as a login code, and show them an error they can act on.

Things to get right:

- A `None` route skips that user silently, and `send` still returns `Ok`. When the caller must know that a message went out, such as for a login code, check the route first and return an error the caller can show.
- A text that costs money per request, such as a login code, needs a rate limit on its route, or it invites SMS-pumping fraud.
- Pass numbers exactly as users typed them (`0803 123 4567`, `+234 803 123 4567`). Swissecho formats each one for its place. Don't strip or prefix numbers yourself.
- A gateway's refusal makes `send` return `Err` with the gateway's reason, such as `the tnz gateway refused the message: Invalid token`.
- WhatsApp only delivers free text to people who messaged the business in the last 24 hours. For anyone else, set `WHATSAPP_TEMPLATE_NAME` to an approved template, and the text becomes its one body parameter.

## 5. Places and Routing

A place is a short code, such as `nga`, `gha`, `ken`, `aus`, or `nzl` (built in), that carries a dialling code and, optionally, its own gateway. Add or change places in `src/app.rs`:

```rust
use swissecho::config::{Place, Settings};

Application::configure()
    .with_config(|config, _| {
        let swissecho = config.section_mut::<Settings>();
        swissecho.places.insert("usa", Place::new("1").via("twilio"));
        swissecho.places.insert("nga", Place::new("234").via("termii"));
    })
```

Each choice goes from the most specific setting to the least:

| Choice | Order |
| --- | --- |
| Place | `Message::place` → `Recipient::place` → `SWISSECHO_DEFAULT_PLACE` |
| Gateway | `Message::gateway` → the place's gateway → `SWISSECHO_SMS_GATEWAY` (default `termii`) |
| Sender | `Message::sender` → `Recipient::sender` → the gateway's own sender variable → `SWISSECHO_SENDER` |

If the model stores countries some other way (ISO alpha-2 codes, names, dialling codes), map them to the configured place codes in `route`, as in section 4. Don't add a place per spelling.

The app refuses to start if `SWISSECHO_SMS_GATEWAY`, a place's gateway, or `SWISSECHO_DEFAULT_PLACE` names something that doesn't exist. Fix the name; don't remove the check.

## 6. Sending Without a Notification

`swissecho::sms(to, message)` and `swissecho::whatsapp(to, message)` send immediately and return `Vec<SendResult>`, one per gateway request. A refusal is **not** an error here: it comes back as a result with `success: false`. Always check the results:

```rust
let results = swissecho::sms(Recipient::new("0412 345 678").place("aus"), "Your order has shipped").await?;

if let Some(refused) = results.iter().find(|result| !result.success) {
    return Err(laravel::Error::msg(format!(
        "{} refused the SMS: {}",
        refused.gateway,
        refused.error_message.as_deref().unwrap_or("no reason given")
    )));
}
```

`Err` means nothing could be tried: no place, an unknown gateway, a missing credential, or a gateway that couldn't be reached.

## 7. Testing

Bind every fake to a named variable. A dropped `client::fake()` stops faking immediately, and the next request goes to the real gateway, with real credentials and real cost.

- **Most tests:** check that the notification was sent, with `notification::fake()`:

  ```rust
  let notifications = notification::fake();

  notification::to(&user).send(LoginCode("4821".into())).await?;

  notifications.assert_sent_where::<LoginCode>(|sent| {
      sent.message::<Swissecho>() == Some(&Message::new("Your login code is 4821"))
  });
  ```

- **Checking the request a gateway gets:** use an app factory with sending turned on and fake credentials, block every real request, and pass the factory to the test:

  ```rust
  use laravel::http::client;
  use laravel::testing::prelude::*;
  use swissecho::Message;

  fn sending() -> Application {
      app::testing::configure()
          .with_envs([("SWISSECHO_ENABLED", "true"), ("TERMII_API_KEY", "test-key")])
          .create()
  }

  #[laravel::test(app = sending)]
  async fn login_codes_go_through_termii() -> laravel::Result<()> {
      let http = client::fake()
          .with("api.ng.termii.com/*", client::response().json(json!({ "message_id_str": "301" })))
          .prevent_stray_requests();

      let results = swissecho::sms("08031234567", Message::new("Hi").place("nga").gateway("termii")).await?;

      assert!(results.iter().all(|result| result.success));
      http.assert_sent(|request| request.data()["to"] == json!(["2348031234567"]));
      Ok(())
  }
  ```

- Fake each gateway with the reply shapes in the README's "Gateway replies" table. That table also says where each gateway puts the number and text. For the GET gateways (Nigeria Bulk SMS, Route Mobile, Wirepick) they are in the URL's query string, and `request.data()` is `Null`, so check `request.url()` instead.
- Fake a rejection with the gateway's own error shape. A 2xx reply that isn't a known error counts as accepted, so an empty or wrong fake makes a test pass when it shouldn't.
- Never put real credentials in tests, `.env.testing`, or fixtures.

## 8. Limits to Tell the User About

- No voice calls, delivery-report webhooks, or after-send event yet.
- A queued notification is retried when a gateway refuses with HTTP 200 and an error in the body, because swissecho can't yet mark that refusal as final. A 4xx refusal (other than 408, 409, and 429) is not retried.
- A queued retry resends to every number in the message, including numbers that already got it.

Don't promise features beyond these. Check the README's Limits section for the installed version.

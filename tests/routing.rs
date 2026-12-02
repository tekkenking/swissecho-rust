//! How a message finds its place, gateway, sender and numbers.

mod support;

use laravel::http::{Method, client};
use serde_json::json;
use support::{app, fake, query};
use swissecho::{Message, Recipient};

const NGA: [(&str, &str); 4] = [
    ("SWISSECHO_DEFAULT_PLACE", "nga"),
    ("SWISSECHO_SENDER", "MyShop"),
    ("NIGERIANBULKSMS_USERNAME", "ada"),
    ("NIGERIANBULKSMS_PASSWORD", "secret"),
];

#[tokio::test]
async fn the_default_place_routes_a_local_number_through_its_gateway() {
    app(&NGA)
        .scope(async || {
            let http = fake()
                .with(
                    "portal.nigeriabulksms.com/*",
                    client::response().json(json!({ "status": "OK", "count": 1 })),
                )
                .prevent_stray_requests();

            let results = swissecho::sms("0803 123 4567", "Your code is 4821")
                .await
                .unwrap();

            assert!(results[0].success, "{results:?}");
            assert_eq!(results[0].gateway, "nigerianbulksms");
            assert_eq!(results[0].to, ["2348031234567"]);
            http.assert_sent_count(1).assert_sent(|request| {
                let query = query(request);
                request.method() == Method::GET
                    && request
                        .url()
                        .starts_with("https://portal.nigeriabulksms.com/api/?")
                    && query["username"] == "ada"
                    && query["password"] == "secret"
                    && query["message"] == "Your code is 4821"
                    && query["sender"] == "MyShop"
                    && query["mobiles"] == "2348031234567"
                    && query["verbose"] == "true"
            });
        })
        .await;
}

#[tokio::test]
async fn the_recipients_place_wins_over_the_default() {
    let mut envs = NGA.to_vec();
    envs.extend([
        ("SMSBRC_DOTCOM_DOT_AU_USERNAME", "bruce"),
        ("SMSBRC_DOTCOM_DOT_AU_PASSWORD", "pw"),
    ]);
    app(&envs)
        .scope(async || {
            let http = fake()
                .with(
                    "api.smsbroadcast.com.au/*",
                    client::response().body("OK: 61412345678: 2942263"),
                )
                .prevent_stray_requests();

            let results = swissecho::sms(Recipient::new("0412 345 678").place("AUS"), "G'day")
                .await
                .unwrap();

            assert_eq!(results[0].gateway, "smsbroadcast");
            assert_eq!(results[0].message_id.as_deref(), Some("2942263"));
            http.assert_sent(|request| {
                let form = request.data();
                request.method() == Method::POST
                    && form["username"] == "bruce"
                    && form["to"] == "61412345678"
                    && form["from"] == "MyShop"
                    && form["message"] == "G'day"
                    && form["ref"]
                        .as_str()
                        .is_some_and(|reference| reference.len() == 10)
            });
        })
        .await;
}

#[tokio::test]
async fn the_messages_gateway_and_sender_win_over_everything() {
    let mut envs = NGA.to_vec();
    envs.extend([("TERMII_API_KEY", "tk"), ("TERMII_SENDER_ID", "TermiiId")]);
    app(&envs)
        .scope(async || {
            let http = fake()
                .with(
                    "api.ng.termii.com/*",
                    client::response().json(json!({ "message_id_str": "301" })),
                )
                .prevent_stray_requests();
            let to = Recipient::new("08031234567").sender("RecipientId");

            swissecho::sms(
                to.clone(),
                Message::new("Hi").gateway("termii").sender("MessageId"),
            )
            .await
            .unwrap();
            swissecho::sms(to, Message::new("Hi").gateway("termii"))
                .await
                .unwrap();

            let senders: Vec<_> = http
                .sent()
                .iter()
                .map(|request| request.data()["from"].clone())
                .collect();
            assert_eq!(senders, [json!("MessageId"), json!("RecipientId")]);
        })
        .await;
}

#[tokio::test]
async fn the_gateways_own_sender_wins_over_the_global_one() {
    let mut envs = NGA.to_vec();
    envs.extend([("TERMII_API_KEY", "tk"), ("TERMII_SENDER_ID", "TermiiId")]);
    app(&envs)
        .scope(async || {
            let http = fake().with("api.ng.termii.com/*", client::response().json(json!({})));

            swissecho::sms("08031234567", Message::new("Hi").gateway("termii"))
                .await
                .unwrap();

            http.assert_sent(|request| request.data()["from"] == "TermiiId");
        })
        .await;
}

#[tokio::test]
async fn a_gateway_that_needs_a_sender_stops_before_sending_without_one() {
    app(&[("SWISSECHO_DEFAULT_PLACE", "nga"), ("TERMII_API_KEY", "tk")])
        .scope(async || {
            let http = fake();

            let error = swissecho::sms("08031234567", Message::new("Hi").gateway("termii"))
                .await
                .unwrap_err();

            assert!(
                error
                    .to_string()
                    .contains("termii gateway needs a sender ID"),
                "{error}"
            );
            http.assert_nothing_sent();
        })
        .await;
}

#[tokio::test]
async fn a_message_with_no_place_says_how_to_set_one() {
    app(&[])
        .scope(async || {
            let error = swissecho::sms("08031234567", "Hi").await.unwrap_err();

            assert!(
                error.to_string().contains("set SWISSECHO_DEFAULT_PLACE"),
                "{error}"
            );
            assert!(
                error
                    .to_string()
                    .contains("aus, gbr, gha, ken, nga, nzl, usa"),
                "{error}"
            );
        })
        .await;
}

#[tokio::test]
async fn an_unknown_place_or_gateway_is_named_in_the_error() {
    app(&NGA)
        .scope(async || {
            let place = swissecho::sms(Recipient::new("1").place("fra"), "Hi")
                .await
                .unwrap_err();
            let gateway = swissecho::sms("1", Message::new("Hi").gateway("pigeon"))
                .await
                .unwrap_err();

            assert!(
                place
                    .to_string()
                    .contains("the place `fra` isn't configured"),
                "{place}"
            );
            assert!(
                gateway.to_string().contains("no gateway named `pigeon`"),
                "{gateway}"
            );
        })
        .await;
}

#[tokio::test]
async fn a_missing_credential_names_its_variable() {
    app(&[("SWISSECHO_DEFAULT_PLACE", "nga")])
        .scope(async || {
            let error = swissecho::sms("08031234567", "Hi").await.unwrap_err();

            assert!(
                error.to_string().contains("set NIGERIANBULKSMS_USERNAME"),
                "{error}"
            );
        })
        .await;
}

#[tokio::test]
async fn nothing_is_sent_while_swissecho_is_not_live() {
    let mut envs = NGA.to_vec();
    envs.push(("SWISSECHO_ENABLED", "false"));
    app(&envs)
        .scope(async || {
            let http = fake();

            let results = swissecho::sms("08031234567", "Hi").await.unwrap();

            assert!(results[0].success && results[0].mocked);
            assert_eq!(results[0].to, ["2348031234567"]);
            http.assert_nothing_sent();
        })
        .await;
}

#[tokio::test]
async fn a_refusal_is_a_failed_result_not_an_error() {
    app(&NGA)
        .scope(async || {
            let _http = fake().with(
                "portal.nigeriabulksms.com/*",
                client::response().json(json!({ "error": "Login denied.", "errno": "103" })),
            );

            let results = swissecho::sms("08031234567", "Hi").await.unwrap();

            assert!(!results[0].success);
            assert_eq!(results[0].error_code.as_deref(), Some("103"));
            assert_eq!(results[0].error_message.as_deref(), Some("Login denied."));
            assert_eq!(results[0].status, Some(200));
        })
        .await;
}

#[tokio::test]
async fn an_unreachable_gateway_is_an_error() {
    app(&NGA)
        .scope(async || {
            let _http = fake().with("portal.nigeriabulksms.com/*", client::failed_connection());

            let error = swissecho::sms("08031234567", "Hi").await.unwrap_err();

            assert!(
                error
                    .to_string()
                    .contains("couldn't reach the nigerianbulksms gateway"),
                "{error:#}"
            );
        })
        .await;
}

#[tokio::test]
async fn the_app_wont_boot_with_a_gateway_that_doesnt_exist() {
    let error = app(&[("SWISSECHO_SMS_GATEWAY", "pigeon")])
        .boot()
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("SWISSECHO_SMS_GATEWAY names the gateway `pigeon`"),
        "{error:#}"
    );

    let error = app(&[("SWISSECHO_DEFAULT_PLACE", "fra")])
        .boot()
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("SWISSECHO_DEFAULT_PLACE is `fra`"),
        "{error:#}"
    );
}

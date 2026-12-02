//! Each gateway's request, checked against the provider's documented format.

mod support;

use laravel::http::{Method, client};
use serde_json::json;
use support::{app, fake, query};
use swissecho::{Message, Recipient};

#[tokio::test]
async fn termii_posts_json_with_the_numbers_as_a_list() {
    app(&[("TERMII_API_KEY", "tk"), ("SWISSECHO_SENDER", "MyShop")])
        .scope(async || {
            let http = fake().with(
                "api.ng.termii.com/*",
                client::response().json(json!({ "message_id_str": "301" })),
            );

            let to = Recipient::many(["08031234567", "08097654321"]).place("nga");
            let results = swissecho::sms(to, Message::new("Hi").gateway("termii"))
                .await
                .unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("301"));
            http.assert_sent(|request| {
                request.method() == Method::POST
                    && request.url() == "https://api.ng.termii.com/api/sms/send"
                    && request.data()
                        == json!({
                            "api_key": "tk",
                            "channel": "dnd",
                            "to": ["2348031234567", "2348097654321"],
                            "from": "MyShop",
                            "sms": "Hi",
                            "type": "plain",
                        })
            });
        })
        .await;
}

#[tokio::test]
async fn twilio_sends_one_form_per_number_through_the_messaging_service() {
    let envs = [
        ("TWILIO_ACCOUNT_SID", "AC123"),
        ("TWILIO_AUTH_TOKEN", "secret"),
        ("TWILIO_FROM", "+15005550006"),
        ("TWILIO_MESSAGING_SERVICE_SID", "MG456"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "api.twilio.com/*",
                client::response().status(201).json(json!({ "sid": "SM1" })),
            );

            let to = Recipient::many(["(212) 555-0123", "+1 646 555 0199"]).place("usa");
            let results = swissecho::sms(to, "Hi").await.unwrap();

            assert_eq!(results.len(), 2);
            let sent = http.sent();
            let numbers: Vec<_> = sent
                .iter()
                .map(|request| request.data()["To"].clone())
                .collect();
            assert_eq!(numbers, [json!("+12125550123"), json!("+16465550199")]);
            for request in &sent {
                assert_eq!(
                    request.url(),
                    "https://api.twilio.com/2010-04-01/Accounts/AC123/Messages.json"
                );
                assert_eq!(
                    request.header("authorization"),
                    Some("Basic QUMxMjM6c2VjcmV0")
                );
                assert_eq!(request.data()["MessagingServiceSid"], "MG456");
                assert!(request.data()["From"].is_null());
            }
        })
        .await;
}

#[tokio::test]
async fn twilio_uses_from_when_the_message_chooses_a_sender() {
    let envs = [
        ("TWILIO_ACCOUNT_SID", "AC123"),
        ("TWILIO_AUTH_TOKEN", "secret"),
        ("TWILIO_MESSAGING_SERVICE_SID", "MG456"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "api.twilio.com/*",
                client::response().status(201).json(json!({ "sid": "SM1" })),
            );

            swissecho::sms(
                Recipient::new("2125550123").place("usa"),
                Message::new("Hi").sender("+15005550006"),
            )
            .await
            .unwrap();

            http.assert_sent(|request| {
                request.data()["From"] == "+15005550006"
                    && request.data()["MessagingServiceSid"].is_null()
            });
        })
        .await;
}

#[tokio::test]
async fn vonage_posts_a_form_per_number_without_the_plus() {
    let envs = [
        ("VONAGE_API_KEY", "key"),
        ("VONAGE_API_SECRET", "sec"),
        ("VONAGE_FROM", "MyShop"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "rest.nexmo.com/*",
                client::response().json(json!({ "messages": [{ "status": "0", "message-id": "0A01" }] })),
            );

            let results = swissecho::sms(Recipient::new("07700 900000").place("gbr"), "Hi").await.unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("0A01"));
            http.assert_sent(|request| {
                request.url() == "https://rest.nexmo.com/sms/json"
                    && request.data()
                        == json!({ "api_key": "key", "api_secret": "sec", "to": "447700900000", "from": "MyShop", "text": "Hi" })
            });
        })
        .await;
}

#[tokio::test]
async fn tnz_posts_numbers_with_a_plus_and_a_bearer_token() {
    app(&[("TNZ_API_KEY", "jwt"), ("SWISSECHO_SENDER", "+6421000001")])
        .scope(async || {
            let http = fake().with(
                "api.tnz.co.nz/*",
                client::response().json(json!({ "Result": "Success", "MessageID": "M1" })),
            );

            let results = swissecho::sms(Recipient::new("021 123 4567").place("nzl"), "Kia ora")
                .await
                .unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("M1"));
            http.assert_sent(|request| {
                request.url() == "https://api.tnz.co.nz/api/v3.00/sms"
                    && request.header("authorization") == Some("Bearer jwt")
                    && request.data()
                        == json!({
                            "Message": "Kia ora",
                            "Destinations": [{ "ToNumber": "+64211234567" }],
                            "FromNumber": "6421000001",
                        })
            });
        })
        .await;
}

#[tokio::test]
async fn tnz_leaves_out_a_sender_that_isnt_a_number() {
    app(&[("TNZ_AUTH_TOKEN", "jwt"), ("SWISSECHO_SENDER", "MyShop")])
        .scope(async || {
            let http = fake().with(
                "api.tnz.co.nz/*",
                client::response().json(json!({ "Result": "Success" })),
            );

            swissecho::sms(Recipient::new("0211234567").place("nzl"), "Hi")
                .await
                .unwrap();

            http.assert_sent(|request| request.data()["FromNumber"].is_null());
        })
        .await;
}

#[tokio::test]
async fn montnets_posts_a_signed_password_and_a_timestamp() {
    let envs = [
        (
            "MONTNETS_SMS_URL",
            "https://sms.example.com/sms/v2/std/single_send",
        ),
        ("MONTNETS_SMS_USERNAME", "j10000"),
        ("MONTNETS_SMS_PASSWORD", "secret"),
        ("SWISSECHO_SENDER", "88"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "sms.example.com/*",
                client::response().json(json!({ "result": 0, "msgid": 77 })),
            );

            let results = swissecho::sms(
                Recipient::new("08031234567").place("nga"),
                Message::new("Hi").gateway("montnets"),
            )
            .await
            .unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("77"));
            let data = http.sent()[0].data();
            let timestamp = data["timestamp"].as_str().unwrap();
            assert_eq!(timestamp.len(), 10);
            assert_eq!(data["userid"], "j10000");
            assert_eq!(data["pwd"].as_str().unwrap().len(), 32);
            assert_eq!(data["mobile"], "2348031234567");
            assert_eq!(data["exno"], "88");
            assert_eq!(data["content"], "Hi");
        })
        .await;
}

#[tokio::test]
async fn routemobile_sends_a_get_with_comma_separated_numbers() {
    let envs = [
        (
            "ROUTEMOBILE_URL",
            "https://rslr.connectbind.com/bulksms/bulksms",
        ),
        ("ROUTEMOBILE_USERNAME", "u"),
        ("ROUTEMOBILE_PASSWORD", "p"),
        ("ROUTEMOBILE_SENDER_ID", "MyShop"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "rslr.connectbind.com/*",
                client::response().body("1701|2348031234567|id1,1701|2348097654321|id2"),
            );

            let to = Recipient::many(["08031234567", "08097654321"]).place("nga");
            let results = swissecho::sms(to, Message::new("Hi & bye").gateway("routemobile"))
                .await
                .unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("id1,id2"));
            http.assert_sent(|request| {
                let query = query(request);
                request.method() == Method::GET
                    && query["destination"] == "2348031234567,2348097654321"
                    && query["source"] == "MyShop"
                    && query["message"] == "Hi & bye"
                    && query["type"] == "0"
                    && query["dlr"] == "0"
            });
        })
        .await;
}

#[tokio::test]
async fn wirepick_sends_a_get_and_trusts_the_status() {
    let envs = [
        ("WIREPICK_SMS_URL", "https://api.wirepick.com/httpsms/send"),
        ("WIREPICK_SMS_CLIENT", "c"),
        ("WIREPICK_SMS_PASSWORD", "p"),
        ("WIREPICK_SMS_AFFLIATE", "a"),
        ("SWISSECHO_SENDER", "MyShop"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "api.wirepick.com/*",
                client::response().body("<sms>ok</sms>"),
            );

            let results = swissecho::sms(Recipient::new("024 123 4567").place("gha"), "Hi")
                .await
                .unwrap();

            assert!(results[0].success);
            http.assert_sent(|request| {
                let query = query(request);
                query["phone"] == "233241234567"
                    && query["affiliate"] == "a"
                    && query["from"] == "MyShop"
            });
        })
        .await;
}

#[tokio::test]
async fn whatsapp_posts_text_to_the_cloud_api() {
    let envs = [
        ("WHATSAPP_ACCESS_TOKEN", "EAAG"),
        ("WHATSAPP_PHONE_NUMBER_ID", "1055"),
        ("SWISSECHO_DEFAULT_PLACE", "nga"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with(
                "graph.facebook.com/*",
                client::response().json(json!({ "messages": [{ "id": "wamid.1" }] })),
            );

            let results = swissecho::whatsapp("08031234567", "Hi").await.unwrap();

            assert_eq!(results[0].message_id.as_deref(), Some("wamid.1"));
            http.assert_sent(|request| {
                request.url() == "https://graph.facebook.com/v21.0/1055/messages"
                    && request.header("authorization") == Some("Bearer EAAG")
                    && request.data()
                        == json!({
                            "messaging_product": "whatsapp",
                            "recipient_type": "individual",
                            "to": "2348031234567",
                            "type": "text",
                            "text": { "preview_url": false, "body": "Hi" },
                        })
            });
        })
        .await;
}

#[tokio::test]
async fn whatsapp_sends_the_configured_template() {
    let envs = [
        ("WHATSAPP_ACCESS_TOKEN", "EAAG"),
        ("WHATSAPP_PHONE_NUMBER_ID", "1055"),
        ("WHATSAPP_TEMPLATE_NAME", "otp"),
        ("WHATSAPP_TEMPLATE_LANGUAGE", "en"),
    ];
    app(&envs)
        .scope(async || {
            let http = fake().with("graph.facebook.com/*", client::response().json(json!({ "messages": [] })));

            swissecho::whatsapp(Recipient::new("08031234567").place("nga"), "4821").await.unwrap();

            http.assert_sent(|request| {
                request.data()["template"]
                    == json!({
                        "name": "otp",
                        "language": { "code": "en" },
                        "components": [{ "type": "body", "parameters": [{ "type": "text", "text": "4821" }] }],
                    })
            });
        })
        .await;
}

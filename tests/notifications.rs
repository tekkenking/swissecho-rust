//! The channels, used the way an application uses them.

mod support;

use laravel::http::client;
use laravel::notification;
use laravel::notification::Receives;
use serde_json::json;
use support::{app, fake};
use swissecho::{Message, Recipient, Swissecho, WhatsApp};

struct User {
    phone: Option<String>,
    country: &'static str,
}

impl Receives<Swissecho> for User {
    fn route(&self) -> Option<Recipient> {
        Some(Recipient::new(self.phone.clone()?).place(self.country))
    }
}

impl Receives<WhatsApp> for User {
    fn route(&self) -> Option<Recipient> {
        Some(Recipient::new(self.phone.clone()?).place(self.country))
    }
}

struct LoginCode {
    code: &'static str,
}

#[notification]
impl LoginCode {
    #[via(Swissecho)]
    fn sms(&self, _: &User) -> laravel::Result<Message> {
        Ok(Message::new(format!("Your code is {}", self.code)))
    }

    #[via(WhatsApp)]
    fn whatsapp(&self, _: &User) -> laravel::Result<String> {
        Ok(format!("Your code is {}", self.code))
    }
}

const ENVS: [(&str, &str); 6] = [
    ("SWISSECHO_SENDER", "MyShop"),
    ("NIGERIANBULKSMS_USERNAME", "ada"),
    ("NIGERIANBULKSMS_PASSWORD", "secret"),
    ("TNZ_AUTH_TOKEN", "jwt"),
    ("WHATSAPP_ACCESS_TOKEN", "EAAG"),
    ("WHATSAPP_PHONE_NUMBER_ID", "1055"),
];

#[tokio::test]
async fn each_user_is_reached_through_their_countrys_gateway() {
    app(&ENVS)
        .scope(async || {
            let http = fake()
                .with(
                    "portal.nigeriabulksms.com/*",
                    client::response().json(json!({ "status": "OK" })),
                )
                .with(
                    "api.tnz.co.nz/*",
                    client::response().json(json!({ "Result": "Success" })),
                )
                .with(
                    "graph.facebook.com/*",
                    client::response().json(json!({ "messages": [{ "id": "w" }] })),
                );
            let users = [
                User {
                    phone: Some("08031234567".into()),
                    country: "nga",
                },
                User {
                    phone: Some("021 123 4567".into()),
                    country: "nzl",
                },
                User {
                    phone: None,
                    country: "nga",
                },
            ];

            notification::to(&users[..])
                .send(LoginCode { code: "4821" })
                .await
                .unwrap();

            let hosts: Vec<String> = http
                .sent()
                .iter()
                .map(|request| {
                    url::Url::parse(request.url())
                        .unwrap()
                        .host_str()
                        .unwrap()
                        .to_owned()
                })
                .collect();
            assert_eq!(
                hosts,
                [
                    "portal.nigeriabulksms.com",
                    "graph.facebook.com",
                    "api.tnz.co.nz",
                    "graph.facebook.com"
                ]
            );
            http.assert_sent(|request| request.data()["Message"] == "Your code is 4821");
            http.assert_sent(|request| request.data()["to"] == "64211234567");
        })
        .await;
}

#[tokio::test]
async fn a_refusal_fails_the_notification_with_the_providers_reason() {
    app(&ENVS)
        .scope(async || {
            let _http = fake().with(
                "api.tnz.co.nz/*",
                client::response()
                    .status(401)
                    .json(json!({ "Result": "Unauthorized", "ErrorMessage": "Invalid token" })),
            );
            let user = User {
                phone: Some("0211234567".into()),
                country: "nzl",
            };

            let error = notification::to(&user)
                .send(LoginCode { code: "1" })
                .await
                .unwrap_err();

            assert!(
                format!("{error:#}").contains("the tnz gateway refused the message: Invalid token"),
                "{error:#}"
            );
        })
        .await;
}

#[tokio::test]
async fn the_fake_records_swissecho_messages() {
    app(&ENVS)
        .scope(async || {
            let notifications = notification::fake();
            let user = User {
                phone: Some("08031234567".into()),
                country: "nga",
            };

            notification::to(&user)
                .send(LoginCode { code: "4821" })
                .await
                .unwrap();

            notifications.assert_sent_where::<LoginCode>(|sent| {
                sent.message::<Swissecho>() == Some(&Message::new("Your code is 4821"))
                    && sent.message::<WhatsApp>() == Some(&Message::new("Your code is 4821"))
            });
        })
        .await;
}

/// What a queue worker checks before retrying: a refusal the provider meant for good.
fn refused_for_good(error: &laravel::Error) -> bool {
    error.chain().any(|source| {
        source
            .downcast_ref::<client::Error>()
            .is_some_and(client::Error::is_permanent)
    })
}

#[tokio::test]
async fn only_a_4xx_refusal_stops_a_queued_retry() {
    for (status, retried) in [(401, false), (429, true), (200, true)] {
        app(&ENVS)
            .scope(async || {
                let _http = fake().with(
                    "api.tnz.co.nz/*",
                    client::response()
                        .status(status)
                        .json(json!({ "Result": "Failed", "ErrorMessage": "Nope" })),
                );
                let user = User {
                    phone: Some("0211234567".into()),
                    country: "nzl",
                };

                let error = notification::to(&user)
                    .send(LoginCode { code: "1" })
                    .await
                    .unwrap_err();

                assert_eq!(
                    refused_for_good(&error),
                    !retried,
                    "HTTP {status}: {error:#}"
                );
            })
            .await;
    }
}

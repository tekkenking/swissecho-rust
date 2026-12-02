use laravel::notification;

use crate::message::{Message, Recipient};
use crate::send::{deliver_sms, deliver_whatsapp, ensure_sent};

/// The SMS channel. A notification picks it with a `#[via(Swissecho)]` method, and the notifiable
/// says where it receives it by implementing `Receives<Swissecho>`.
///
/// Each message goes through the gateway its place names, so one app can send Nigerian numbers
/// through Nigeria Bulk SMS and Australian ones through SMS Broadcast.
#[derive(Debug, Clone, Copy)]
pub struct Swissecho;

#[notification::channel(name = "swissecho")]
impl Swissecho {
    async fn send(route: Recipient, message: Message) -> laravel::Result<()> {
        ensure_sent(deliver_sms(route, message).await?)
    }

    fn check(message: &Message) -> laravel::Result<()> {
        check_text(message)
    }
}

/// The WhatsApp channel, through Meta's Cloud API. The notifiable implements
/// `Receives<WhatsApp>`; the place supplies the dialling code, as for SMS.
#[derive(Debug, Clone, Copy)]
pub struct WhatsApp;

#[notification::channel(name = "swissecho-whatsapp")]
impl WhatsApp {
    async fn send(route: Recipient, message: Message) -> laravel::Result<()> {
        ensure_sent(deliver_whatsapp(route, message).await?)
    }

    fn check(message: &Message) -> laravel::Result<()> {
        check_text(message)
    }
}

fn check_text(message: &Message) -> laravel::Result<()> {
    if message.text.trim().is_empty() {
        return Err(laravel::Error::msg("swissecho: the message has no text"));
    }

    Ok(())
}

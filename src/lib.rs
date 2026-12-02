//! SMS and WhatsApp notifications for Laravel Rust, routed per country.
//!
//! A port of the [Swissecho](https://github.com/tekkenking/swissecho) Laravel package. Each
//! message is routed by its *place* (such as `nga` or `aus`), which picks the gateway and the
//! dialling code, so one app can reach several countries through the provider that works best
//! in each.

mod channel;
pub mod config;
mod gateways;
mod message;
mod phone;
mod provider;
mod result;
mod send;

pub use channel::{Swissecho, WhatsApp};
pub use gateways::Gateway;
pub use message::{Message, Recipient};
pub use phone::normalise;
pub use provider::SwissechoServiceProvider;
pub use result::SendResult;
pub use send::{sms, whatsapp};

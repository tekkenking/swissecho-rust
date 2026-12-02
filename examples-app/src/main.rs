use std::process::ExitCode;

use laravel::Application;
use laravel::console::{Console, command};
use laravel::notification;
use laravel::notification::Receives;
use swissecho::{Message, Recipient, Swissecho, SwissechoServiceProvider, WhatsApp};

fn main() -> ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(SwissechoServiceProvider);
        })
        .run()
}

/// Send one SMS (or WhatsApp message) with swissecho and print each gateway result.
#[command("swissecho:send")]
pub async fn send(
    /// The number, as a user would type it.
    to: String,
    /// The text.
    text: String,
    #[arg(long)]
    place: Option<String>,
    #[arg(long)]
    gateway: Option<String>,
    #[arg(long)]
    whatsapp: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let mut recipient = Recipient::new(to);
    recipient.place = place;
    let mut message = Message::new(text);
    message.gateway = gateway;
    let results = if whatsapp { swissecho::whatsapp(recipient, message).await? } else { swissecho::sms(recipient, message).await? };
    for result in results {
        console.info(format!("{result:?}"));
    }

    Ok(())
}

struct User {
    phone: String,
    place: String,
}

impl Receives<Swissecho> for User {
    fn route(&self) -> Option<Recipient> {
        Some(Recipient::new(&self.phone).place(&self.place))
    }
}

impl Receives<WhatsApp> for User {
    fn route(&self) -> Option<Recipient> {
        Some(Recipient::new(&self.phone).place(&self.place))
    }
}

struct LoginCode(String);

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

/// Send a login-code notification to one user through both swissecho channels.
#[command("swissecho:notify")]
pub async fn notify(phone: String, place: String, console: &mut Console) -> laravel::Result<()> {
    let user = User { phone, place };
    notification::to(&user).send(LoginCode("4821".into())).await?;
    console.success("Notification sent.");

    Ok(())
}

// The README's remaining examples, compiled as written.
#[allow(dead_code)]
fn readme_places() -> laravel::foundation::ApplicationBuilder {
    use swissecho::config::{Place, Settings};

    Application::configure()
        .with_config(|config, _| {
            let swissecho = config.section_mut::<Settings>();
            swissecho.places.insert("usa", Place::new("1").via("twilio"));
            swissecho.places.insert("nga", Place::new("234").via("termii"));
            swissecho.places.remove("ken");
        })
}

#[allow(dead_code)]
async fn readme_direct() -> laravel::Result<()> {
    let results = swissecho::sms(
        Recipient::new("0412 345 678").place("aus"),
        Message::new("Your order has shipped").sender("MyShop"),
    ).await?;

    if let Some(refused) = results.iter().find(|result| !result.success) {
        println!("{} refused it: {:?}", refused.gateway, refused.error_message);
    }

    Ok(())
}

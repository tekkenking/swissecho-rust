use serde::{Deserialize, Serialize};

/// What a notifiable's number receives: the text, plus optional choices that win over the
/// recipient's and the config's.
///
/// ```
/// use swissecho::Message;
///
/// let message = Message::new("Your code is 4821").sender("MyShop").place("gha");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// The text to send.
    pub text: String,
    /// The sender ID or number, over the recipient's, the gateway's and `SWISSECHO_SENDER`.
    pub sender: Option<String>,
    /// The place (such as `nga`) that picks the gateway and the dialling code, over the
    /// recipient's and `SWISSECHO_DEFAULT_PLACE`.
    pub place: Option<String>,
    /// The gateway to send through, over the place's and `SWISSECHO_SMS_GATEWAY`.
    pub gateway: Option<String>,
}

impl Message {
    /// A message with this text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Send from this sender ID or number.
    #[must_use]
    pub fn sender(mut self, sender: impl Into<String>) -> Self {
        self.sender = Some(sender.into());
        self
    }

    /// Route the message as this place, such as `nga` or `aus`.
    #[must_use]
    pub fn place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// Send through this gateway, such as `termii`, whatever the place names.
    #[must_use]
    pub fn gateway(mut self, gateway: impl Into<String>) -> Self {
        self.gateway = Some(gateway.into());
        self
    }
}

impl From<String> for Message {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&str> for Message {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

/// Where a notifiable receives Swissecho: one or more numbers, and optionally the place they're
/// in and the sender they should see.
///
/// ```
/// use swissecho::Recipient;
///
/// let one: Recipient = "08031234567".into();
/// let many = Recipient::many(["08031234567", "08097654321"]).place("nga");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recipient {
    /// The numbers, as written. Each is formatted with the place's dialling code before sending.
    pub numbers: Vec<String>,
    /// The place the numbers are in, over `SWISSECHO_DEFAULT_PLACE`.
    pub place: Option<String>,
    /// The sender this recipient should see, over the gateway's and `SWISSECHO_SENDER`.
    pub sender: Option<String>,
}

impl Recipient {
    /// One number.
    #[must_use]
    pub fn new(number: impl Into<String>) -> Self {
        Self::many([number])
    }

    /// Several numbers, sent the same message.
    #[must_use]
    pub fn many<S: Into<String>>(numbers: impl IntoIterator<Item = S>) -> Self {
        Self {
            numbers: numbers.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// The place the numbers are in, such as `nga`.
    #[must_use]
    pub fn place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// The sender this recipient should see.
    #[must_use]
    pub fn sender(mut self, sender: impl Into<String>) -> Self {
        self.sender = Some(sender.into());
        self
    }
}

impl From<String> for Recipient {
    fn from(number: String) -> Self {
        Self::new(number)
    }
}

impl From<&str> for Recipient {
    fn from(number: &str) -> Self {
        Self::new(number)
    }
}

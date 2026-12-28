#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Passwords,
    Drive,
    Codes,
    Health,
    Settings,
}

impl Tab {
    pub fn of(kind: pandora_core::vault::model::Kind) -> Tab {
        use pandora_core::vault::model::Kind;
        match kind {
            Kind::Login | Kind::Passkey => Tab::Passwords,
            Kind::Note | Kind::File => Tab::Drive,
            Kind::Otp => Tab::Codes,
        }
    }
}

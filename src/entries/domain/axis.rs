use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Axis {
    #[default]
    Target,
    User,
}

impl Axis {
    pub const ALL: [Axis; 2] = [Axis::Target, Axis::User];
    pub fn label(self) -> &'static str {
        match self {
            Axis::Target => pandora_core::shared::i18n::t("Site"),
            Axis::User => pandora_core::shared::i18n::t("User"),
        }
    }
}

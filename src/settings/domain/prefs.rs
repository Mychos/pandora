use super::*;
use crate::entries::domain::{Axis, View};
use crate::shared::theme::Scheme;
use pandora_core::shared::i18n::Lang;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub lock_after: u64,
    pub clip_clear: u64,
    pub max_attempts: u32,
    pub retry_delay: u64,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub tries: HashMap<String, Tries>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub remotes: HashMap<String, Remote>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<Source>,
    #[serde(skip_serializing_if = "is_true")]
    pub remember: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub biometric: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub unlock_from_browser: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub browsers: Vec<String>,
    #[serde(skip_serializing_if = "is_true")]
    pub autofill: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub allow_capture: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub hide_unfocused: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub on_top: bool,
    pub view: View,
    pub axis: Axis,
    pub lang: Lang,
    pub theme: Scheme,
    #[serde(skip_serializing_if = "is_true")]
    pub update_check: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ssh_agent: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ssh_socket: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub breach_check: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skip: String,
}

fn is_false(v: &bool) -> bool {
    !*v
}
fn is_true(v: &bool) -> bool {
    *v
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            lock_after: DEFAULT_LOCK_AFTER,
            clip_clear: DEFAULT_CLIP_CLEAR,
            max_attempts: 0,
            retry_delay: 0,
            tries: HashMap::new(),
            remotes: HashMap::new(),
            sources: Vec::new(),
            stopped: Vec::new(),
            remember: true,
            biometric: false,
            unlock_from_browser: false,
            browsers: Vec::new(),
            autofill: true,
            allow_capture: true,
            hide_unfocused: true,
            on_top: false,
            view: View::List,
            axis: Axis::Target,
            lang: Lang::En,
            theme: Scheme::Dark,
            update_check: true,
            ssh_agent: false,
            ssh_socket: String::new(),
            breach_check: false,
            skip: String::new(),
        }
    }
}
impl Prefs {
    pub fn wait(&self, key: &str, now: u64) -> u64 {
        self.tries
            .get(key)
            .map_or(0, |t| t.until.saturating_sub(now))
    }
    pub fn opened(&mut self, key: &str) -> bool {
        self.tries.remove(key).is_some()
    }
}

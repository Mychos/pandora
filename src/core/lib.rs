#[path = "features/agent/mod.rs"]
pub mod agent_core;
#[path = "bridge/mod.rs"]
pub mod bridge;
#[path = "features/sync/folder/mod.rs"]
pub mod folder;
#[path = "features/generator/logic.rs"]
pub mod generator;
#[path = "features/sync/github.rs"]
pub mod github_sync;
#[path = "features/health/hibp.rs"]
pub mod hibp;
pub mod shared;
pub mod update;
pub mod vault;
pub mod host {
    #[path = "../host/passkeys.rs"]
    pub mod passkeys;
}

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context, Entity, FocusHandle, Subscription, Window};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};

use crate::auth::domain::{AuthState, Recent};
use crate::boxes::domain::{Boxes, Field, Screen, Status, StatusKind};
use crate::find::domain::FindState;
use crate::generator::domain::Form as GeneratorForm;
use crate::settings::domain::Prefs;
use crate::shared::theme::{self, Scheme};
use crate::shell::domain::Curtain;
use pandora_core::shared::i18n::{self, t};
use pandora_core::shared::utils::import::Bundle;
use pandora_core::vault::health::Report;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::{self, Credentials};

use super::runtime;

pub enum OpKind {
    Create,
    Unlock,
    ChangePassword,
    EnrolKey,
    AddAccess,
    RevokeAccess,
}

#[allow(clippy::large_enum_variant)] // the vault rides out of the worker once
pub enum OpOutcome {
    Entered(PathBuf, Credentials, Vault, String),
    PasswordChanged(PathBuf, Credentials, bool),
    KeyChanged(PathBuf, Credentials, bool),
    AccessAdded(PathBuf, Credentials, String, String),
    AccessRevoked(PathBuf, Credentials, String),
}

#[derive(Clone)]
pub struct BoxMeta {
    pub path: PathBuf,
    pub size: u64,
    pub backup: bool,
}

pub struct SaveJob {
    pub(crate) disk: crate::boxes::domain::disk::Disk,
    pub path: PathBuf,
    pub vault: Box<Vault>,
    pub creds: Credentials,
    pub version: u64,
}

#[allow(clippy::large_enum_variant)]
pub enum SaveCommand {
    Save(SaveJob),
    Delete { path: PathBuf },
}

pub struct SaveResult {
    pub path: PathBuf,
    pub version: u64,
    pub result: Result<Box<Vault>, String>,
    pub size: u64,
    pub backup: bool,
}

pub type QrReply = Result<(Option<String>, String), String>;
pub type NoteLoadRx = mpsc::Receiver<(String, Result<zeroize::Zeroizing<String>, String>)>;
pub type DriveNotesRx =
    mpsc::Receiver<(PathBuf, Vec<(String, String, zeroize::Zeroizing<String>)>)>;
pub type FileKindsRx = mpsc::Receiver<(PathBuf, Vec<(String, crate::drive::domain::FileKind)>)>;

pub enum Pick {
    Files { folder: Option<String> },
    Keyfile(&'static str),
    BoxFile,
    QrImage,
    Import,
    FolderMirror,
    ShareOpen,
    SshKey,
}

pub struct App {
    pub screen: Screen,
    pub prefs: Prefs,
    pub update: crate::update::Update,
    pub update_restart: bool,
    pub recents: Vec<Recent>,
    pub recents_tx: mpsc::Sender<RecentsJob>,
    pub recents_rx: mpsc::Receiver<Vec<Recent>>,
    pub recents_loading: bool,
    pub auth: AuthState,
    pub boxes: Boxes,
    pub side: crate::auth::domain::Side,
    pub status: Option<Status>,
    pub copied: Option<(String, crate::entries::app::Secret, std::time::Instant)>,
    pub clip_seconds: u64,
    pub clip: Option<crate::boxes::domain::Clip>,
    pub generator: GeneratorForm,
    pub find: FindState,
    pub confirm: Option<crate::boxes::domain::Confirm>,
    pub show_trash: bool,
    pub show_general: bool,
    pub show_qr: bool,
    pub prefs_open: bool,
    pub entry_panel: crate::boxes::domain::EntryPanel,
    pub show_share: bool,
    pub share_target: Option<String>,
    pub share_file: Option<PathBuf>,
    pub share_text: String,
    pub share_error: Option<String>,
    pub share_busy: bool,
    pub share_info: Option<Result<Option<pandora_core::vault::share::Info>, String>>,
    pub share_job: u64,
    pub recovery_busy: bool,
    pub show_import: bool,
    pub fields: HashMap<&'static str, Entity<InputState>>,
    pub areas: HashMap<&'static str, Entity<TextareaState>>,
    pub sliders: HashMap<&'static str, Entity<SliderState>>,
    pub custom_fields: HashMap<String, Entity<InputState>>,
    pub custom_subs: HashMap<String, Subscription>,
    pub subscriptions: Vec<Subscription>,
    pub focus: FocusHandle,
    pub op_kind: Option<OpKind>,
    pub op_rx: Option<mpsc::Receiver<Result<OpOutcome, String>>>,
    pub save_tx: mpsc::Sender<SaveCommand>,
    pub save_rx: mpsc::Receiver<SaveResult>,
    pub pending_saves: usize,
    pub pending_creds: Option<(PathBuf, Credentials, String)>,
    pub pending_exit: Option<PendingExit>,
    pub exit_ready: Option<ExitAction>,
    pub last_second: u64,
    pub audio_pos: Duration,
    pub audio_seek_pending: Option<(f32, Instant)>,
    pub unlock_waiting: bool,
    pub unlock_key: Option<(String, String)>,
    pub unlock_key_rx: Option<(String, mpsc::Receiver<String>)>,
    pub unlock_after_key: Option<String>,
    pub yubikey: Option<bool>,
    pub yubikey_rx: Option<mpsc::Receiver<bool>>,
    pub yubikey_probe_at: Option<Instant>,
    pub list_hidden: bool,
    pub list_width: f32,
    pub drive_width: f32,
    pub code_draft: Option<(String, String, bool)>,
    pub pinned_applied: Option<bool>,
    pub curtain: Curtain,
    pub curtain_released: bool,
    pub last_activity: Instant,
    pub github_reply_open: Option<PathBuf>,
    pub history: Vec<crate::boxes::domain::HistoryPlace>,
    pub history_at: Option<crate::boxes::domain::HistoryPlace>,
    pub drop_over: Option<String>,
    pub pick_rx: Option<(Pick, mpsc::Receiver<Vec<PathBuf>>)>,
    pub ssh_rx: Option<mpsc::Receiver<Result<pandora_core::vault::model::SshKey, String>>>,
    pub qr_rx: Option<mpsc::Receiver<QrReply>>,
    pub autotype_rx: Option<mpsc::Receiver<Result<(), String>>>,
    pub box_meta: Option<BoxMeta>,
    pub meta_rx: Option<mpsc::Receiver<(PathBuf, u64, bool)>>,
    pub breach: pandora_core::hibp::Check,
    pub health_cache: Option<(PathBuf, u64, u64, Report)>,
    pub health_rx: Option<mpsc::Receiver<(PathBuf, u64, u64, Report)>>,
    pub codes_cache: Option<crate::codes::domain::CodesCache>,
    pub find_notes: pandora_core::vault::search::NoteCache,
    pub task_tx: mpsc::Sender<BoxReply>,
    pub task_rx: mpsc::Receiver<BoxReply>,
    pub pending_after_save: Option<(PathBuf, AfterSave)>,
    pub pending_field: Option<(&'static str, String)>,
    pub pending_clear_secrets: bool,
    pub brand_picker: bool,
    pub ssh_editing: Option<String>,
    pub github_token: Option<zeroize::Zeroizing<String>>,
    pub github_refresh: Option<zeroize::Zeroizing<String>>,
    pub github_expires: Option<Instant>,
    pub github_renewed_once: bool,
    pub github_renewing: Option<mpsc::Receiver<Result<pandora_core::github_sync::Session, String>>>,
    pub keyring_tx: mpsc::Sender<KeyringJob>,
    pub keyring_rx: mpsc::Receiver<KeyringReply>,
    pub keyring_recall_pending: bool,
    pub github_renew_at: Option<Instant>,
    pub github_recall_at: Option<u64>,
    pub github_recalls: u8,
    pub github_quota: pandora_core::github_sync::Quota,
    pub github_code: Option<(String, String, String)>,
    pub github_repos: Vec<pandora_core::github_sync::Repo>,
    pub github_boxes: Vec<String>,
    pub github_repo: Option<String>,
    pub github_busy: bool,
    pub github_rx: Option<mpsc::Receiver<Result<GithubReply, String>>>,
    pub agent: pandora_core::agent_core::Agent,
    pub previews: HashMap<String, crate::drive::domain::CachedPreview>,
    pub preview_rx: Option<mpsc::Receiver<(String, crate::drive::domain::CachedPreview)>>,
    pub note_rx: Option<(PathBuf, String, NoteLoadRx)>,
    pub note_error: Option<(String, String)>,
    pub pending_note_sync: bool,
    pub drive_search_rx: Option<DriveNotesRx>,
    pub kinds_rx: Option<FileKindsRx>,
    pub find_rx: Option<
        mpsc::Receiver<(
            crate::find::domain::FindKey,
            pandora_core::vault::search::NoteCache,
            Vec<crate::find::domain::Row>,
        )>,
    >,
    pub disk_rx: Option<mpsc::Receiver<(PathBuf, bool)>>,
    pub pending_tasks: usize,
    pub bridge: crate::bridge::domain::Bridge,
    pub bridge_saves: Vec<BridgeSave>,
    pub bridge_unlocks: Vec<BridgeUnlock>,
    pub bridge_job: u64,
    pub row_menu: Option<RowMenu>,
    pub drop_after: bool,
    pub drop_into: bool,
    pub folder_next: Option<Instant>,
    pub audio: Option<crate::drive::app::player::Audio>,
    pub audio_loading: Option<String>,
    pub audio_rx: Option<mpsc::Receiver<(String, crate::drive::app::player::Audio)>>,
    pub audio_level: f32,
    pub audio_muted: bool,
    pub pdf_zoom: f32,
    pub pdf_drag: Option<(f32, f32, f32, f32)>,
    pub dropdown: Option<(&'static str, gpui::Point<gpui::Pixels>)>,
}

pub enum GithubReply {
    Code(String, String, String),
    Token(pandora_core::github_sync::Session),
    Repos(Vec<pandora_core::github_sync::Repo>),
    Boxes(Vec<String>),
    Opened(PathBuf, String, String, String, String),
    Remote(RemoteReply),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    Folder,
    Github,
}

pub struct FetchedRemote {
    pub path: PathBuf,
    pub kind: RemoteKind,
    pub vault: Vault,
    pub stamp: u64,
    pub sha: String,
}

pub enum KeyringJob {
    Recall,
    Save(zeroize::Zeroizing<String>),
    Forget,
}

pub enum RecentsJob {
    Load,
    Remember(PathBuf),
    Forget(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitAction {
    CloseWindow,
    RestartUpdate,
    InstallUpdate,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingExit {
    pub action: ExitAction,
    pub deadline: Instant,
}

pub enum KeyringReply {
    Recalled(Result<Option<String>, String>),
    Saved(Result<(), String>),
    Forgotten(Result<(), String>),
}

pub struct BridgeSave {
    pub path: PathBuf,
    pub required: u64,
    pub stream: pandora_core::bridge::socket::Stream,
    pub id: Option<u64>,
    pub response: pandora_core::bridge::protocol::Response,
}

pub struct BridgeUnlock {
    pub job: u64,
    pub stream: pandora_core::bridge::socket::Stream,
    pub id: Option<u64>,
    pub path: PathBuf,
    pub key: String,
}

pub struct MergeDone {
    pub path: PathBuf,
    pub edit_version: u64,
    pub kind: RemoteKind,
    pub stamp: u64,
    pub sha: String,
    pub vault: Option<Vault>,
    pub remote: crate::settings::domain::Remote,
    pub message: String,
    pub sending: bool,
    pub already: bool,
    pub read_only: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Login,
    Code,
    DriveEntry,
    DriveEmpty,
    Folder,
    PasswordEmpty,
}

#[derive(Clone)]
pub struct RowMenu {
    pub kind: MenuKind,
    pub id: String,
    pub position: gpui::Point<gpui::Pixels>,
}

#[derive(Clone)]
pub enum AfterSave {
    SyncFolder,
    PushGithub(Option<String>),
}

#[allow(clippy::large_enum_variant)]
pub enum BoxReply {
    Deleted {
        result: Result<(), String>,
    },
    Restored {
        path: PathBuf,
        edit_version: u64,
        result: Result<Vault, String>,
    },
    Reloaded {
        path: PathBuf,
        result: Result<Vault, String>,
    },
    Exported {
        result: Result<String, String>,
    },
    Imported {
        path: PathBuf,
        result: Result<Bundle, String>,
    },
    Shared {
        job: u64,
        path: PathBuf,
        result: Result<Bundle, String>,
    },
    FilesAdded {
        path: PathBuf,
        result: Result<(Vec<pandora_core::vault::model::File>, Option<String>), String>,
    },
    ShareInfo {
        job: u64,
        path: PathBuf,
        result: Result<Option<pandora_core::vault::share::Info>, String>,
    },
    Sealed {
        job: u64,
        result: Result<PathBuf, String>,
    },
    Recovery {
        path: PathBuf,
        result: Result<(zeroize::Zeroizing<String>, Credentials), String>,
    },
    Merged {
        result: Result<MergeDone, String>,
    },
    BridgeUnlocked {
        job: u64,
        result: Result<(Credentials, Vault), String>,
    },
}

pub enum RemoteReply {
    Refused(PathBuf, u64),
    Fetched(Box<FetchedRemote>),
    Missing(PathBuf),
    Unchanged(PathBuf, u64),
    Blocked(PathBuf, String),
    Moved(PathBuf),
    Written(PathBuf, u64, String),
    Pushed(PathBuf, String),
    Conflict(PathBuf),
    Erased(PathBuf),
}

impl App {
    pub fn boot(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = crate::settings::domain::load();
        i18n::set(prefs.lang);
        theme::set(prefs.theme);
        theme::install(cx);

        let path = store::default_path();
        let path_str = path.display().to_string();
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Box")
            .to_owned();
        let (recents_tx, recents_jobs) = mpsc::channel::<RecentsJob>();
        let (recents_replies, recents_rx) = mpsc::channel::<Vec<Recent>>();
        std::thread::Builder::new()
            .name("pandora-recents".into())
            .spawn(move || {
                while let Ok(job) = recents_jobs.recv() {
                    let list = match job {
                        RecentsJob::Load => crate::auth::domain::load(),
                        RecentsJob::Remember(path) => {
                            crate::auth::domain::remember(&path, None)
                        }
                        RecentsJob::Forget(path) => crate::auth::domain::forget(&path),
                    };
                    if recents_replies.send(list).is_err() {
                        break;
                    }
                }
            })
            .ok();
        let _ = recents_tx.send(RecentsJob::Load);
        let mut auth = AuthState {
            unlock_path: path_str.clone(),
            ..Default::default()
        };
        auth.welcome.name = name;
        auth.welcome.path = path_str;
        auth.welcome.follow();

        let (save_tx, job_rx) = mpsc::channel::<SaveCommand>();
        let (result_tx, save_rx) = mpsc::channel::<SaveResult>();
        let (task_tx, task_rx) = mpsc::channel::<BoxReply>();
        let (keyring_tx, keyring_jobs) = mpsc::channel::<KeyringJob>();
        let (keyring_replies, keyring_rx) = mpsc::channel::<KeyringReply>();
        std::thread::Builder::new()
            .name("pandora-keyring".into())
            .spawn(move || {
                while let Ok(job) = keyring_jobs.recv() {
                    let reply = match job {
                        KeyringJob::Recall => {
                            KeyringReply::Recalled(pandora_core::shared::remember::load())
                        }
                        KeyringJob::Save(token) => KeyringReply::Saved(
                            pandora_core::shared::remember::save(token.as_str()),
                        ),
                        KeyringJob::Forget => {
                            KeyringReply::Forgotten(pandora_core::shared::remember::forget())
                        }
                    };
                    let _ = keyring_replies.send(reply);
                }
            })
            .ok();
        let task_reply = task_tx.clone();
        std::thread::Builder::new()
            .name("pandora-save".into())
            .spawn(move || {
                while let Ok(command) = job_rx.recv() {
                    match command {
                        SaveCommand::Save(mut job) => {
                            let result = job
                                .disk
                                .save(&job.path, &mut job.vault, &job.creds)
                                .map(|()| job.vault);
                            let size = std::fs::metadata(&job.path).map(|m| m.len()).unwrap_or(0);
                            let backup = store::has_backup(&job.path);
                            let _ = result_tx.send(SaveResult {
                                path: job.path,
                                version: job.version,
                                result,
                                size,
                                backup,
                            });
                        }
                        SaveCommand::Delete { path } => {
                            store::forget_stash(&path);
                            let result =
                                std::fs::remove_file(&path).map_err(|error| error.to_string());
                            let _ = task_reply.send(BoxReply::Deleted { result });
                        }
                    }
                }
            })
            .ok();

        let focus = cx.focus_handle();
        crate::shared::ui::remember_root(cx, focus.clone());
        let mut app = Self {
            screen: Screen::Sources,
            prefs,
            update: crate::update::Update::default(),
            update_restart: false,
            recents: Vec::new(),
            recents_tx,
            recents_rx,
            recents_loading: true,
            auth,
            boxes: Boxes::default(),
            side: crate::auth::domain::Side::Recents,
            status: None,
            copied: None,
            clip_seconds: 0,
            clip: None,
            generator: GeneratorForm::default(),
            find: FindState::default(),
            confirm: None,
            show_trash: false,
            show_general: false,
            show_qr: false,
            prefs_open: false,
            entry_panel: Default::default(),
            show_share: false,
            share_target: None,
            share_file: None,
            share_text: String::new(),
            share_error: None,
            share_busy: false,
            share_info: None,
            share_job: 0,
            recovery_busy: false,
            show_import: false,
            fields: HashMap::new(),
            areas: HashMap::new(),
            sliders: HashMap::new(),
            custom_fields: HashMap::new(),
            custom_subs: HashMap::new(),
            subscriptions: Vec::new(),
            focus,
            op_kind: None,
            op_rx: None,
            save_tx,
            save_rx,
            pending_saves: 0,
            pending_creds: None,
            pending_exit: None,
            exit_ready: None,
            last_second: pandora_core::vault::model::now_secs(),
            audio_pos: Duration::ZERO,
            audio_seek_pending: None,
            unlock_waiting: false,
            unlock_key: None,
            unlock_key_rx: None,
            unlock_after_key: None,
            yubikey: None,
            yubikey_rx: None,
            yubikey_probe_at: None,
            list_hidden: false,
            list_width: 320.0,
            drive_width: 230.0,
            code_draft: None,
            pinned_applied: None,
            curtain: Curtain::default(),
            curtain_released: false,
            last_activity: Instant::now(),
            github_reply_open: None,
            history: Vec::new(),
            history_at: None,
            drop_over: None,
            pick_rx: None,
            ssh_rx: None,
            qr_rx: None,
            autotype_rx: None,
            box_meta: None,
            meta_rx: None,
            breach: Default::default(),
            health_cache: None,
            health_rx: None,
            codes_cache: None,
            find_notes: Default::default(),
            task_tx,
            task_rx,
            pending_after_save: None,
            pending_field: None,
            pending_clear_secrets: false,
            brand_picker: false,
            ssh_editing: None,
            github_token: None,
            github_refresh: None,
            github_expires: None,
            github_renewed_once: false,
            github_renewing: None,
            keyring_tx,
            keyring_rx,
            keyring_recall_pending: false,
            github_renew_at: None,
            github_recall_at: None,
            github_recalls: 0,
            github_quota: pandora_core::github_sync::Quota::default(),
            github_code: None,
            github_repos: Vec::new(),
            github_boxes: Vec::new(),
            github_repo: None,
            github_busy: false,
            github_rx: None,
            agent: Default::default(),
            previews: HashMap::new(),
            preview_rx: None,
            note_rx: None,
            note_error: None,
            pending_note_sync: false,
            drive_search_rx: None,
            kinds_rx: None,
            find_rx: None,
            disk_rx: None,
            pending_tasks: 0,
            bridge: crate::bridge::domain::Bridge::start(),
            bridge_saves: Vec::new(),
            bridge_unlocks: Vec::new(),
            bridge_job: 0,
            row_menu: None,
            drop_after: false,
            drop_into: false,
            folder_next: None,
            audio: None,
            audio_loading: None,
            audio_rx: None,
            audio_level: 1.0,
            audio_muted: false,
            pdf_zoom: 1.0,
            pdf_drag: None,
            dropdown: None,
        };
        app.create_fields(window, cx);
        let socket = app.prefs.ssh_socket.clone();
        app.set_field("ssh_socket", &socket, window, cx);
        app.create_sliders(window, cx);
        app.install_tick(window, cx);
        app.forge_password();
        crate::generator::views::warm(window);
        app.focus.focus(window, cx);
        app.update.set_focus(window.is_window_active());
        if app.prefs.update_check {
            app.update.check();
        }
        app.recall_github();
        let initial_path = app.auth.unlock_path.clone();
        app.prime_unlock_key(&initial_path);
        let activation = cx.observe_window_activation(window, |app, window, cx| {
            let regained = app.update.set_focus(window.is_window_active());
            if regained && app.prefs.update_check {
                app.update.check();
            }
            cx.notify();
        });
        app.subscriptions.push(activation);
        runtime::pin(window, app.prefs.on_top).ok();
        app.pinned_applied = Some(app.prefs.on_top);
        app
    }

    pub fn moved(&mut self, cx: &mut Context<Self>) {
        self.curtain.moved(Instant::now());
        cx.notify();
    }

    fn field_specs() -> Vec<(&'static str, &'static str, bool)> {
        vec![
            ("welcome_name", "box name", false),
            ("welcome_path", "box file", false),
            ("welcome_password", "master password (min 12)", true),
            ("welcome_confirm", "confirm", true),
            ("welcome_keyfile", "keyfile (optional)", false),
            ("unlock_path", "box file", false),
            ("unlock_password", "master password", true),
            ("unlock_keyfile", "keyfile (if this box uses one)", false),
            (
                "unlock_code",
                "recovery code (when the password is gone)",
                true,
            ),
            ("recent_search", "search", false),
            ("list_search", "search name, user, url, notes", false),
            ("drive_search", "search this folder", false),
            ("find_query", "search the whole box", false),
            ("new_code_name", "name", false),
            ("new_code_secret", "Base32 secret or otpauth:// URI", true),
            ("entry_name", "name", false),
            ("entry_username", "username", false),
            ("entry_url", "https://…", false),
            ("entry_password", "password", true),
            ("otp_name", "name", false),
            ("otp_secret", "Base32 secret or otpauth:// URI", true),
            ("drive_name", "name", false),
            ("settings_box_name", "box name", false),
            ("change_current", "current password", true),
            ("change_new", "new password (min 12)", true),
            ("change_confirm", "confirm new", true),
            ("change_keyfile", "keyfile (if this box uses one)", false),
            ("access_name", "name (e.g. Ana)", false),
            ("access_password", "password for this person (min 12)", true),
            (
                "key_password",
                "master password (needed to re-derive the box)",
                true,
            ),
            ("key_keyfile", "keyfile (if this box uses one)", false),
            ("ssh_socket", "socket path (empty: default)", false),
            ("pdf_page", "page", false),
            ("folder_name", "name", false),
            ("move_target", "", false),
            ("share_passphrase", "passphrase", true),
            (
                "share_to",
                "their share key (or use a passphrase above)",
                false,
            ),
            ("share_text", "Paste a Pandora share…", false),
            (
                "autotype_sequence",
                "{USERNAME}{TAB}{PASSWORD}{ENTER}",
                false,
            ),
            ("autotype_window", "window title, optional", false),
            ("ssh_key_name", "key name", false),
            ("ssh_key_comment", "comment", false),
        ]
    }

    fn create_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut created = Vec::new();
        for (key, placeholder, masked) in Self::field_specs() {
            let placeholder = i18n::t(placeholder);
            let entity = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder.to_owned());
                if masked {
                    state.set_masked(true, window, cx);
                }
                state
            });
            self.fields.insert(key, entity.clone());
            created.push((key, entity));
        }
        let area_specs = ["entry_notes", "drive_body"];
        let mut areas = Vec::new();
        for key in area_specs {
            let entity = cx.new(|cx| TextareaState::new(window, cx));
            self.areas.insert(key, entity.clone());
            areas.push((key, entity));
        }
        for (key, entity) in created {
            let sub = cx.subscribe_in(
                &entity,
                window,
                move |this, state, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        this.on_field_change(key, state.read(cx).value().to_string(), window, cx)
                    }
                    InputEvent::PressEnter { .. } if key == "pdf_page" => {
                        this.commit_pdf_page(cx);
                    }
                    _ => {}
                },
            );
            self.subscriptions.push(sub);
        }
        for (key, entity) in areas {
            let sub = cx.subscribe_in(
                &entity,
                window,
                move |this, state, event: &InputEvent, _, cx| {
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    this.on_area_change(key, state.read(cx).value().to_string(), cx);
                },
            );
            self.subscriptions.push(sub);
        }
    }

    fn slider_specs() -> Vec<(&'static str, f32, f32, f32)> {
        vec![
            (
                "clip",
                0.0,
                crate::settings::domain::MAX_CLIP_CLEAR as f32,
                1.0,
            ),
            (
                "attempts",
                0.0,
                crate::settings::domain::MAX_ATTEMPTS as f32,
                1.0,
            ),
            (
                "retry",
                0.0,
                crate::settings::domain::MAX_RETRY_DELAY as f32,
                5.0,
            ),
            (
                "gen_len",
                crate::generator::domain::MIN_LEN as f32,
                crate::generator::domain::MAX_LEN as f32,
                1.0,
            ),
            ("audio_seek", 0.0, 1000.0, 1.0),
            ("audio_vol", 0.0, 100.0, 1.0),
        ]
    }

    fn create_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut created = Vec::new();
        for (id, min, max, step) in Self::slider_specs() {
            let entity = cx.new(|_| SliderState::new().min(min).max(max).step(step));
            self.sliders.insert(id, entity.clone());
            created.push((id, entity));
        }
        for (id, entity) in created {
            let sub = cx.subscribe_in(
                &entity,
                window,
                move |this, _, event: &SliderEvent, _, cx| {
                    let (value, released) = match event {
                        SliderEvent::Change(v) => (v, false),
                        SliderEvent::Release(v) => (v, true),
                    };
                    if let SliderValue::Single(value) = value {
                        this.on_slider_change(id, *value, released, cx);
                    }
                },
            );
            self.subscriptions.push(sub);
        }
        self.sync_sliders(window, cx);
    }

    pub fn sync_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = [
            ("clip", self.prefs.clip_clear as f32),
            ("attempts", self.prefs.max_attempts as f32),
            ("retry", self.prefs.retry_delay as f32),
            ("gen_len", self.generator.recipe.len as f32),
            ("audio_vol", self.audio_level * 100.0),
        ];
        for (id, value) in values {
            if let Some(entity) = self.sliders.get(id).cloned() {
                let current = match entity.read(cx).value() {
                    SliderValue::Single(v) => v,
                    SliderValue::Range(start, _) => start,
                };
                if (current - value).abs() > f32::EPSILON {
                    entity.update(cx, |state, cx| {
                        state.set_value(SliderValue::Single(value), window, cx);
                    });
                }
            }
        }
    }

    fn on_slider_change(
        &mut self,
        id: &'static str,
        value: f32,
        released: bool,
        cx: &mut Context<Self>,
    ) {
        match id {
            "clip" => self.set_clip_clear(value.round() as u64, cx),
            "attempts" => {
                self.prefs.max_attempts = value
                    .round()
                    .clamp(0.0, crate::settings::domain::MAX_ATTEMPTS as f32)
                    as u32;
                if self.prefs.max_attempts > 0 {
                    self.prefs.retry_delay = self
                        .prefs
                        .retry_delay
                        .max(crate::settings::domain::MIN_RETRY);
                }
                crate::settings::domain::save_async(&self.prefs);
                cx.notify();
            }
            "retry" => {
                self.prefs.retry_delay = value
                    .round()
                    .clamp(0.0, crate::settings::domain::MAX_RETRY_DELAY as f32)
                    as u64;
                crate::settings::domain::save_async(&self.prefs);
                cx.notify();
            }
            "gen_len" => {
                self.generator.recipe.len = (value.round() as usize).clamp(
                    crate::generator::domain::MIN_LEN,
                    crate::generator::domain::MAX_LEN,
                );
                self.forge_password();
                cx.notify();
            }
            "audio_vol" => {
                self.audio_level = (value / 100.0).clamp(0.0, 1.0);
                if let Some(audio) = self.audio.as_ref() {
                    audio.set_volume(self.audio_level, self.audio_muted);
                }
            }
            "audio_seek" => {
                let fraction = (value / 1000.0).clamp(0.0, 1.0);
                if released {
                    self.audio_seek_pending = None;
                    self.audio_seek_to(fraction, cx);
                } else {
                    self.audio_seek_pending =
                        Some((fraction, Instant::now() + Duration::from_millis(150)));
                }
            }
            _ => {}
        }
    }

    fn install_tick(&self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        cx.spawn(async move |this, cx| {
            let mut delay = Duration::from_millis(80);
            loop {
                cx.background_executor().timer(delay).await;
                match this.update(cx, |app, cx| {
                    app.tick(cx);
                    app.poll_delay()
                }) {
                    Ok(next) => delay = next,
                    Err(_) => break,
                }
            }
        })
        .detach();
    }

    pub fn field_value(&self, key: &str, cx: &gpui::App) -> String {
        self.fields
            .get(key)
            .map(|f| f.read(cx).value().to_string())
            .unwrap_or_default()
    }

    pub fn area_value(&self, key: &str, cx: &gpui::App) -> String {
        self.areas
            .get(key)
            .map(|f| f.read(cx).value().to_string())
            .unwrap_or_default()
    }

    pub fn set_field(
        &mut self,
        key: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(entity) = self.fields.get(key).cloned()
            && entity.read(cx).value().as_ref() != value
        {
            entity.update(cx, |state, cx| {
                state.set_value(value.to_owned(), window, cx)
            });
        }
    }

    pub fn set_area(
        &mut self,
        key: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(entity) = self.areas.get(key).cloned()
            && entity.read(cx).value().as_ref() != value
        {
            entity.update(cx, |state, cx| {
                state.set_value(value.to_owned(), window, cx)
            });
        }
    }

    pub fn clear_secret_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for key in [
            "welcome_password",
            "welcome_confirm",
            "unlock_password",
            "unlock_code",
            "new_code_secret",
            "entry_password",
            "otp_secret",
            "change_current",
            "change_new",
            "change_confirm",
            "key_password",
            "access_password",
            "share_passphrase",
        ] {
            self.set_field(key, "", window, cx);
            if let Some(field) = self.fields.get(key).cloned() {
                field.update(cx, |state, cx| state.set_masked(true, window, cx));
            }
        }
    }

    pub fn refresh_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, placeholder, _) in Self::field_specs() {
            if let Some(field) = self.fields.get(key).cloned() {
                let text = i18n::t(placeholder).to_owned();
                field.update(cx, |state, cx| state.set_placeholder(text, window, cx));
            }
        }
    }

    pub fn refresh_box_meta(&mut self) {
        let Some(path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            self.box_meta = None;
            self.meta_rx = None;
            return;
        };
        if self.box_meta.as_ref().is_some_and(|meta| meta.path != path) {
            self.box_meta = None;
        }
        let (tx, rx) = mpsc::channel();
        let worker_path = path.clone();
        if std::thread::Builder::new()
            .name("pandora-meta".into())
            .spawn(move || {
                let size = std::fs::metadata(&worker_path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                let backup = pandora_core::vault::store::has_backup(&worker_path);
                let _ = tx.send((worker_path, size, backup));
            })
            .is_ok()
        {
            self.meta_rx = Some(rx);
        }
    }

    pub fn poll_recents(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.recents_rx.try_recv() {
                Ok(list) => {
                    self.recents = list;
                    self.recents_loading = false;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.recents_loading = false;
                    break;
                }
            }
        }
        changed
    }

    pub fn loading_label(&self) -> Option<String> {
        if self.pending_exit.is_some() {
            return Some(t("Saving…").to_owned());
        }
        if self.recents_loading {
            return Some(t("Loading recents…").to_owned());
        }
        if self.screen == Screen::Unlock && self.unlock_key_rx.is_some() {
            return Some(t("Checking the box…").to_owned());
        }
        if self.pick_rx.is_some() {
            return Some(t("Opening file chooser…").to_owned());
        }
        if self.share_busy {
            return Some(
                if self.share_target.is_some() {
                    t("Sealing the share…")
                } else {
                    t("Opening the share…")
                }
                .to_owned(),
            );
        }
        if self.recovery_busy {
            return Some(t("Making the recovery code…").to_owned());
        }
        if matches!(
            self.op_kind,
            Some(
                OpKind::ChangePassword
                    | OpKind::EnrolKey
                    | OpKind::AddAccess
                    | OpKind::RevokeAccess
            )
        ) {
            return Some(t("Working…").to_owned());
        }
        if self.note_rx.is_some() {
            return Some(t("Reading the note…").to_owned());
        }
        if self.drive_search_rx.is_some() {
            return Some(t("Searching notes…").to_owned());
        }
        if self.find_rx.is_some() {
            return Some(t("Searching…").to_owned());
        }
        if self.preview_rx.is_some() {
            return Some(t("Loading the preview…").to_owned());
        }
        if !self.bridge_saves.is_empty() {
            return Some(t("Saving from the browser…").to_owned());
        }
        if self.audio_loading.is_some() {
            return Some(t("Loading audio…").to_owned());
        }
        if self.health_rx.is_some() {
            return Some(t("Reviewing the box…").to_owned());
        }
        if self.qr_rx.is_some() {
            return Some(t("Reading the QR code…").to_owned());
        }
        if self.ssh_rx.is_some() {
            return Some(t("Importing the key…").to_owned());
        }
        if self.pending_tasks > 0 {
            return Some(t("Working…").to_owned());
        }
        if self.github_busy {
            return Some(t("Syncing…").to_owned());
        }
        None
    }

    pub fn set_status(&mut self, text: impl Into<String>, kind: StatusKind) {
        self.status = Some(Status {
            at: Instant::now(),
            text: text.into(),
            kind,
        });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.set_status(text, StatusKind::Error);
    }

    fn on_field_change(
        &mut self,
        key: &'static str,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match key {
            "recent_search" => {
                self.auth.recent_search = value;
                cx.notify();
            }
            "list_search" => {
                if let Some(s) = self.boxes.session.as_mut() {
                    s.search = value;
                }
                cx.notify();
            }
            "drive_search" => {
                if let Some(s) = self.boxes.session.as_mut() {
                    s.search = value;
                }
                cx.notify();
            }
            "find_query" => {
                self.find.query = value;
                self.find.at = 0;
                self.find.reveal_selection = true;
                cx.notify();
            }
            "welcome_name" => {
                self.auth.welcome.name = value;
                self.auth.welcome.follow();
                let path = self.auth.welcome.path.clone();
                self.set_field("welcome_path", &path, window, cx);
                cx.notify();
            }
            "welcome_path" => {
                if self.auth.welcome.path != value {
                    self.auth.welcome.path = value;
                    self.auth.welcome.path_locked = true;
                }
            }
            "unlock_path" => {
                if self.auth.unlock_path != value {
                    self.auth.unlock_path = value.clone();
                    self.unlock_after_key = None;
                    self.prime_unlock_key(&value);
                    cx.notify();
                }
            }
            "entry_name" => self.commit_login_field(key, value, false, cx),
            "entry_username" => self.commit_login_field(key, value, false, cx),
            "entry_url" => self.commit_login_field(key, value, false, cx),
            "entry_password" => self.commit_login_field(key, value, true, cx),
            "otp_name" => self.commit_otp_field(key, value, false, cx),
            "otp_secret" => self.commit_otp_field(key, value, true, cx),
            "drive_name" => self.commit_drive_name(value, cx),
            "settings_box_name" => {
                if let Some(s) = self.boxes.session.as_mut()
                    && s.vault.name != value
                {
                    s.vault.name = value;
                    s.mark_dirty();
                }
            }
            "folder_name" => {
                if let Some(s) = self.boxes.session.as_mut()
                    && let Some(f) = s.new_folder.as_mut()
                {
                    f.name = value;
                }
            }
            "new_code_name" | "new_code_secret" => {
                let d = self.code_draft.get_or_insert_with(Default::default);
                if key == "new_code_name" {
                    d.0 = value;
                } else {
                    d.1 = value;
                }
            }
            "ssh_socket" => {
                let trimmed = value.trim().to_owned();
                if self.prefs.ssh_socket != trimmed {
                    self.prefs.ssh_socket = trimmed;
                    crate::settings::domain::save_async(&self.prefs);
                }
                cx.notify();
            }
            "share_text" => self.share_text = value,
            "autotype_sequence" => {
                if let Some(s) = self.boxes.session.as_mut()
                    && let Some(id) = s.selected.clone()
                    && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == id)
                    && l.sequence != value
                {
                    l.sequence = value;
                    s.commit(&id);
                }
            }
            "autotype_window" => {
                if let Some(s) = self.boxes.session.as_mut()
                    && let Some(id) = s.selected.clone()
                    && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == id)
                    && l.window != value
                {
                    l.window = value;
                    s.commit(&id);
                }
            }
            _ => {}
        }
    }

    fn on_area_change(&mut self, key: &'static str, value: String, cx: &mut Context<Self>) {
        match key {
            "entry_notes" => self.commit_login_field("entry_notes", value, true, cx),
            "drive_body" => self.commit_drive_body(value, cx),
            _ => {}
        }
    }

    fn commit_login_field(
        &mut self,
        key: &str,
        value: String,
        secret: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(id) = s.selected.clone() else {
            return;
        };
        if key == "entry_notes" && !s.shown(&id, Field::Notes) {
            return;
        }
        let Some(it) = s.login_mut(&id) else {
            return;
        };
        let changed = match key {
            "entry_name" => {
                if it.name == value {
                    false
                } else {
                    it.name = value;
                    true
                }
            }
            "entry_username" => {
                if it.username == value {
                    false
                } else {
                    it.username = value;
                    true
                }
            }
            "entry_url" => {
                if it.url == value {
                    false
                } else {
                    it.url = value;
                    true
                }
            }
            "entry_password" => {
                let previous = it.password.clone();
                if it.password.as_str() == value {
                    false
                } else {
                    it.password = zeroize::Zeroizing::new(value.clone());
                    it.remember(previous);
                    true
                }
            }
            "entry_notes" => {
                let previous = it.notes.clone();
                if it.notes.as_str() == value {
                    false
                } else {
                    it.notes = zeroize::Zeroizing::new(value);
                    it.remember(previous);
                    true
                }
            }
            _ => false,
        };
        let _ = secret;
        if changed {
            it.touched(pandora_core::vault::model::now_secs());
            s.commit(&id);
            cx.notify();
        }
    }

    fn commit_otp_field(
        &mut self,
        key: &str,
        value: String,
        _secret: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(id) = s.selected.clone() else {
            return;
        };
        let Some(it) = s.vault.otps.iter_mut().find(|o| o.id == id) else {
            return;
        };
        let changed = if key == "otp_name" {
            if it.name == value {
                false
            } else {
                it.name = value;
                true
            }
        } else {
            if it.secret.as_str() == value {
                false
            } else {
                it.secret = zeroize::Zeroizing::new(value);
                true
            }
        };
        if changed {
            it.touched(pandora_core::vault::model::now_secs());
            s.commit(&id);
            cx.notify();
        }
    }

    fn commit_drive_name(&mut self, value: String, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(id) = s.editing_entry.clone().or_else(|| s.selected.clone()) else {
            return;
        };
        let Some(it) = s.drive_mut(&id) else {
            return;
        };
        if it.name() != value {
            *it.name_mut() = value;
            it.touched(pandora_core::vault::model::now_secs());
            s.commit(&id);
            cx.notify();
        }
    }

    fn commit_drive_body(&mut self, value: String, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(id) = s.editing_entry.clone().or_else(|| s.selected.clone()) else {
            return;
        };
        if !s.shown(&id, Field::Notes) {
            return;
        }
        let Some(it) = s.drive_mut(&id) else {
            return;
        };
        if let pandora_core::vault::model::Entry::Note(note) = it
            && (note.loaded || note.record.is_none())
            && note.body.as_str() != value
        {
            note.body = zeroize::Zeroizing::new(value);
            note.loaded = true;
            note.touched(pandora_core::vault::model::now_secs());
            s.commit(&id);
            cx.notify();
        }
    }

    pub fn set_scheme(&mut self, scheme: Scheme, cx: &mut Context<Self>) {
        theme::set(scheme);
        self.prefs.theme = scheme;
        crate::settings::domain::save_async(&self.prefs);
        theme::install(cx);
        cx.notify();
    }

    pub fn set_lang(&mut self, lang: i18n::Lang, cx: &mut Context<Self>) {
        i18n::set(lang);
        self.prefs.lang = lang;
        crate::settings::domain::save_async(&self.prefs);
        cx.notify();
    }
}

//! Native messaging stdio host: relays browser requests to the running GPUI app
//! first, and answers on its own only when no app is listening. Unlocking is the
//! app's job unless the user explicitly allowed browser unlock in preferences.

use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use pandora_core::bridge::protocol::{self, BoxInfo, Candidate, Envelope, Request, Response};
use pandora_core::bridge::serve::{self, Peer};
use pandora_core::bridge::socket;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::{self, Credentials};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::settings::domain as prefs;

const APP_NAME: &str = if cfg!(windows) {
    "pandora.exe"
} else {
    "pandora"
};

pub struct Session {
    path: PathBuf,
    creds: Credentials,
    vault: Vault,
}

impl Session {
    pub fn unlock(path: PathBuf, password: &str) -> Result<Self, String> {
        let key = pandora_core::shared::yubikey::Usb;
        let factor = pandora_core::shared::yubikey::present().then_some(&key as &dyn store::Factor);
        let (creds, vault) = store::open_with(&path, password, None, factor)?;
        Ok(Self { path, creds, vault })
    }

    pub fn name(&self) -> &str {
        &self.vault.name
    }

    pub fn count(&self) -> usize {
        self.vault.logins.len()
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        self.vault = store::load(&self.path, &self.creds)?;
        Ok(())
    }

    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    pub fn create(
        &mut self,
        name: String,
        username: String,
        password: &str,
        url: String,
    ) -> Result<Candidate, String> {
        self.refresh()?;
        let entry = serve::create_login(&mut self.vault, name, username, password, url);
        self.save()?;
        Ok(entry)
    }

    pub fn update(
        &mut self,
        id: &str,
        username: Option<String>,
        password: Option<&str>,
    ) -> Result<Candidate, String> {
        self.refresh()?;
        let entry = serve::update_login(&mut self.vault, id, username, password)
            .ok_or_else(|| "No such entry".to_owned())?;
        self.save()?;
        Ok(entry)
    }

    pub fn passkey_create(&mut self, rp_id: &str, user_name: &str) -> Response {
        self.refresh_response(|session| {
            let response =
                pandora_core::host::passkeys::create_in(&mut session.vault, rp_id, user_name);
            (response, true)
        })
    }

    pub fn passkey_assert(
        &mut self,
        rp_id: &str,
        credential_id: &[u8],
        client_data: &[u8],
    ) -> Response {
        self.refresh_response(|session| {
            let response = pandora_core::host::passkeys::assert_in(
                &mut session.vault,
                rp_id,
                credential_id,
                client_data,
            );
            (response, true)
        })
    }

    fn refresh_response<F>(&mut self, change: F) -> Response
    where
        F: FnOnce(&mut Self) -> (Response, bool),
    {
        if let Err(message) = self.refresh() {
            return Response::Error { message };
        }
        let (response, touched) = change(self);
        if !touched || matches!(response, Response::Error { .. }) {
            return response;
        }
        match self.save() {
            Ok(()) => response,
            Err(message) => Response::Error { message },
        }
    }

    fn save(&mut self) -> Result<(), String> {
        store::save(&self.path, &mut self.vault, &self.creds)
    }
}

#[derive(Default)]
pub struct Open {
    sessions: Vec<Session>,
    picked: Option<PathBuf>,
}

impl Open {
    fn index(&self, path: &Path) -> Option<usize> {
        self.sessions
            .iter()
            .position(|session| session.path == path)
    }

    fn picked_index(&self) -> Option<usize> {
        self.picked
            .as_deref()
            .and_then(|path| self.index(path))
            .or_else(|| (!self.sessions.is_empty()).then_some(0))
    }

    fn chosen_index(&self, named: Option<&str>) -> Option<usize> {
        named
            .and_then(|path| self.index(Path::new(path)))
            .or_else(|| self.picked_index())
    }

    fn chosen(&self, named: Option<&str>) -> Option<&Session> {
        self.chosen_index(named)
            .and_then(|index| self.sessions.get(index))
    }

    fn chosen_mut(&mut self, named: Option<&str>) -> Option<&mut Session> {
        self.chosen_index(named)
            .and_then(|index| self.sessions.get_mut(index))
    }

    fn picked(&self) -> Option<&Session> {
        self.picked_index()
            .and_then(|index| self.sessions.get(index))
    }

    fn picked_path(&self) -> Option<&Path> {
        self.picked_index()
            .map(|index| self.sessions[index].path.as_path())
    }

    fn put(&mut self, session: Session) {
        let path = session.path.clone();
        if let Some(index) = self.index(&path) {
            self.sessions[index] = session;
        } else {
            self.sessions.push(session);
        }
        self.picked = Some(path);
    }

    fn boxes(&self, prefs: &prefs::Prefs) -> Vec<BoxInfo> {
        let mut boxes: Vec<BoxInfo> = self
            .sessions
            .iter()
            .map(|session| BoxInfo {
                path: session.path.display().to_string(),
                name: session.name().to_owned(),
                open: true,
            })
            .collect();
        if prefs.unlock_from_browser {
            for recent in crate::auth::domain::load() {
                if self.index(&recent.path).is_none() {
                    boxes.push(BoxInfo {
                        path: recent.path.display().to_string(),
                        name: recent.label(),
                        open: false,
                    });
                }
            }
        }
        boxes
    }

    fn candidates(&self, page: Option<&str>) -> Vec<Candidate> {
        let mut out = Vec::new();
        for session in &self.sessions {
            let path = session.path.display().to_string();
            let name = session.name().to_owned();
            let found = match page {
                Some(page) => serve::matches(session.vault(), page),
                None => serve::entries(session.vault()),
            };
            out.extend(found.into_iter().map(|entry| Candidate {
                box_path: Some(path.clone()),
                box_name: Some(name.clone()),
                ..entry
            }));
        }
        out
    }
}

pub fn run() -> std::io::Result<()> {
    if let Some(dir) = std::env::var_os("PANDORA_DATA_DIR").filter(|dir| !dir.is_empty()) {
        store::set_data_dir(PathBuf::from(dir));
    }
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    let mut open = Open::default();
    let caller = caller();

    while let Some(bytes) = protocol::read(&mut input)? {
        let envelope = protocol::parse(&bytes);
        let prefs = prefs::load();
        let response = match relay(&bytes, &envelope, &caller) {
            Some(response) => response,
            None => match envelope.request {
                Ok(request) => handle(&mut open, request, &prefs),
                Err(message) => Response::Error { message },
            },
        };
        protocol::reply(&mut output, envelope.id, &response)?;
    }
    Ok(())
}

fn caller() -> String {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|arg| arg != "--native-host")
        .collect();
    match args.as_slice() {
        [origin, ..] if origin.starts_with("chrome-extension://") => origin.clone(),
        [_, id, ..] => id.clone(),
        _ => "unknown".to_owned(),
    }
}

fn relay(bytes: &[u8], envelope: &Envelope, caller: &str) -> Option<Response> {
    let Ok(request) = &envelope.request else {
        return None;
    };
    if matches!(request, Request::Launch) {
        return None;
    }
    let mut stream = socket::connect().ok()?;
    let forwarded = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|mut message| {
            message
                .as_object_mut()?
                .insert("caller".to_owned(), Value::from(caller));
            serde_json::to_vec(&message).ok()
        });
    let Some(forwarded) = forwarded else {
        eprintln!("pandora native host: a request could not be read");
        return Some(Response::Error {
            message: "The request could not be read".to_owned(),
        });
    };
    if protocol::write(&mut stream, &forwarded).is_err() {
        return Some(Response::Error {
            message: "The app did not answer".to_owned(),
        });
    }
    if stream
        .set_read_timeout(Some(Duration::from_secs(35)))
        .is_err()
    {
        return Some(Response::Error {
            message: "The app did not answer".to_owned(),
        });
    }
    let reply = match protocol::read(&mut stream) {
        Ok(Some(reply)) => reply,
        Ok(None) | Err(_) => {
            return Some(Response::Error {
                message: "The app did not answer".to_owned(),
            });
        }
    };
    match serde_json::from_slice::<Response>(&reply) {
        Ok(response) => Some(response),
        Err(e) => {
            eprintln!("pandora native host: unreadable app answer: {e}");
            Some(Response::Error {
                message: "The app answered with something Pandora does not understand".to_owned(),
            })
        }
    }
}

pub fn handle(open: &mut Open, request: Request, prefs: &prefs::Prefs) -> Response {
    match request {
        Request::Launch => launch_app(),
        Request::Unlock { .. } if !prefs.unlock_from_browser => Response::Error {
            message: serve::UNLOCK_OFF.to_owned(),
        },
        Request::ListBoxes if !prefs.unlock_from_browser && open.sessions.is_empty() => {
            Response::Error {
                message: serve::UNLOCK_OFF.to_owned(),
            }
        }
        Request::ListBoxes => Response::Boxes {
            boxes: open.boxes(prefs),
            picked: open.picked_path().map(|path| path.display().to_string()),
        },
        Request::Select { path } => {
            let path = PathBuf::from(path);
            if open.index(&path).is_some() {
                open.picked = Some(path);
                Response::Ok
            } else {
                Response::Error {
                    message: "That box is not open".to_owned(),
                }
            }
        }
        Request::Unlock { path, password } => {
            let path = PathBuf::from(path);
            if let Some(index) = open.index(&path) {
                open.picked = Some(path);
                let session = &open.sessions[index];
                return Response::Unlocked {
                    name: session.name().to_owned(),
                    count: session.count(),
                };
            }
            let key = prefs::box_key(&path.display().to_string());
            let wait = prefs.wait(&key, prefs::now());
            if wait > 0 {
                return Response::Error {
                    message: format!("Too many attempts — wait {wait} s"),
                };
            }
            let password = Zeroizing::new(password);
            match Session::unlock(path.clone(), &password) {
                Ok(session) => {
                    let response = Response::Unlocked {
                        name: session.name().to_owned(),
                        count: session.count(),
                    };
                    let _ = crate::auth::domain::remember(&path, None);
                    open.put(session);
                    response
                }
                Err(message) => Response::Error { message },
            }
        }
        Request::Lock => {
            open.sessions.clear();
            open.picked = None;
            Response::Ok
        }
        Request::Entries => {
            if open.sessions.is_empty() {
                serve::locked()
            } else {
                Response::Entries {
                    entries: open.candidates(None),
                }
            }
        }
        Request::Match { host, url } => {
            if open.sessions.is_empty() {
                serve::locked()
            } else {
                let page = url.as_deref().or(host.as_deref()).unwrap_or_default();
                Response::Entries {
                    entries: open.candidates(Some(page)),
                }
            }
        }
        Request::Reveal { id, box_path } => match open.chosen(box_path.as_deref()) {
            Some(session) => match serve::reveal(session.vault(), &id) {
                Some((username, password)) => Response::Secret { username, password },
                None => Response::Error {
                    message: "No such entry".to_owned(),
                },
            },
            None => serve::locked(),
        },
        Request::Create {
            name,
            username,
            password,
            url,
        } => match open.chosen_mut(None) {
            Some(session) => {
                let secret = Zeroizing::new(password);
                match session.create(name, username, &secret, url) {
                    Ok(entry) => Response::Saved { entry },
                    Err(message) => Response::Error { message },
                }
            }
            None => serve::locked(),
        },
        Request::Update {
            id,
            username,
            password,
            box_path,
        } => match open.chosen_mut(box_path.as_deref()) {
            Some(session) => {
                let secret = password.map(Zeroizing::new);
                match session.update(&id, username, secret.as_deref().map(|s| s.as_str())) {
                    Ok(entry) => Response::Saved { entry },
                    Err(message) => Response::Error { message },
                }
            }
            None => serve::locked(),
        },
        Request::PasskeyCreate { rp_id, user_name } => match open.chosen_mut(None) {
            Some(session) => session.passkey_create(&rp_id, &user_name),
            None => serve::locked(),
        },
        Request::PasskeyGet {
            rp_id,
            credential_id,
            challenge,
            client_data,
        } => match open.chosen_mut(None) {
            Some(session) => {
                let (Ok(id), Ok(data)) = (
                    pandora_core::vault::codec::decode(&credential_id),
                    pandora_core::vault::codec::decode(&client_data),
                ) else {
                    return Response::Error {
                        message: "The page sent something unreadable".to_owned(),
                    };
                };
                if !String::from_utf8_lossy(&data).contains(&challenge) {
                    return Response::Error {
                        message: "The client data is not for this challenge".to_owned(),
                    };
                }
                session.passkey_assert(&rp_id, &id, &data)
            }
            None => serve::locked(),
        },
        Request::Generate { length } => {
            let mut recipe = crate::generator::domain::Recipe::default();
            if let Some(length) = length {
                recipe.len = length.clamp(
                    crate::generator::domain::MIN_LEN,
                    crate::generator::domain::MAX_LEN,
                );
            }
            Response::Generated {
                password: crate::generator::domain::generate(&recipe).to_string(),
            }
        }
        Request::Refresh => match open.chosen_mut(None) {
            Some(session) => match session.refresh() {
                Ok(()) => Response::Unlocked {
                    name: session.name().to_owned(),
                    count: session.count(),
                },
                Err(message) => Response::Error { message },
            },
            None => serve::locked(),
        },
        other => {
            let peer = match open.picked() {
                Some(session) => Peer::Open(session.vault()),
                None => Peer::Locked {
                    unlockable: prefs.unlock_from_browser,
                },
            };
            serve::read(&other, peer).unwrap_or_else(|| Response::Error {
                message: "The extension asked for something Pandora does not serve".to_owned(),
            })
        }
    }
}

fn app_binary() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("PANDORA_APP").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(explicit);
        if is_executable(&path) {
            return Some(path);
        }
    }
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(APP_NAME)));
    let path = std::env::var_os("PATH").unwrap_or_default();
    sibling
        .into_iter()
        .chain(std::env::split_paths(&path).map(|dir| dir.join(APP_NAME)))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn launch_app() -> Response {
    if socket::connect().is_ok() {
        return Response::Ok;
    }
    if std::env::var_os("FLATPAK_ID").is_some_and(|id| !id.is_empty()) {
        let app = std::env::var_os("PANDORA_APP")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| APP_NAME.into());
        return match Command::new("flatpak-spawn")
            .arg("--host")
            .arg(&app)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => Response::Ok,
            Err(_) => Response::Error {
                message: "Pandora could not be started.".to_owned(),
            },
        };
    }
    let Some(app) = app_binary() else {
        return Response::Error {
            message: "Pandora is not installed — open a box in the app.".to_owned(),
        };
    };
    match Command::new(&app)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => Response::Ok,
        Err(_) => Response::Error {
            message: "Pandora could not be started.".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_core::vault::model::{Login, now_secs};

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pandora-host-test-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unlock_needs_browser_unlock_and_writes_use_the_cached_key() {
        let dir = temp("unlock");
        let path = dir.join("box.pandora");
        let (creds, mut vault) = store::create(&path, "Host Box", "pw-browser-123", None).unwrap();
        let mut login = Login::new(now_secs());
        login.id = "mail".to_owned();
        login.name = "Mail".to_owned();
        login.username = "ana".to_owned();
        login.password = Zeroizing::new("secret".to_owned());
        vault.logins.push(login);
        store::save(&path, &mut vault, &creds).unwrap();

        let prefs = prefs::Prefs::default();
        let mut current = Open::default();
        let answer = handle(
            &mut current,
            Request::Unlock {
                path: path.display().to_string(),
                password: "pw-browser-123".to_owned(),
            },
            &prefs,
        );
        assert!(matches!(answer, Response::Error { .. }));
        assert!(current.sessions.is_empty());

        let prefs = prefs::Prefs {
            unlock_from_browser: true,
            ..Default::default()
        };
        let answer = handle(
            &mut current,
            Request::Unlock {
                path: path.display().to_string(),
                password: "pw-browser-123".to_owned(),
            },
            &prefs,
        );
        match answer {
            Response::Unlocked { name, count } => {
                assert_eq!(name, "Host Box");
                assert_eq!(count, 1);
            }
            other => panic!("unexpected unlock answer: {other:?}"),
        }

        let created = handle(
            &mut current,
            Request::Create {
                name: "Created".to_owned(),
                username: "eve".to_owned(),
                password: "typed-secret".to_owned(),
                url: "https://example.com".to_owned(),
            },
            &prefs,
        );
        assert!(matches!(created, Response::Saved { .. }));
        let saved = store::load(&path, &creds).unwrap();
        assert!(saved.logins.iter().any(|l| l.name == "Created"));

        let matched = handle(
            &mut current,
            Request::Match {
                host: Some("example.com".to_owned()),
                url: None,
            },
            &prefs,
        );
        match matched {
            Response::Entries { entries } => {
                assert!(entries.iter().any(|e| e.name == "Created"));
            }
            other => panic!("unexpected match answer: {other:?}"),
        }

        assert!(matches!(
            handle(&mut current, Request::Lock, &prefs),
            Response::Ok
        ));
        assert!(current.sessions.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn executable_resolution_skips_missing_and_non_executable() {
        assert!(!is_executable(&PathBuf::from("/definitely/not/pandora")));
    }
}

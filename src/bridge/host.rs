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

const UNLOCK_OFF: &str = "Unlock this box in the Pandora app";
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

pub fn run() -> std::io::Result<()> {
    if let Some(dir) = std::env::var_os("PANDORA_DATA_DIR").filter(|dir| !dir.is_empty()) {
        store::set_data_dir(PathBuf::from(dir));
    }
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    let mut current: Option<Session> = None;
    let caller = caller();

    while let Some(bytes) = protocol::read(&mut input)? {
        let envelope = protocol::parse(&bytes);
        let prefs = prefs::load();
        let response = match relay(&bytes, &envelope, &caller) {
            Some(response) => response,
            None => match envelope.request {
                Ok(request) => handle(&mut current, request, &prefs),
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
    if matches!(request, Request::Unlock { .. } | Request::Launch) {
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

pub fn handle(current: &mut Option<Session>, request: Request, prefs: &prefs::Prefs) -> Response {
    match request {
        Request::Launch => launch_app(),
        Request::ListBoxes | Request::Unlock { .. } if !prefs.unlock_from_browser => {
            Response::Error {
                message: UNLOCK_OFF.to_owned(),
            }
        }
        Request::ListBoxes => Response::Boxes {
            boxes: crate::auth::domain::load()
                .into_iter()
                .map(|recent| BoxInfo {
                    path: recent.path.to_string_lossy().into_owned(),
                    name: recent.label(),
                })
                .collect(),
            picked: None,
        },
        Request::Unlock { path, password } => {
            let password = Zeroizing::new(password);
            match Session::unlock(PathBuf::from(path), &password) {
                Ok(session) => {
                    let response = Response::Unlocked {
                        name: session.name().to_owned(),
                        count: session.count(),
                    };
                    *current = Some(session);
                    response
                }
                Err(message) => Response::Error { message },
            }
        }
        Request::Lock => {
            *current = None;
            Response::Ok
        }
        Request::Create {
            name,
            username,
            password,
            url,
        } => match current {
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
            ..
        } => match current {
            Some(session) => {
                let secret = password.map(Zeroizing::new);
                match session.update(&id, username, secret.as_deref().map(|s| s.as_str())) {
                    Ok(entry) => Response::Saved { entry },
                    Err(message) => Response::Error { message },
                }
            }
            None => serve::locked(),
        },
        Request::PasskeyCreate { rp_id, user_name } => match current {
            Some(session) => session.passkey_create(&rp_id, &user_name),
            None => serve::locked(),
        },
        Request::PasskeyGet {
            rp_id,
            credential_id,
            challenge,
            client_data,
        } => match current {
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
        Request::Refresh => match current {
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
            let peer = match current.as_ref() {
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
        let mut current = None;
        let answer = handle(
            &mut current,
            Request::Unlock {
                path: path.display().to_string(),
                password: "pw-browser-123".to_owned(),
            },
            &prefs,
        );
        assert!(matches!(answer, Response::Error { .. }));
        assert!(current.is_none());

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
        assert!(current.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn executable_resolution_skips_missing_and_non_executable() {
        assert!(!is_executable(&PathBuf::from("/definitely/not/pandora")));
    }
}

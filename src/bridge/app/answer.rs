use std::path::{Path, PathBuf};

use pandora_core::bridge::protocol::{BoxInfo, Candidate, Request, Response};
use pandora_core::bridge::serve::{self, Peer};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Session;
use crate::shell::views::state::App;
impl App {
    pub(super) fn bridge_boxes(&self) -> Vec<(PathBuf, String)> {
        self.boxes
            .session
            .iter()
            .chain(self.boxes.tabs.iter())
            .map(|s| (s.path.clone(), s.vault.name.clone()))
            .collect()
    }

    pub(crate) fn bridge_is_open(&self, path: &Path) -> bool {
        self.bridge_named(path).is_some()
    }

    pub(crate) fn bridge_named(&self, path: &Path) -> Option<&Session> {
        self.boxes
            .session
            .iter()
            .chain(self.boxes.tabs.iter())
            .find(|s| s.path == path)
    }

    pub(super) fn bridge_pick(&mut self, path: Option<&Path>) -> Option<&mut Session> {
        if let Some(path) = path {
            if self.boxes.session.as_ref().is_some_and(|s| s.path == path) {
                return self.boxes.session.as_mut();
            }
            if let Some(at) = self.boxes.tabs.iter().position(|s| s.path == path) {
                return self.boxes.tabs.get_mut(at);
            }
        }
        if self.boxes.session.is_some() {
            self.boxes.session.as_mut()
        } else {
            self.boxes.tabs.first_mut()
        }
    }

    pub(super) fn bridge_candidates(&self, page: Option<&str>) -> Vec<Candidate> {
        let mut out = Vec::new();
        for session in self.boxes.session.iter().chain(self.boxes.tabs.iter()) {
            let path = session.path.display().to_string();
            let box_name = session.vault.name.clone();
            let found = match page {
                Some(page) => serve::matches(&session.vault, page),
                None => serve::entries(&session.vault),
            };
            out.extend(found.into_iter().map(|entry| Candidate {
                box_path: Some(path.clone()),
                box_name: Some(box_name.clone()),
                ..entry
            }));
        }
        out
    }

    pub(super) fn bridge_answer(&mut self, request: Request) -> (Response, Option<PathBuf>) {
        match request {
            Request::ListBoxes => {
                let open = self.bridge_boxes();
                let mut boxes: Vec<BoxInfo> = open
                    .iter()
                    .map(|(path, name)| BoxInfo {
                        path: path.display().to_string(),
                        name: name.clone(),
                        open: true,
                    })
                    .collect();
                if self.prefs.unlock_from_browser {
                    for recent in &self.recents {
                        if !open.iter().any(|(path, _)| path == &recent.path) {
                            boxes.push(BoxInfo {
                                path: recent.path.display().to_string(),
                                name: recent.label(),
                                open: false,
                            });
                        }
                    }
                }
                let picked = self
                    .bridge
                    .picked
                    .as_ref()
                    .filter(|path| open.iter().any(|(p, _)| p == *path))
                    .or_else(|| open.first().map(|(p, _)| p))
                    .map(|path| path.display().to_string());
                return (Response::Boxes { boxes, picked }, None);
            }
            Request::Select { path } => {
                let path = PathBuf::from(path);
                if !self.bridge_is_open(&path) {
                    return (
                        Response::Error {
                            message: "That box is not open".to_owned(),
                        },
                        None,
                    );
                }
                self.bridge.picked = Some(path);
                return (Response::Ok, None);
            }
            Request::Unlock { .. } => {
                return (
                    Response::Error {
                        message: "Opening a box happens in the Pandora window".to_owned(),
                    },
                    None,
                );
            }
            Request::Entries => {
                if self.bridge_boxes().is_empty() {
                    return (serve::locked(), None);
                }
                return (
                    Response::Entries {
                        entries: self.bridge_candidates(None),
                    },
                    None,
                );
            }
            Request::Match { host, url } => {
                if self.bridge_boxes().is_empty() {
                    return (serve::locked(), None);
                }
                let page = url.as_deref().or(host.as_deref()).unwrap_or_default();
                return (
                    Response::Entries {
                        entries: self.bridge_candidates(Some(page)),
                    },
                    None,
                );
            }
            _ => {}
        }

        let named = match &request {
            Request::Reveal { box_path, .. } | Request::Update { box_path, .. } => {
                box_path.as_deref().map(PathBuf::from)
            }
            _ => None,
        };
        let target = named.or_else(|| self.bridge.picked.clone());

        match request {
            Request::Refresh => (
                match self.bridge_pick(target.as_deref()) {
                    Some(session) => Response::Unlocked {
                        name: session.vault.name.clone(),
                        count: session.vault.logins.len(),
                    },
                    None => serve::locked(),
                },
                None,
            ),
            Request::Create {
                name,
                username,
                password,
                url,
            } => {
                let (path, response) = {
                    let Some(session) = self.bridge_pick(target.as_deref()) else {
                        return (serve::locked(), None);
                    };
                    let entry =
                        serve::create_login(&mut session.vault, name, username, &password, url);
                    let path = session.path.clone();
                    session.mark_now();
                    (path, Response::Saved { entry })
                };
                (response, Some(path))
            }
            Request::Update {
                id,
                username,
                password,
                ..
            } => {
                let (path, response) = {
                    let Some(session) = self.bridge_pick(target.as_deref()) else {
                        return (serve::locked(), None);
                    };
                    let Some(entry) =
                        serve::update_login(&mut session.vault, &id, username, password.as_deref())
                    else {
                        return (
                            Response::Error {
                                message: "No such entry".to_owned(),
                            },
                            None,
                        );
                    };
                    let path = session.path.clone();
                    session.mark_now();
                    (path, Response::Saved { entry })
                };
                (response, Some(path))
            }
            Request::PasskeyCreate { rp_id, user_name } => {
                let (path, response) = {
                    let Some(session) = self.bridge_pick(target.as_deref()) else {
                        return (serve::locked(), None);
                    };
                    let response = pandora_core::host::passkeys::create_in(
                        &mut session.vault,
                        &rp_id,
                        &user_name,
                    );
                    let path = session.path.clone();
                    let changed = !matches!(response, Response::Error { .. });
                    if changed {
                        session.mark_now();
                    }
                    (path, response)
                };
                if matches!(response, Response::Error { .. }) {
                    (response, None)
                } else {
                    (response, Some(path))
                }
            }
            Request::PasskeyGet {
                rp_id,
                credential_id,
                challenge,
                client_data,
            } => {
                let (path, response) = {
                    let Some(session) = self.bridge_pick(target.as_deref()) else {
                        return (serve::locked(), None);
                    };
                    let (Ok(id), Ok(data)) = (
                        pandora_core::vault::codec::decode(&credential_id),
                        pandora_core::vault::codec::decode(&client_data),
                    ) else {
                        return (
                            Response::Error {
                                message: "The page sent something unreadable".to_owned(),
                            },
                            None,
                        );
                    };
                    if !String::from_utf8_lossy(&data).contains(&challenge) {
                        return (
                            Response::Error {
                                message: "The client data is not for this challenge".to_owned(),
                            },
                            None,
                        );
                    }
                    let response = pandora_core::host::passkeys::assert_in(
                        &mut session.vault,
                        &rp_id,
                        &id,
                        &data,
                    );
                    let path = session.path.clone();
                    let changed = !matches!(response, Response::Error { .. });
                    if changed {
                        session.mark_now();
                    }
                    (path, response)
                };
                if matches!(response, Response::Error { .. }) {
                    (response, None)
                } else {
                    (response, Some(path))
                }
            }
            Request::Lock => (
                Response::Error {
                    message: "Lock the Pandora window instead".to_owned(),
                },
                None,
            ),
            Request::Generate { length } => {
                let mut recipe = crate::generator::domain::Recipe::default();
                if let Some(length) = length {
                    recipe.len = length.clamp(
                        crate::generator::domain::MIN_LEN,
                        crate::generator::domain::MAX_LEN,
                    );
                }
                let password = crate::generator::domain::generate(&recipe);
                (
                    Response::Generated {
                        password: password.to_string(),
                    },
                    None,
                )
            }
            other => {
                let peer = match self.bridge_pick(target.as_deref()) {
                    Some(session) => Peer::Open(&session.vault),
                    None => Peer::Locked {
                        unlockable: self.prefs.unlock_from_browser,
                    },
                };
                (
                    serve::read(&other, peer).unwrap_or_else(|| Response::Error {
                        message: t("the extension asked for something Pandora does not serve")
                            .to_owned(),
                    }),
                    None,
                )
            }
        }
    }
}

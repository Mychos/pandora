use std::path::Path;
use std::sync::mpsc;

use gpui::Context;
use pandora_core::shared::utils::import::{self, Bundle};
use pandora_core::vault::model::{Login, Note, Otp, now_secs};
use zeroize::Zeroizing;

use crate::shell::views::state::{App, BoxReply, Pick};
impl App {
    pub fn pick_import(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .add_filter("Export", &["csv", "json", "1pux", "xml"])
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::Import, rx));
        cx.notify();
    }

    pub fn import_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(path_of_session) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            self.show_import = false;
            cx.notify();
            return;
        };
        self.show_import = false;
        let path = path.to_path_buf();
        self.set_status(
            pandora_core::shared::i18n::t("Importing…"),
            crate::boxes::domain::StatusKind::Info,
        );
        let started = self.spawn_task("pandora-import", move || {
            let result = (|| -> Result<Bundle, String> {
                let bytes =
                    std::fs::read(&path).map_err(|e| format!("Could not read the file: {e}"))?;
                if std::str::from_utf8(&bytes).is_ok_and(|s| {
                    let head = s.lines().next().unwrap_or("").to_lowercase();
                    head.contains("name")
                        && (head.contains("password") || head.contains("username"))
                }) {
                    let text = String::from_utf8_lossy(&bytes);
                    parse_csv_bundle(&text)
                } else {
                    import::read(&bytes)
                }
            })();
            BoxReply::Imported {
                path: path_of_session,
                result,
            }
        });
        if !started {
            self.fail("Could not start the import");
        }
        cx.notify();
    }
}

fn parse_csv_bundle(text: &str) -> Result<Bundle, String> {
    let rows = parse_csv(text);
    if rows.is_empty() {
        return Err("The CSV is empty".to_owned());
    }
    let header: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase().replace([' ', '_'], ""))
        .collect();
    let find = |names: &[&str]| header.iter().position(|h| names.contains(&h.as_str()));
    let name = find(&["name", "title", "account"]);
    let user = find(&["username", "user", "login"]);
    let pass = find(&["password"]);
    let url = find(&["url", "website"]);
    let notes = find(&["notes", "note"]);
    let folder = find(&["folder", "group"]);
    let kind = find(&["kind", "type"]);
    let totp = find(&["totp", "otp"]);
    if name.is_none() && pass.is_none() {
        return Err("No recognizable columns — this app reads name,username,password,url,notes,folder,kind,totp".to_owned());
    }
    let mut bundle = Bundle::default();
    for row in rows.iter().skip(1) {
        let get = |i: Option<usize>| i.and_then(|i| row.get(i)).map(String::as_str).unwrap_or("");
        let name = get(name);
        if name.is_empty() && get(pass).is_empty() {
            continue;
        }
        let kind = get(kind).to_lowercase();
        if kind.starts_with("code") || kind.starts_with("otp") {
            let mut otp = Otp::new(now_secs());
            otp.name = name.to_owned();
            otp.secret = Zeroizing::new(get(totp).to_owned());
            bundle.otps.push(otp);
        } else if kind.starts_with("note") {
            let mut note = Note::new(now_secs());
            note.name = name.to_owned();
            note.body = Zeroizing::new(get(notes).to_owned());
            bundle.notes.push((get(folder).to_owned(), note));
        } else {
            let mut login = Login::new(now_secs());
            login.name = name.to_owned();
            login.username = get(user).to_owned();
            login.password = Zeroizing::new(get(pass).to_owned());
            login.url = get(url).to_owned();
            login.notes = Zeroizing::new(get(notes).to_owned());
            bundle.logins.push(login);
        }
    }
    Ok(bundle)
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => {
                quoted = true;
                started = true;
            }
            ',' => {
                row.push(std::mem::take(&mut cell));
                started = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if started || !cell.is_empty() || !row.is_empty() {
                    row.push(std::mem::take(&mut cell));
                    rows.push(std::mem::take(&mut row));
                }
                started = false;
            }
            _ => {
                cell.push(c);
                started = true;
            }
        }
    }
    if started || !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

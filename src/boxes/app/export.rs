use std::path::PathBuf;

use gpui::Context;

use crate::shell::views::state::App;
use pandora_core::vault::model::Vault;
impl App {
    pub(super) fn export_csv(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let vault = s.snapshot();
        let neutral = matches!(
            self.confirm,
            Some(crate::boxes::domain::Confirm::ExportCsv { neutral: true })
        );
        self.set_status(
            pandora_core::shared::i18n::t("Exporting…"),
            crate::boxes::domain::StatusKind::Info,
        );
        let started = self.spawn_task("pandora-export", move || {
            let result = (|| -> Result<String, String> {
                let text = csv_export(&vault);
                let dir = dirs_download();
                let name = if neutral {
                    "pandora-export.csv".to_owned()
                } else {
                    format!("{}.csv", sanitize_file(&vault.name))
                };
                let path = dir.join(name);
                std::fs::write(&path, text.as_bytes())
                    .map_err(|e| format!("Cannot write export: {e}"))?;
                Ok(format!("Exported to {}", path.display()))
            })();
            crate::shell::views::state::BoxReply::Exported { result }
        });
        if !started {
            self.fail("Could not start the export");
        }
        cx.notify();
    }

    pub(super) fn export_file(&mut self, id: &str, neutral: bool, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let vault = s.vault.clone();
        let id = id.to_owned();
        self.set_status(
            pandora_core::shared::i18n::t("Exporting…"),
            crate::boxes::domain::StatusKind::Info,
        );
        let started = self.spawn_task("pandora-export", move || {
            let result = (|| -> Result<String, String> {
                let Some(pandora_core::vault::model::Entry::File(file)) =
                    vault.drive.iter().find(|e| e.id() == id)
                else {
                    return Err("Cannot read the file".to_owned());
                };
                let dir = dirs_download();
                let path = dir.join(crate::drive::domain::export_name(
                    &file.name, &file.id, neutral,
                ));
                let mut sink = pandora_core::vault::store::private_sink(&path)
                    .map_err(|e| format!("Export failed: {e}"))?;
                vault
                    .copy_file_to(file, &mut sink)
                    .map_err(|e| format!("Export failed: {e}"))?;
                use std::io::Write;
                sink.flush().map_err(|e| format!("Export failed: {e}"))?;
                Ok(format!("Saved to {}", path.display()))
            })();
            crate::shell::views::state::BoxReply::Exported { result }
        });
        if !started {
            self.fail("Could not start the export");
        }
        cx.notify();
    }
}

fn dirs_download() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(pandora_core::vault::store::data_dir)
}

fn sanitize_file(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || ".-_ ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "pandora-export".into()
    } else {
        cleaned.trim().to_owned()
    }
}

fn csv_export(vault: &Vault) -> String {
    let mut out = String::from("name,username,password,url,notes,folder,kind,totp\n");
    for it in vault.records() {
        let (user, pass, url, notes, totp) = match it {
            pandora_core::vault::model::Any::Login(l) => (
                l.username.as_str(),
                l.password.as_str(),
                l.url.as_str(),
                l.notes.as_str(),
                "",
            ),
            pandora_core::vault::model::Any::Drive(pandora_core::vault::model::Entry::Note(n)) => {
                ("", "", "", n.body.as_str(), "")
            }
            pandora_core::vault::model::Any::Otp(o) => ("", "", "", "", o.secret.as_str()),
            _ => continue,
        };
        for cell in [
            it.name(),
            user,
            pass,
            url,
            notes,
            "",
            it.kind().label(),
            totp,
        ] {
            out.push('"');
            out.push_str(&cell.replace('"', "\"\""));
            out.push_str("\",");
        }
        out.pop();
        out.push('\n');
    }
    out
}

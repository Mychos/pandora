use crate::vault::model::{Any, Entry, Field, Vault};
use crate::vault::tree as folders;
use std::mem;
use zeroize::Zeroizing;
pub const HEADER: &str = "name,username,password,url,notes,folder,kind,totp,fields";

pub fn write(vault: &Vault) -> Zeroizing<String> {
    let mut out = Zeroizing::new(format!("{HEADER}\n"));
    for it in vault.records() {
        let folder = folder_path(vault, it.folder());
        let note_body = match &it {
            Any::Drive(Entry::Note(note)) => vault.note_text(note).unwrap_or_default(),
            _ => zeroize::Zeroizing::new(String::new()),
        };
        // Only the columns a record carries; a file has bytes a text file cannot hold.
        let (username, password, url, notes, totp) = match it {
            Any::Login(it) => (
                it.username.as_str(),
                it.password.as_str(),
                it.url.as_str(),
                it.notes.as_str(),
                "",
            ),
            Any::Drive(Entry::Note(_)) => ("", "", "", note_body.as_str(), ""),
            // A private key has no shape in a text file, and a passkey has no row:
            // exporting one would put a credential in the clear for no reason.
            Any::Drive(Entry::File(_)) | Any::Passkey(_) => continue,
            Any::Otp(it) => ("", "", "", "", it.secret.as_str()),
        };
        let fields = match it {
            Any::Login(it) => encode_fields(&it.fields),
            _ => String::new(),
        };
        for value in [
            it.name(),
            username,
            password,
            url,
            notes,
            folder.as_str(),
            it.kind().label(),
            totp,
            fields.as_str(),
        ] {
            cell(&mut out, value);
        }
        out.pop(); // the row ends with a newline, not a trailing comma
        out.push('\n');
    }
    out
}

/// Every custom field of one row as one cell: JSON when this app wrote it, and a
/// `label: value` per line when another manager did.
fn encode_fields(fields: &[Field]) -> String {
    if fields.is_empty() {
        return String::new();
    }
    serde_json::to_string(fields).unwrap_or_default()
}

fn cell(out: &mut String, value: &str) {
    if value.contains([',', '"', '\n', '\r']) {
        out.push('"');
        out.push_str(&value.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(value);
    }
    out.push(',');
}

/// RFC 4180 rows with a UTF-8 BOM ignored. A stray quote in an unquoted cell is
/// literal; an unterminated quote runs to the end of the file instead of panicking.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    parse_delimited(text, ',')
}

fn parse_delimited(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cells: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    // Has this row seen anything? A blank line is dropped, a row of empty cells is not.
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
            c if c == delimiter => {
                cells.push(mem::take(&mut cell));
                started = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if started || !cell.is_empty() || !cells.is_empty() {
                    cells.push(mem::take(&mut cell));
                    rows.push(mem::take(&mut cells));
                }
                started = false;
            }
            _ => {
                cell.push(c);
                started = true;
            }
        }
    }
    if started || !cell.is_empty() || !cells.is_empty() {
        cells.push(cell);
        rows.push(cells);
    }
    rows
}

/// Store the full path of a nested folder in the CSV column.
fn folder_path(vault: &Vault, folder: Option<&str>) -> String {
    folders::path(vault, folder)
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join("/")
}

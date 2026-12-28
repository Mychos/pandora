use gpui::SharedString;
use pandora_core::vault::model::Entry;
use zeroize::Zeroizing;

use std::collections::{HashMap, HashSet};

use crate::drive::domain::{DriveCache, DriveKind, DriveRow, DriveTreeCache, DriveTreeRow};
use crate::shared::query::Query;
use crate::shell::domain::Session;

pub(crate) fn ensure_drive(session: &mut Session) {
    let revision = session.edit_version;
    if session.drive_cache.as_ref().is_some_and(|cache| {
        cache.revision == revision
            && cache.query == session.search
            && cache.folder.as_deref() == session.folder.as_deref()
    }) {
        return;
    }
    let query = Query::new(&session.search);
    let blank = query.is_empty();
    if session.drive_cache.as_ref().is_some_and(|cache| {
        cache.query == session.search && cache.folder.as_deref() == session.folder.as_deref()
    }) {
        let fingerprint = drive_fingerprint(&session.vault, !blank);
        if session
            .drive_cache
            .as_ref()
            .is_some_and(|cache| cache.fingerprint == fingerprint)
        {
            if let Some(cache) = session.drive_cache.as_mut() {
                cache.revision = revision;
            }
            return;
        }
    }
    let mut rows = Vec::new();
    let trail;
    let vault_name;
    {
        let Session {
            vault,
            folder,
            note_cache,
            ..
        } = session;
        if blank {
            note_cache.clear();
        }
        for dir in pandora_core::vault::tree::children(vault, folder.as_deref()) {
            if blank || query.matches(&dir.name) {
                rows.push(DriveRow {
                    id: dir.id.clone().into(),
                    name: dir.name.clone().into(),
                    kind: DriveKind::Folder,
                    element_id: format!("drive-card-{}", dir.id).into(),
                });
            }
        }
        for entry in &vault.drive {
            if entry.folder() != folder.as_deref() {
                continue;
            }
            let keep = blank
                || query.matches(entry.name())
                || match entry {
                    Entry::Note(note) => {
                        if note.loaded || note.record.is_none() {
                            query.matches(note.body.as_str())
                        } else {
                            let digest = note
                                .record
                                .as_ref()
                                .map_or("", |record| record.digest.as_str());
                            let fresh = note_cache
                                .get(&note.id)
                                .is_some_and(|(kept, _)| kept == digest);
                            if !fresh {
                                let text = vault
                                    .note_text(note)
                                    .unwrap_or_else(|_| Zeroizing::new(String::new()));
                                note_cache.insert(note.id.clone(), (digest.to_owned(), text));
                            }
                            note_cache.get(&note.id).is_some_and(|(kept, text)| {
                                kept == digest && query.matches(text.as_str())
                            })
                        }
                    }
                    Entry::File(_) => false,
                };
            if keep {
                rows.push(DriveRow {
                    id: SharedString::from(entry.id().to_owned()),
                    name: SharedString::from(entry.name().to_owned()),
                    kind: match entry {
                        Entry::Note(_) => DriveKind::Note,
                        Entry::File(f) => DriveKind::File(f.bytes()),
                    },
                    element_id: SharedString::from(format!("drive-card-{}", entry.id())),
                });
            }
        }
        trail = pandora_core::vault::tree::path(vault, folder.as_deref())
            .iter()
            .map(|folder| {
                (
                    SharedString::from(folder.id.clone()),
                    SharedString::from(folder.name.clone()),
                )
            })
            .collect();
        vault_name = SharedString::from(vault.name.clone());
    }
    let fingerprint = drive_fingerprint(&session.vault, !blank);
    let index = session
        .vault
        .drive
        .iter()
        .enumerate()
        .map(|(position, entry)| (entry.id().to_owned(), position))
        .collect();
    session.drive_cache = Some(DriveCache {
        revision,
        fingerprint,
        query: session.search.clone(),
        folder: session.folder.clone(),
        rows,
        kinds: vec![Default::default(); session.vault.drive.len()],
        index,
        trail,
        vault_name,
    });
}

pub(crate) fn ensure_tree(session: &mut Session) {
    let revision = session.edit_version;
    if session
        .drive_tree
        .as_ref()
        .is_some_and(|cache| cache.revision == revision && cache.collapsed == session.collapsed)
    {
        return;
    }
    if session
        .drive_tree
        .as_ref()
        .is_some_and(|cache| cache.collapsed == session.collapsed)
    {
        let fingerprint = folder_fingerprint(&session.vault);
        if session
            .drive_tree
            .as_ref()
            .is_some_and(|cache| cache.fingerprint == fingerprint)
        {
            if let Some(cache) = session.drive_tree.as_mut() {
                cache.revision = revision;
            }
            return;
        }
    }
    fn walk<'a>(
        vault: &'a pandora_core::vault::model::Vault,
        by_parent: &HashMap<&'a str, Vec<usize>>,
        indices: &[usize],
        depth: usize,
        collapsed: Option<&HashSet<String>>,
        seen: &mut HashSet<&'a str>,
        out: &mut Vec<DriveTreeRow>,
    ) {
        const CAP: usize = 32;
        if depth > CAP {
            return;
        }
        for &index in indices {
            let folder = &vault.folders[index];
            if !seen.insert(folder.id.as_str()) {
                continue;
            }
            let kids = by_parent
                .get(folder.id.as_str())
                .is_some_and(|children| !children.is_empty());
            out.push(DriveTreeRow {
                depth,
                id: SharedString::from(folder.id.clone()),
                name: SharedString::from(folder.name.clone()),
                kids,
                count: 0,
                element_id: SharedString::from(format!("folder-{}", folder.id)),
                edit_id: SharedString::from(format!("folder-edit-{}", folder.id)),
            });
            if kids && !collapsed.is_some_and(|collapsed| collapsed.contains(&folder.id)) {
                walk(
                    vault,
                    by_parent,
                    &by_parent[folder.id.as_str()],
                    depth + 1,
                    collapsed,
                    seen,
                    out,
                );
            }
        }
    }
    let (mut rows, mut all) = (Vec::new(), Vec::new());
    {
        let vault = &session.vault;
        let collapsed = &session.collapsed;
        let mut by_parent: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut roots: Vec<usize> = Vec::new();
        for (index, folder) in vault.folders.iter().enumerate() {
            if let Some(parent) = folder.parent.as_deref() {
                by_parent.entry(parent).or_default().push(index);
            } else {
                roots.push(index);
            }
        }
        let mut seen = HashSet::new();
        walk(
            vault,
            &by_parent,
            &roots,
            0,
            Some(collapsed),
            &mut seen,
            &mut rows,
        );
        let mut seen = HashSet::new();
        walk(vault, &by_parent, &roots, 0, None, &mut seen, &mut all);
        let mut counts = HashMap::<&str, usize>::new();
        for parent in vault
            .folders
            .iter()
            .filter_map(|f| f.parent.as_deref())
            .chain(vault.drive.iter().filter_map(Entry::folder))
        {
            *counts.entry(parent).or_default() += 1;
        }
        for row in rows.iter_mut().chain(&mut all) {
            row.count = counts.get(row.id.as_str()).copied().unwrap_or_default();
        }
    }
    let fingerprint = folder_fingerprint(&session.vault);
    session.drive_tree = Some(DriveTreeCache {
        revision,
        fingerprint,
        collapsed: session.collapsed.clone(),
        rows,
        all,
    });
}

fn folder_fingerprint(vault: &pandora_core::vault::model::Vault) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for folder in &vault.folders {
        folder.id.hash(&mut hasher);
        folder.name.hash(&mut hasher);
        folder.parent.hash(&mut hasher);
    }
    for entry in &vault.drive {
        entry.folder().hash(&mut hasher);
    }
    hasher.finish()
}

fn drive_fingerprint(vault: &pandora_core::vault::model::Vault, include_bodies: bool) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    vault.name.hash(&mut hasher);
    folder_fingerprint(vault).hash(&mut hasher);
    for entry in &vault.drive {
        match entry {
            Entry::Note(note) => {
                0u8.hash(&mut hasher);
                note.id.hash(&mut hasher);
                note.name.hash(&mut hasher);
                note.folder.hash(&mut hasher);
                if include_bodies {
                    if note.loaded || note.record.is_none() {
                        note.body.as_str().hash(&mut hasher);
                    } else if let Some(record) = &note.record {
                        record.digest.hash(&mut hasher);
                    }
                }
            }
            Entry::File(file) => {
                1u8.hash(&mut hasher);
                file.id.hash(&mut hasher);
                file.modified.hash(&mut hasher);
                file.bytes().hash(&mut hasher);
                file.name.hash(&mut hasher);
                file.folder.hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_core::vault::model::{File, Note, Vault};

    #[test]
    fn drive_fingerprint_tracks_folders_names_and_loaded_body() {
        let mut vault = Vault::new("Test");
        let mut note = Note::new(1);
        note.id = "note".to_owned();
        note.name = "Diary".to_owned();
        note.body = Zeroizing::new("one".to_owned());
        vault.drive.push(Entry::Note(note));
        vault
            .drive
            .push(Entry::File(File::new("mine.txt".to_owned(), vec![1], 1)));
        let base = drive_fingerprint(&vault, false);
        let base_with_body = drive_fingerprint(&vault, true);
        if let Entry::Note(note) = &mut vault.drive[0] {
            note.body = Zeroizing::new("two".to_owned());
        }
        assert_eq!(drive_fingerprint(&vault, false), base);
        assert_ne!(drive_fingerprint(&vault, true), base_with_body);
        if let Entry::Note(note) = &mut vault.drive[0] {
            note.name = "Journal".to_owned();
        }
        assert_ne!(drive_fingerprint(&vault, false), base);
        let folder = pandora_core::vault::model::Folder::new("Docs", None, 1);
        vault.folders.push(folder);
        assert_ne!(drive_fingerprint(&vault, false), base);
        let folder_base = folder_fingerprint(&vault);
        vault.folders[0].name = "Archive".to_owned();
        assert_ne!(folder_fingerprint(&vault), folder_base);
    }
}

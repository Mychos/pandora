use gpui::Context;

use crate::shell::views::state::App;
impl App {
    pub fn reorder_record(
        &mut self,
        dragged: &str,
        anchor: &str,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let kind = s.vault.any(dragged).map(|it| it.kind());
        let folders = s.is_folder(dragged);
        let changed = if folders {
            shift(
                &mut s.vault.folders,
                dragged,
                anchor,
                after,
                |f| f.id.clone(),
                |f| f.parent.clone(),
            )
        } else {
            match kind {
                Some(pandora_core::vault::model::Kind::Login) => shift(
                    &mut s.vault.logins,
                    dragged,
                    anchor,
                    after,
                    |l| l.id.clone(),
                    |_| None,
                ),
                Some(pandora_core::vault::model::Kind::Otp) => shift(
                    &mut s.vault.otps,
                    dragged,
                    anchor,
                    after,
                    |o| o.id.clone(),
                    |_| None,
                ),
                Some(
                    pandora_core::vault::model::Kind::Note | pandora_core::vault::model::Kind::File,
                ) => shift(
                    &mut s.vault.drive,
                    dragged,
                    anchor,
                    after,
                    |e| e.id().to_owned(),
                    |e| e.folder().map(str::to_owned),
                ),
                _ => false,
            }
        };
        if changed {
            s.commit(dragged);
            cx.notify();
        }
    }
}

fn shift<T>(
    items: &mut Vec<T>,
    dragged: &str,
    anchor: &str,
    after: bool,
    id: impl Fn(&T) -> String,
    group: impl Fn(&T) -> Option<String>,
) -> bool {
    if dragged == anchor {
        return false;
    }
    let Some(from) = items.iter().position(|it| id(it) == dragged) else {
        return false;
    };
    let parent = group(&items[from]);
    if !items
        .iter()
        .any(|it| id(it) == anchor && group(it) == parent)
    {
        return false;
    }
    let item = items.remove(from);
    let Some(anchor_pos) = items.iter().position(|it| id(it) == anchor) else {
        items.insert(from, item);
        return false;
    };
    let insert = if after { anchor_pos + 1 } else { anchor_pos };
    items.insert(insert, item);
    true
}

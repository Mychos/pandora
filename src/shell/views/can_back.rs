use super::*;
pub(crate) fn can_back(app: &App) -> bool {
    app.dropdown.is_some()
        || app.row_menu.is_some()
        || app.find.open
        || app.show_general
        || app.prefs_open
        || app.show_trash
        || app.show_qr
        || app.show_share
        || app.show_import
        || app.confirm.is_some()
        || app.generator.entry.is_some()
        || app.brand_picker
        || !app.history.is_empty()
        || app.boxes.session.as_ref().is_some_and(|s| {
            s.selected.is_some()
                || s.show_new
                || s.editing_entry.is_some()
                || s.editing_folder.is_some()
                || s.new_folder.is_some()
                || s.moving_entry.is_some()
        })
}

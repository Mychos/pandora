//! Interactive flows over the real GPUI window in the headless test platform.

use std::path::PathBuf;

use gpui::{
    Focusable as _, KeyUpEvent, Keystroke, Modifiers, MouseButton, TestAppContext,
    VisualTestContext, point, px,
};
use pandora::boxes::domain::{EntryPanel, Screen, Tab};
use pandora::shared::{theme, ui};
use pandora::shell::views::App;
use pandora_core::vault::model::{Entry, File as FileEntry, Login, Note, Otp, Vault};
use zeroize::Zeroizing;

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("pandora-gpui-flows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        pandora_core::vault::store::set_data_dir(dir.clone());
        dir
    })
    .clone()
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

fn frame(cx: &mut VisualTestContext) {
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} was not painted"))
        .center();
    cx.simulate_mouse_move(center, None, Modifiers::default());
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
}

fn box_with_login() -> (PathBuf, Vault) {
    let dir = home();
    let path = dir.join("flows.pandora");
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Personal", "master-pass-123", None)
            .expect("a box");
    let mut login = Login::new(1);
    login.id = "github".to_owned();
    login.name = "GitHub".to_owned();
    login.username = "ana".to_owned();
    login.password = Zeroizing::new("hunter2-hunter2".to_owned());
    login.url = "https://github.com".to_owned();
    vault.logins.push(login);
    let (_, _) = (creds, &mut vault);
    // Save the seeded box back so reloads match the screen.
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    (path, vault)
}

#[gpui::test]
fn tabs_editing_search_clipboard_and_lock(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let (path, vault) = box_with_login();
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.enter(creds, vault, path, cx);
    });
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert_eq!(app.screen, Screen::Main);
        assert!(app.boxes.session.is_some());
    });

    // The pane strip switches with a real click.
    click(cx, "tab-Files");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Drive)
    });
    click(cx, "tab-Codes");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Codes)
    });
    click(cx, "tab-Passwords");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Passwords)
    });

    // Selecting a row opens the editor and Ctrl+C copies its password.
    click(cx, "login-github");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.selected().as_deref(), Some("github"));
    });
    // A focused row also activates from the keyboard.
    app.update(cx, |app, _| {
        if let Some(s) = app.boxes.session.as_mut() {
            s.selected = None;
        }
    });
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.selected().as_deref(), Some("github"));
    });

    click(cx, "toggle-login-list");
    app.read_with(cx, |app, _| assert!(app.list_hidden));
    assert!(cx.debug_bounds("login-github").is_none());
    click(cx, "toggle-login-list");
    assert!(cx.debug_bounds("login-github").is_some());

    // Switch back before the selection spring settles, then repeat with reduced motion.
    for reduced in [false, true] {
        cx.update(|_, cx| cx.set_reduce_motion(reduced));
        click(cx, "entry-panel-1");
        click(cx, "entry-panel-0");
        app.read_with(cx, |app, _| assert!(app.entry_panel == EntryPanel::Current));
        click(cx, "entry-user-copy");
    }
    cx.update(|_, cx| cx.set_reduce_motion(false));
    assert_eq!(
        cx.update(|_, cx| cx
            .read_from_clipboard()
            .and_then(|i| i.text().map(|s| s.to_string())))
            .as_deref(),
        Some("ana")
    );
    app.read_with(cx, |app, _| assert!(app.copied.is_some()));

    // The URL rule opens a real dropdown and picks the rule.
    click(cx, "entry-rule");
    app.read_with(cx, |app, _| assert!(app.dropdown.is_some()));
    click(cx, "dropdown-item-1");
    app.read_with(cx, |app, _| {
        assert!(app.dropdown.is_none());
        let login = app
            .boxes
            .session
            .as_ref()
            .unwrap()
            .vault
            .logins
            .iter()
            .find(|l| l.id == "github")
            .unwrap();
        assert_eq!(login.url_match, pandora_core::vault::matching::Rule::Host);
    });

    // Right click opens the row menu; Share targets that record without a selection change.
    let center = cx.debug_bounds("login-github").unwrap().center();
    cx.simulate_mouse_move(center, None, Modifiers::default());
    cx.simulate_mouse_down(center, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(center, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| assert!(app.row_menu.is_some()));
    click(cx, "row-menu-share");
    app.read_with(cx, |app, _| {
        assert!(app.show_share);
        assert_eq!(app.share_target.as_deref(), Some("github"));
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(!app.show_share);
        assert!(app.share_target.is_none());
    });
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(
        cx.update(|_, cx| cx
            .read_from_clipboard()
            .and_then(|i| i.text().as_deref().map(str::to_owned))),
        Some("hunter2-hunter2".to_owned())
    );
    app.read_with(cx, |app, _| assert!(app.clip.is_some()));

    // Ctrl+K opens the whole-box search with the field focused.
    cx.simulate_keystrokes("ctrl-k");
    app.read_with(cx, |app, _| assert!(app.find.open));
    cx.simulate_input("github");
    cx.run_until_parked();
    frame(cx);
    for _ in 0..200 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| !app.find.rows.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frame(cx);
    app.read_with(cx, |app, _| assert!(app.find.query.contains("github")));
    click(cx, "find-copy-0");
    app.read_with(cx, |app, _| {
        assert!(app.find.open);
        assert!(matches!(
            app.copied,
            Some((_, pandora::entries::app::Secret::Password, _))
        ));
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert!(!app.find.open));

    // Ctrl+N creates a login in the passwords pane.
    let before = app.read_with(cx, |app, _| {
        app.boxes.session.as_ref().unwrap().vault.logins.len()
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.boxes.session.as_ref().unwrap().vault.logins.len(),
            before + 1
        );
    });

    // Clearing secret fields also restores masking after a reveal.
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            let field = app.fields["entry_password"].clone();
            field.update(cx, |state, cx| state.set_masked(false, window, cx));
            assert!(!field.read(cx).presentation().is_masked());
            app.clear_secret_fields(window, cx);
            assert!(field.read(cx).presentation().is_masked());
        });
    });

    // Locking flushes, drops the vault and returns to the source list.
    cx.simulate_keystrokes("ctrl-l");
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert!(app.boxes.session.is_none());
        assert_eq!(app.screen, Screen::Sources);
        assert!(app.clip.is_none());
    });
    let _ = app;
}

fn cordial_box() -> (PathBuf, Vault) {
    let dir = home();
    let path = dir.join("more.pandora");
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Trabajo", "master-pass-123", None).unwrap();
    let mut folder = pandora_core::vault::model::Folder::new("DOCS", None, 1);
    folder.id = "docs".into();
    vault.folders.push(folder);
    let mut parent = pandora_core::vault::model::Folder::new("Archive", None, 1);
    parent.id = "archive".into();
    vault.folders.push(parent);
    vault.folders.push(pandora_core::vault::model::Folder::new(
        "2025",
        Some("archive".into()),
        1,
    ));
    let mut note = Note::new(1);
    note.id = "note1".to_owned();
    note.name = "Nota".to_owned();
    note.body = Zeroizing::new((1..=40).map(|i| format!("line {i} contenido\n")).collect());
    vault.drive.push(Entry::Note(note));
    let mut file = FileEntry::new("notes.txt".to_owned(), b"plain preview body".to_vec(), 1);
    file.id = "file1".to_owned();
    vault.drive.push(Entry::File(file));
    let mut otp = Otp::new(1);
    otp.id = "otp1".to_owned();
    otp.name = "GitHub".to_owned();
    otp.secret = Zeroizing::new("JBSWY3DPEHPK3PXP".to_owned());
    vault.otps.push(otp);
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    (path, vault)
}

#[gpui::test]
fn drive_codes_generator_and_general_settings(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);
    let (path, vault) = cordial_box();
    let note_body = match vault.drive.iter().find(|e| e.id() == "note1") {
        Some(Entry::Note(note)) => note.body.to_string(),
        _ => panic!("note fixture"),
    };
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| app.enter(creds, vault, path, cx));
    cx.run_until_parked();
    frame(cx);

    click(cx, "tab-Files");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Drive)
    });
    click(cx, "fold-archive");
    app.read_with(cx, |app, _| {
        let session = app.boxes.session.as_ref().unwrap();
        let tree = session.drive_tree.as_ref().unwrap();
        assert_eq!(tree.rows.len(), 2);
        assert_eq!(tree.rows[1].count, 1);
        assert!(session.folder.is_none());
    });
    click(cx, "fold-archive");
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.boxes
                .session
                .as_ref()
                .unwrap()
                .drive_tree
                .as_ref()
                .unwrap()
                .rows
                .len(),
            3
        )
    });
    let folder = cx.debug_bounds("drive-card-docs").unwrap();
    assert!(folder.left() < cx.debug_bounds("drive-card-note1").unwrap().left());
    cx.simulate_mouse_down(folder.center(), MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(folder.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
    assert!(cx.debug_bounds("row-menu-note-here").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(cx);
    let root = cx.debug_bounds("crumb-root").unwrap();
    let area = cx.debug_bounds("drive-area").unwrap();
    click(cx, "drive-card-docs");
    assert!(cx.debug_bounds("drive-card-note1").is_none());
    assert_eq!(cx.debug_bounds("crumb-root").unwrap().top(), root.top());
    assert_eq!(cx.debug_bounds("drive-area").unwrap().top(), area.top());
    let space = cx.debug_bounds("drive-area").unwrap().center();
    cx.simulate_mouse_down(space, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(space, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
    assert!(cx.debug_bounds("row-menu-new-folder").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(cx);
    click(cx, "crumb-root");
    click(cx, "drive-card-note1");
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.boxes.session.as_ref().unwrap().editing_entry.as_deref(),
            Some("note1")
        );
    });
    app.read_with(cx, |app, cx| {
        assert_eq!(app.area_value("drive_body", cx), ui::obscure(&note_body));
        assert_eq!(app.areas["drive_body"].read(cx).scroll_offset().y, px(0.));
    });
    cx.update(|window, cx| {
        app.update(cx, |app, cx| app.toggle_notes("note1", window, cx));
    });
    frame(cx);
    app.read_with(cx, |app, cx| {
        assert_eq!(app.area_value("drive_body", cx), note_body);
        assert_eq!(app.areas["drive_body"].read(cx).scroll_offset().y, px(0.));
    });
    cx.update(|window, cx| {
        app.update(cx, |app, cx| app.toggle_notes("note1", window, cx));
    });
    frame(cx);
    app.read_with(cx, |app, cx| {
        assert_eq!(app.area_value("drive_body", cx), ui::obscure(&note_body));
        assert_eq!(app.areas["drive_body"].read(cx).scroll_offset().y, px(0.));
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(app.boxes.session.as_ref().unwrap().editing_entry.is_none());
    });

    // Drive search matches note bodies, not only names.
    app.update(cx, |app, cx| {
        app.boxes.session.as_mut().unwrap().search = "contenido".to_owned();
        cx.notify();
    });
    frame(cx);
    assert!(cx.debug_bounds("drive-card-note1").is_some());
    app.update(cx, |app, cx| {
        app.boxes.session.as_mut().unwrap().search = "no-such-text".to_owned();
        cx.notify();
    });
    frame(cx);
    assert!(cx.debug_bounds("drive-card-note1").is_none());
    app.update(cx, |app, cx| {
        app.boxes.session.as_mut().unwrap().search.clear();
        cx.notify();
    });
    frame(cx);

    // Selecting a text file loads an inline preview off the UI thread.
    click(cx, "drive-card-file1");
    for _ in 0..200 {
        app.update(cx, |app, cx| app.tick(cx));
        if app.read_with(cx, |app, _| app.previews.contains_key("file1")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    app.read_with(cx, |app, _| {
        use pandora::drive::domain::Preview;
        match app.previews.get("file1").map(|c| &c.data) {
            Some(Preview::Text { body, .. }) => assert_eq!(body, "plain preview body"),
            _ => panic!("text preview was not loaded"),
        }
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    click(cx, "tab-Codes");
    click(cx, "code-number-otp1");
    app.read_with(cx, |app, _| {
        assert!(
            app.boxes.session.as_ref().unwrap().selected.is_none(),
            "clicking the code number copies without opening its editor"
        );
    });
    let copied_number = cx.update(|_, cx| {
        cx.read_from_clipboard()
            .and_then(|i| i.text().as_deref().map(str::to_owned))
    });
    assert!(
        copied_number
            .is_some_and(|text| text.len() == 6 && text.chars().all(|c| c.is_ascii_digit())),
        "clicking the code number copies the code"
    );
    app.update(cx, |app, cx| app.take_back_clip(cx));
    click(cx, "otp-otp1");
    cx.simulate_keystrokes("ctrl-c");
    let copied = cx.update(|_, cx| {
        cx.read_from_clipboard()
            .and_then(|i| i.text().as_deref().map(str::to_owned))
    });
    assert!(copied.is_some_and(|text| text.len() == 6 && text.chars().all(|c| c.is_ascii_digit())));
    app.update(cx, |app, cx| app.take_back_clip(cx));
    let cleared = cx.update(|_, cx| {
        cx.read_from_clipboard()
            .and_then(|i| i.text().as_deref().map(str::to_owned))
    });
    assert!(
        cleared.is_none_or(|t| t.is_empty()),
        "the clipboard countdown wipes its own secret"
    );

    // Ctrl+3 opens the standalone generator and Ctrl+C copies its result.
    cx.simulate_keystrokes("ctrl-3");
    cx.run_until_parked();
    frame(cx);
    let opened = app.read_with(cx, |app, _| {
        assert_eq!(app.screen, Screen::Generate);
        app.generator.out.to_string()
    });
    assert!(
        cx.debug_bounds("bar-add-box").is_some(),
        "the vault stays in the bar on the generator page"
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-3");
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert_eq!(app.screen, Screen::Generate);
        assert_eq!(
            app.generator.out.as_str(),
            opened,
            "reopening the generator keeps its password"
        );
    });
    let bounds = cx.debug_bounds("gen-len-slider").expect("length slider");
    let pos = point(bounds.right() - px(6.0), bounds.center().y);
    let before_len = app.read_with(cx, |app, _| app.generator.recipe.len);
    cx.simulate_mouse_move(pos, None, Modifiers::default());
    cx.simulate_mouse_down(pos, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(pos, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(
            app.generator.recipe.len > before_len,
            "dragging/clicking the slider raises the length"
        );
    });
    cx.simulate_keystrokes("ctrl-c");
    let generated = cx
        .update(|_, cx| {
            cx.read_from_clipboard()
                .and_then(|i| i.text().as_deref().map(str::to_owned))
        })
        .unwrap_or_default();
    app.read_with(cx, |app, _| {
        assert_eq!(generated, app.generator.out.to_string())
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| assert_eq!(app.screen, Screen::Main));

    // General settings switches the scheme and language from the bar.
    click(cx, "bar-settings");
    app.read_with(cx, |app, _| assert!(app.prefs_open));
    click(cx, "scheme-Light");
    app.read_with(cx, |app, _| {
        assert_eq!(app.prefs.theme, theme::Scheme::Light)
    });
    click(cx, "lang-Español");
    app.read_with(cx, |app, cx| {
        assert_eq!(app.prefs.lang, pandora_core::shared::i18n::Lang::Es);
        assert_eq!(
            app.fields["welcome_name"]
                .read(cx)
                .presentation()
                .placeholder()
                .as_ref(),
            "Nombre de la caja"
        );
    });
    cx.simulate_keystrokes("escape");
    app.read_with(cx, |app, _| assert!(!app.prefs_open));
    app.update(cx, |app, cx| {
        app.set_lang(pandora_core::shared::i18n::Lang::En, cx);
        app.set_scheme(theme::Scheme::Dark, cx);
    });
}

#[gpui::test]
fn custom_fields_folder_sync_and_ssh_agent(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let path = dir.join("sync-agent.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Sync", "master-pass-123", None).unwrap();
    let mut login = Login::new(1);
    login.id = "github".to_owned();
    login.name = "GitHub".to_owned();
    login.password = Zeroizing::new("hunter2-hunter2".to_owned());
    vault.logins.push(login);
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    let box_creds = creds.clone();
    app.update(cx, |app, cx| app.enter(creds, vault, path.clone(), cx));
    cx.run_until_parked();
    frame(cx);

    // Custom fields: add one, edit label and value through the real inputs.
    click(cx, "login-github");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.selected().as_deref(), Some("github"));
    });
    app.update(cx, |app, cx| {
        app.entry_panel = EntryPanel::Fields;
        cx.notify();
    });
    frame(cx);
    click(cx, "entry-field-add");
    frame(cx);
    let (label_entity, value_entity) = app.read_with(cx, |app, _| {
        (
            app.custom_fields
                .get("github:0:l")
                .cloned()
                .expect("label input"),
            app.custom_fields
                .get("github:0:v")
                .cloned()
                .expect("value input"),
        )
    });
    cx.update(|window, cx| {
        label_entity.update(cx, |state, cx| {
            state.focus_handle(cx).focus(window, cx);
        });
    });
    cx.simulate_input("API key");
    cx.run_until_parked();
    cx.update(|window, cx| {
        value_entity.update(cx, |state, cx| {
            state.focus_handle(cx).focus(window, cx);
        });
    });
    cx.simulate_input("token-value");
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        let login = app
            .boxes
            .session
            .as_ref()
            .unwrap()
            .vault
            .logins
            .iter()
            .find(|l| l.id == "github")
            .unwrap();
        assert_eq!(login.fields.len(), 1);
        assert_eq!(login.fields[0].label, "FieldAPI key");
        assert_eq!(login.fields[0].value.as_str(), "token-value");
    });

    // Folder mirror: writes, then merges edits made on both sides.
    let mirror = dir.join("mirror");
    let _ = std::fs::remove_dir_all(&mirror);
    std::fs::create_dir_all(&mirror).unwrap();
    app.update(cx, |app, cx| app.set_mirror_folder(mirror.clone(), cx));
    wait_sync(cx, &app);
    assert!(mirror.join("vault.pandora").is_file());
    app.read_with(cx, |app, _| {
        let remote = app.boxes.session.as_ref().unwrap().remote.clone().unwrap();
        assert!(remote.stamp > 0);
        assert!(!remote.digest.is_empty());
    });

    let mut other =
        pandora_core::vault::store::load(&mirror.join("vault.pandora"), &box_creds).unwrap();
    let mut remote_login = Login::new(2);
    remote_login.id = "remote".to_owned();
    remote_login.name = "Remote".to_owned();
    remote_login.password = Zeroizing::new("remote-pass-123".to_owned());
    other.logins.push(remote_login);
    std::thread::sleep(std::time::Duration::from_millis(20));
    pandora_core::vault::store::save(&mirror.join("vault.pandora"), &mut other, &box_creds)
        .unwrap();

    app.update(cx, |app, _cx| {
        let s = app.boxes.session.as_mut().unwrap();
        let mut local = Login::new(3);
        local.id = "local".to_owned();
        local.name = "Local".to_owned();
        local.password = Zeroizing::new("local-pass-123".to_owned());
        s.vault.logins.push(local);
        s.mark_dirty();
    });
    app.update(cx, |app, cx| app.sync_folder(cx));
    wait_sync(cx, &app);
    let local_ids: Vec<String> = app.read_with(cx, |app, _| {
        app.boxes
            .session
            .as_ref()
            .unwrap()
            .vault
            .logins
            .iter()
            .map(|l| l.id.clone())
            .collect()
    });
    assert!(local_ids.contains(&"remote".to_owned()));
    assert!(local_ids.contains(&"local".to_owned()));
    let merged =
        pandora_core::vault::store::load(&mirror.join("vault.pandora"), &box_creds).unwrap();
    let remote_ids: Vec<String> = merged.logins.iter().map(|l| l.id.clone()).collect();
    assert!(remote_ids.contains(&"remote".to_owned()));
    assert!(remote_ids.contains(&"local".to_owned()));

    // SSH agent: add a key, serve it on the socket, and stop when switched off.
    app.update(cx, |app, cx| {
        app.add_ssh_key(cx);
        app.toggle_ssh_agent(cx);
    });
    let key_id = app.read_with(cx, |app, _| {
        let s = app.boxes.session.as_ref().unwrap();
        assert_eq!(s.vault.ssh_keys.len(), 1);
        s.vault.ssh_keys[0].id.clone()
    });
    app.update(cx, |app, cx| app.toggle_ssh_allowed(&key_id, cx));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.edit_ssh_key(&key_id, window, cx);
            app.set_field("ssh_key_name", "Laptop", window, cx);
            app.set_field("ssh_key_comment", "ana@laptop", window, cx);
            app.save_ssh_key(&key_id, cx);
        });
    });
    app.read_with(cx, |app, _| {
        let s = app.boxes.session.as_ref().unwrap();
        let key = s.vault.ssh_keys.iter().find(|k| k.id == key_id).unwrap();
        assert_eq!(key.name, "Laptop");
        assert_eq!(key.comment, "ana@laptop");
        assert!(app.ssh_editing.is_none());
    });
    app.update(cx, |app, cx| {
        app.tick(cx);
    });
    let socket = pandora_core::agent_core::socket_path(
        app.read_with(cx, |app, _| app.prefs.ssh_socket.clone())
            .as_str(),
    );
    app.read_with(cx, |app, _| assert!(app.agent.running()));
    assert!(socket.exists());
    app.update(cx, |app, cx| app.toggle_ssh_agent(cx));
    app.update(cx, |app, cx| {
        app.tick(cx);
        cx.notify();
    });
    app.read_with(cx, |app, _| assert!(!app.agent.running()));
    assert!(!socket.exists());
}

fn wait_sync(cx: &mut VisualTestContext, app: &gpui::Entity<App>) {
    for _ in 0..400 {
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.tick(cx));
        });
        if app.read_with(cx, |app, _| !app.github_busy) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("sync did not finish");
}

fn bridge_send(
    socket: &std::path::Path,
    body: serde_json::Value,
) -> std::sync::mpsc::Receiver<Result<pandora_core::bridge::protocol::Response, String>> {
    let socket = socket.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<pandora_core::bridge::protocol::Response, String> {
            let mut stream =
                pandora_core::bridge::socket::connect_at(&socket).map_err(|e| e.to_string())?;
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
            pandora_core::bridge::protocol::write(&mut stream, &bytes)
                .map_err(|e| e.to_string())?;
            let Some(reply) =
                pandora_core::bridge::protocol::read(&mut stream).map_err(|e| e.to_string())?
            else {
                return Err("bridge closed without an answer".to_owned());
            };
            serde_json::from_slice::<pandora_core::bridge::protocol::Response>(&reply)
                .map_err(|e| e.to_string())
        })();
        let _ = tx.send(result);
    });
    rx
}

fn wait_reply(
    cx: &mut VisualTestContext,
    app: &gpui::Entity<App>,
    rx: &std::sync::mpsc::Receiver<Result<pandora_core::bridge::protocol::Response, String>>,
) -> pandora_core::bridge::protocol::Response {
    for _ in 0..500 {
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.tick(cx));
        });
        match rx.try_recv() {
            Ok(result) => return result.expect("a bridge answer"),
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => panic!("bridge client died"),
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("bridge did not answer");
}

fn wait_prompt(cx: &mut VisualTestContext, app: &gpui::Entity<App>) {
    for _ in 0..500 {
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.tick(cx));
        });
        if app.read_with(cx, |app, _| app.bridge.asking().is_some()) {
            frame(cx);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the browser prompt never appeared");
}

#[gpui::test]
fn browser_bridge_listener_prompt_and_writes(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    let socket = dir.join("gpui-bridge.sock");
    let _ = std::fs::remove_file(&socket);
    // SAFETY: tests in this binary are serialized by SERIAL and this is the only
    // environment mutation in the suite.
    unsafe {
        std::env::set_var("PANDORA_BRIDGE_SOCKET", &socket);
    }
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let path = dir.join("bridge-box.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Bridge", "master-pass-123", None).unwrap();
    let mut login = Login::new(1);
    login.id = "mail".to_owned();
    login.name = "Mail".to_owned();
    login.username = "ana".to_owned();
    login.password = Zeroizing::new("hunter2-hunter2".to_owned());
    login.url = "https://mail.example".to_owned();
    vault.logins.push(login);
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    let box_creds = creds.clone();
    app.update(cx, |app, cx| app.enter(creds, vault, path.clone(), cx));
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert!(app.bridge.listening);
        assert!(socket.exists());
    });

    let browser = "chrome-extension://faked/";
    let rx = bridge_send(
        &socket,
        serde_json::json!({ "_id": 1, "caller": browser, "type": "status" }),
    );
    wait_prompt(cx, &app);
    app.read_with(cx, |app, _| {
        assert_eq!(app.bridge.asking(), Some(browser));
        assert!(!app.prefs.browsers.contains(&browser.to_owned()));
    });
    click(cx, "bridge-allow");
    match wait_reply(cx, &app, &rx) {
        pandora_core::bridge::protocol::Response::Status {
            unlocked,
            name,
            count,
            ..
        } => {
            assert!(unlocked);
            assert_eq!(name.as_deref(), Some("Bridge"));
            assert_eq!(count, 1);
        }
        other => panic!("unexpected status answer: {other:?}"),
    }
    app.read_with(cx, |app, _| {
        assert!(app.prefs.browsers.contains(&browser.to_owned()));
    });

    let rx = bridge_send(
        &socket,
        serde_json::json!({ "_id": 2, "caller": browser, "type": "entries" }),
    );
    match wait_reply(cx, &app, &rx) {
        pandora_core::bridge::protocol::Response::Entries { entries } => {
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].name, "Mail");
            assert_eq!(entries[0].box_name.as_deref(), Some("Bridge"));
        }
        other => panic!("unexpected entries answer: {other:?}"),
    }

    let rx = bridge_send(
        &socket,
        serde_json::json!({
            "_id": 3,
            "caller": browser,
            "type": "create",
            "name": "Bank",
            "username": "eve",
            "password": "typed-secret",
            "url": "https://bank.example"
        }),
    );
    match wait_reply(cx, &app, &rx) {
        pandora_core::bridge::protocol::Response::Saved { entry } => {
            assert_eq!(entry.name, "Bank");
        }
        other => panic!("unexpected create answer: {other:?}"),
    }
    app.read_with(cx, |app, _| {
        assert!(
            app.boxes
                .session
                .as_ref()
                .unwrap()
                .vault
                .logins
                .iter()
                .any(|l| l.name == "Bank")
        );
    });
    let saved = pandora_core::vault::store::load(&path, &box_creds).unwrap();
    assert!(saved.logins.iter().any(|l| l.name == "Bank"));

    let rx = bridge_send(
        &socket,
        serde_json::json!({ "_id": 4, "caller": browser, "type": "generate", "length": 24 }),
    );
    match wait_reply(cx, &app, &rx) {
        pandora_core::bridge::protocol::Response::Generated { password } => {
            assert_eq!(password.chars().count(), 24);
        }
        other => panic!("unexpected generate answer: {other:?}"),
    }

    let other = "moz-extension://other/";
    let rx = bridge_send(
        &socket,
        serde_json::json!({ "_id": 5, "caller": other, "type": "entries" }),
    );
    wait_prompt(cx, &app);
    app.read_with(cx, |app, _| assert_eq!(app.bridge.asking(), Some(other)));
    click(cx, "bridge-deny");
    match wait_reply(cx, &app, &rx) {
        pandora_core::bridge::protocol::Response::Error { message } => {
            assert!(message.contains("refused"));
        }
        other => panic!("unexpected deny answer: {other:?}"),
    }
    app.read_with(cx, |app, _| {
        assert!(!app.prefs.browsers.contains(&other.to_owned()));
    });

    let rx = bridge_send(
        &socket,
        serde_json::json!({ "_id": 6, "caller": browser, "type": "lock" }),
    );
    assert!(matches!(
        wait_reply(cx, &app, &rx),
        pandora_core::bridge::protocol::Response::Ok
    ));
    app.read_with(cx, |app, _| {
        assert!(app.boxes.session.is_none());
        assert_eq!(app.screen, Screen::Sources);
    });
}

#[gpui::test]
fn large_lists_are_virtualized_and_refiltered(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let path = dir.join("large.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Large", "master-pass-123", None).unwrap();
    for index in 0..240 {
        let mut login = Login::new(1);
        login.id = format!("row-{index:03}");
        login.name = format!("Entry {index:03}");
        login.username = format!("user{index}");
        login.password = Zeroizing::new("hunter2-hunter2".to_owned());
        vault.logins.push(login);
        let mut note = pandora_core::vault::model::Note::new(1);
        note.id = format!("card-{index:03}");
        note.name = format!("Card {index:03}");
        vault.drive.push(Entry::Note(note));
    }
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    app.update(cx, |app, cx| app.enter(creds, vault, path, cx));
    cx.run_until_parked();
    draw(cx);
    let initial = cx.debug_bounds("login-row-000").expect("first frame");
    let rail = cx
        .debug_bounds("entries-side-scrollbar")
        .expect("visible on the first frame");
    assert_eq!(
        rail.left() - initial.right(),
        px(8.0),
        "gap between row and scrollbar"
    );
    frame(cx);

    assert!(
        cx.debug_bounds("login-row-000").is_some(),
        "the first row is painted"
    );
    assert!(
        cx.debug_bounds("login-row-239").is_none(),
        "far rows wait outside the virtual window"
    );

    app.update(cx, |app, cx| {
        if let Some(s) = app.boxes.session.as_mut() {
            s.search = "Entry 239".to_owned();
        }
        cx.notify();
    });
    frame(cx);
    assert!(cx.debug_bounds("entries-side-scrollbar").is_none());
    assert_eq!(
        cx.debug_bounds("login-row-239"),
        Some(initial),
        "filtering away the scrollbar must not shift or resize the first row"
    );
    assert!(
        cx.debug_bounds("login-row-239").is_some(),
        "the filtered match is painted"
    );
    assert!(
        cx.debug_bounds("login-row-000").is_none(),
        "filtered-out rows are gone"
    );

    app.update(cx, |app, cx| {
        if let Some(s) = app.boxes.session.as_mut() {
            s.tab = Tab::Drive;
            s.search.clear();
        }
        cx.notify();
    });
    frame(cx);
    assert!(
        cx.debug_bounds("drive-card-card-000").is_some(),
        "the first card is painted"
    );
    assert!(
        cx.debug_bounds("drive-card-card-239").is_none(),
        "far cards wait outside the virtual grid window"
    );
}

#[gpui::test]
fn unfocused_window_shows_only_the_curtain(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    frame(cx);
    app.update(cx, |app, _| app.prefs.hide_unfocused = true);
    assert!(
        app.read_with(cx, |app, _| app.curtain.seen_active()),
        "test window starts focused"
    );
    cx.deactivate_window();
    cx.run_until_parked();
    frame(cx);
    let paper: gpui::Background = theme::palette().paper.into();
    let quads = cx.update(|window, _| {
        let scale = window.scale_factor();
        let viewport = window.viewport_size();
        let width = viewport.width.as_f32() * scale;
        let height = viewport.height.as_f32() * scale;
        let quads = window.painted_quads();
        let cover = quads
            .iter()
            .find(|quad| {
                quad.background == paper
                    && quad.bounds.origin.x.as_f32().abs() < 1.0
                    && quad.bounds.origin.y.as_f32().abs() < 1.0
                    && (quad.bounds.size.width.as_f32() - width).abs() < 1.0
                    && (quad.bounds.size.height.as_f32() - height).abs() < 1.0
            })
            .copied()
            .expect("the curtain covers the whole window");
        let centre = (width / 2.0, height / 2.0);
        let radius = 60.0 * scale;
        quads
            .iter()
            .filter(|quad| {
                if quad.order <= cover.order {
                    return false;
                }
                let x = quad.bounds.origin.x.as_f32() + quad.bounds.size.width.as_f32() / 2.0;
                let y = quad.bounds.origin.y.as_f32() + quad.bounds.size.height.as_f32() / 2.0;
                (x - centre.0).abs() > radius || (y - centre.1).abs() > radius
            })
            .count()
    });
    assert_eq!(
        quads, 0,
        "the curtain paints on top of the window chrome and content"
    );
}

#[gpui::test]
fn back_arrow_walks_panes(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let (path, vault) = box_with_login();
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| app.enter(creds, vault, path, cx));
    cx.run_until_parked();
    frame(cx);

    click(cx, "tab-Files");
    click(cx, "tab-Codes");
    click(cx, "bar-back");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Drive);
    });
    click(cx, "bar-back");
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().tab, Tab::Passwords);
    });
    click(cx, "bar-back");
    app.read_with(cx, |app, _| {
        assert_eq!(app.screen, Screen::Sources);
        assert!(app.history.is_empty());
    });
}

#[gpui::test]
fn generated_password_is_selectable_with_the_mouse(cx: &mut TestAppContext) {
    use gpui::AppContext as _;
    use gpui_kit::base::{Root, TextSelection};
    use std::cell::RefCell;
    use std::rc::Rc;

    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let slot = Rc::new(RefCell::new(None));
    let capture = slot.clone();
    let (_root, cx) = cx.add_window_view(move |window, cx| {
        let app = cx.new(|cx| App::boot(window, cx));
        *capture.borrow_mut() = Some(app.clone());
        Root::new(app, window, cx)
    });
    cx.run_until_parked();
    frame(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    frame(cx);
    let app = slot.borrow().clone().expect("app root");
    app.update(cx, |app, cx| {
        app.screen = Screen::Generate;
        app.forge_password();
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let out = app.read_with(cx, |app, _| app.generator.out.to_string());
    let bounds = cx.debug_bounds("gen-password").expect("password text");
    let start = point(bounds.left() + px(2.0), bounds.center().y);
    let end = point(bounds.right() - px(2.0), bounds.center().y);

    cx.simulate_mouse_move(start, None, Modifiers::default());
    frame(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
    cx.update(|window, cx| {
        assert_eq!(TextSelection::selected_text(window, cx).trim(), out);
        TextSelection::clear(window, cx);
    });

    cx.simulate_mouse_move(start, None, Modifiers::default());
    frame(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: start,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: start,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
    frame(cx);
    let word = cx.update(TextSelection::selected_text);
    assert!(!word.is_empty() && out.contains(&word));
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(
        cx.update(|_, cx| cx
            .read_from_clipboard()
            .and_then(|i| i.text().as_deref().map(str::to_owned))),
        Some(word)
    );
}

#[gpui::test]
fn opening_a_recent_box_focuses_the_master_password(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let path = dir.join("focus-unlock.pandora");
    let _ = std::fs::remove_file(&path);
    pandora_core::vault::store::create(&path, "Focus", "master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.recents = vec![pandora::auth::domain::Recent::at(path.clone())];
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);

    let selector: &'static str = Box::leak(format!("recent-{}", path.display()).into_boxed_str());
    click(cx, selector);
    app.read_with(cx, |app, _| assert_eq!(app.screen, Screen::Unlock));

    cx.simulate_input("master-pass-123");
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert_eq!(app.field_value("unlock_password", cx), "master-pass-123");
    });

    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.fields["unlock_path"].update(cx, |state, cx| {
                state.focus_handle(cx).focus(window, cx);
            });
        });
    });
    frame(cx);
    cx.update(|window, cx| {
        app.read_with(cx, |app, cx| {
            assert!(
                app.fields["unlock_path"]
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window),
                "the unlock screen must not take focus back once the user moves on"
            );
        });
    });
}

#[gpui::test]
fn disk_conflict_requires_a_choice_before_saving(cx: &mut TestAppContext) {
    use pandora_core::vault::store;
    let _guard = SERIAL.lock().unwrap();
    let path = home().join("conflict.pandora");
    let (creds, mut external) = store::create(&path, "Test", "master-pass-123", None).unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    app.update(cx, |app, cx| {
        app.enter(creds.clone(), external.clone(), path.clone(), cx)
    });
    for action in ["conflict-keep", "conflict-overwrite", "conflict-reload"] {
        external.logins.push(Login::new(1));
        store::save(&path, &mut external, &creds).unwrap();
        app.update(cx, |app, cx| {
            app.last_second = 0;
            app.tick(cx);
        });
        for _ in 0..200 {
            app.update(cx, |app, cx| app.tick(cx));
            if app.read_with(cx, |app, _| app.boxes.session.as_ref().unwrap().conflict) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.read_with(cx, |app, _| {
            assert!(
                app.boxes.session.as_ref().unwrap().conflict,
                "an idle external write is seen before any save"
            );
        });
        let before = std::fs::read(&path).unwrap();
        app.update(cx, |app, cx| {
            let s = app.boxes.session.as_mut().unwrap();
            s.vault.logins.push(Login::new(2));
            s.mark_now();
            app.save_all_async(cx);
            let s = app.boxes.session.as_ref().unwrap();
            assert!(s.conflict && s.dirty);
        });
        assert_eq!(std::fs::read(&path).unwrap(), before);
        frame(cx);
        click(cx, action);
        if action == "conflict-reload" {
            click(cx, "confirm-accept");
            for _ in 0..100 {
                app.update(cx, |app, cx| app.tick(cx));
                if app.read_with(cx, |app, _| !app.boxes.session.as_ref().unwrap().conflict) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(std::fs::read(&path).unwrap(), before);
            app.read_with(cx, |app, _| {
                let s = app.boxes.session.as_ref().unwrap();
                assert!(!s.conflict && !s.dirty);
                assert_eq!(s.vault.logins[0].id, external.logins[0].id);
            });
            continue;
        }
        app.update(cx, |app, cx| {
            assert!(!app.boxes.session.as_ref().unwrap().conflict);
            app.save_all_async(cx);
        });
        for _ in 0..200 {
            app.update(cx, |app, cx| app.tick(cx));
            if app.read_with(cx, |app, _| {
                let s = app.boxes.session.as_ref().unwrap();
                !s.dirty && !s.save_pending
            }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.read_with(cx, |app, _| {
            assert!(!app.boxes.session.as_ref().unwrap().dirty);
        });
        assert_ne!(std::fs::read(&path).unwrap(), before);
        app.read_with(cx, |app, _| {
            assert_eq!(
                store::load(&path, &creds).unwrap().logins[0].id,
                app.boxes.session.as_ref().unwrap().vault.logins[0].id
            )
        });
    }
}

#[gpui::test]
fn compact_brand_picker_fills_the_modal(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    cx.simulate_resize(gpui::size(px(400.0), px(800.0)));
    cx.run_until_parked();
    frame(cx);
    let (path, vault) = box_with_login();
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.enter(creds, vault, path, cx);
    });
    cx.run_until_parked();
    frame(cx);
    click(cx, "login-github");
    click(cx, "entry-icon");
    let grid = cx.debug_bounds("brand-grid").expect("brand grid");
    let clear = cx.debug_bounds("brand-clear").expect("clear cell");
    let microsoft = cx.debug_bounds("brand-microsoft").expect("microsoft cell");
    let amazon = cx.debug_bounds("brand-amazon").expect("amazon cell");
    assert!(
        (grid.size.width.as_f32() - 372.0).abs() < 1.5,
        "the grid fills the compact panel: {}",
        grid.size.width.as_f32()
    );
    assert!(
        (clear.top() - microsoft.top()).as_f32().abs() < 0.5,
        "the first row takes as many cells as fit"
    );
    assert!(
        (microsoft.right() - grid.right()).as_f32().abs() < 1.5,
        "a full row ends flush with the grid: {microsoft:?} {grid:?}"
    );
    assert!(
        amazon.top() > clear.top(),
        "the next cell wraps to a new row"
    );
}

#[gpui::test]
fn entry_modal_close_aligns_with_its_trailing_icons(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    cx.simulate_resize(gpui::size(px(1000.0), px(700.0)));
    cx.run_until_parked();
    frame(cx);
    let (path, mut vault) = box_with_login();
    let mut otp = Otp::new(1);
    otp.id = "otp1".to_owned();
    otp.name = "GitHub 2FA".to_owned();
    otp.secret = Zeroizing::new("JBSWY3DPEHPK3PXP".to_owned());
    vault.otps.push(otp);
    let mut folder = pandora_core::vault::model::Folder::new("Docs", None, 1);
    folder.id = "docs".to_owned();
    vault.folders.push(folder);
    let mut note = Note::new(1);
    note.id = "note1".to_owned();
    note.name = "Nota".to_owned();
    note.body = Zeroizing::new("hola".to_owned());
    vault.drive.push(Entry::Note(note));
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.enter(creds, vault, path, cx);
        let s = app.boxes.session.as_mut().unwrap();
        s.view = pandora::entries::domain::View::Folders;
        s.selected = Some("github".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let panel = cx.debug_bounds("entry-modal-panel").expect("entry modal");
    let close = cx.debug_bounds("entry-close").expect("entry close");
    let copy = cx.debug_bounds("entry-user-copy").expect("copy username");
    let icon = cx.debug_bounds("entry-icon").expect("entry icon");
    assert!(
        ((close.right() - copy.right()).as_f32() - 3.0).abs() < 0.5,
        "the cross's strokes line up with the content edge: {close:?} vs {copy:?}"
    );
    assert!(
        (icon.size.width.as_f32() - icon.size.height.as_f32()).abs() < 0.5,
        "the entry icon box stays square: {icon:?}"
    );
    assert!(
        (panel.right() - close.right()).as_f32() <= 20.0,
        "the cross sits at the panel's right padding: {panel:?} {close:?}"
    );

    let mut offsets = Vec::new();
    let delete = cx.debug_bounds("entry-delete").expect("entry delete");
    offsets.push(("entry", (panel.right() - delete.right()).as_f32()));

    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.selected = None;
        s.editing_folder = Some("docs".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let panel = cx.debug_bounds("edit-folder-panel").expect("folder modal");
    let delete = cx.debug_bounds("folder-delete").expect("folder delete");
    offsets.push(("folder", (panel.right() - delete.right()).as_f32()));

    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.editing_folder = None;
        s.tab = Tab::Codes;
        s.selected = Some("otp1".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let panel = cx.debug_bounds("otp-modal-panel").expect("code modal");
    let delete = cx.debug_bounds("otp-delete").expect("code delete");
    offsets.push(("code", (panel.right() - delete.right()).as_f32()));
    let copy = cx.debug_bounds("otp-copy").expect("code copy");
    let secret_copy = cx.debug_bounds("otp-copy-secret").expect("secret copy");
    let close = cx.debug_bounds("otp-close").expect("code close");
    assert!(
        (copy.right() - delete.right()).as_f32().abs() < 0.5
            && (secret_copy.right() - delete.right()).as_f32().abs() < 0.5,
        "the code's copy and delete icons share their trailing edge: {copy:?} {secret_copy:?} {delete:?}"
    );
    assert!(
        ((close.right() - copy.right()).as_f32() - 3.0).abs() < 0.5,
        "the code modal's cross lines up with its trailing icons: {close:?} {copy:?}"
    );

    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.selected = None;
        s.tab = Tab::Drive;
        s.editing_entry = Some("note1".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let panel = cx.debug_bounds("drive-editor-panel").expect("note modal");
    let delete = cx.debug_bounds("drive-delete").expect("note delete");
    offsets.push(("note", (panel.right() - delete.right()).as_f32()));
    let close = cx.debug_bounds("drive-close").expect("note close");
    assert!(
        ((close.right() - delete.right()).as_f32() - 2.0).abs() < 0.5,
        "the note header's icons line up with the delete icon's strokes: {close:?} {delete:?}"
    );

    let (_, first) = offsets[0];
    for (name, offset) in &offsets {
        assert!(
            (offset - first).abs() < 0.5,
            "the delete icon sits in the same trailing corner in every editor: {offsets:?} ({name} differs)"
        );
    }

    cx.simulate_resize(gpui::size(px(400.0), px(800.0)));
    cx.run_until_parked();
    frame(cx);
    let check = |cx: &mut VisualTestContext, label: &str, icons: &[&'static str]| {
        let edge = cx.update(|window, _| window.viewport_size().width) - px(14.0);
        for selector in icons {
            let bounds = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("{label}: {selector} was not painted"));
            assert!(
                (bounds.right() - edge).as_f32().abs() < 0.5,
                "{label}: {selector} sits flush with the compact trailing edge: {bounds:?} vs {edge:?}"
            );
        }
    };
    check(cx, "note", &["drive-delete", "drive-close"]);
    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.editing_entry = None;
        s.selected = Some("otp1".to_owned());
        s.tab = Tab::Codes;
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    check(
        cx,
        "code",
        &["otp-delete", "otp-copy", "otp-copy-secret", "otp-close"],
    );
    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.selected = None;
        s.editing_folder = Some("docs".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    check(cx, "folder", &["folder-delete"]);
    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.editing_folder = None;
        s.tab = Tab::Passwords;
        s.view = pandora::entries::domain::View::Folders;
        s.selected = Some("github".to_owned());
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    check(cx, "entry", &["entry-delete", "entry-user-copy"]);
}

#[gpui::test]
fn cold_notes_load_and_search_off_the_ui_thread(cx: &mut TestAppContext) {
    use pandora_core::vault::store;
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let path = dir.join("cold-notes.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, mut vault) = store::create(&path, "Cold", "master-pass-123", None).unwrap();
    let mut note = Note::new(1);
    note.id = "cold-note".to_owned();
    note.name = "Journal".to_owned();
    note.body = Zeroizing::new("needle in the note body".to_owned());
    vault.drive.push(Entry::Note(note));
    let mut second = Note::new(1);
    second.id = "find-note".to_owned();
    second.name = "Hidden".to_owned();
    second.body = Zeroizing::new("find-secret-body".to_owned());
    vault.drive.push(Entry::Note(second));
    store::save(&path, &mut vault, &creds).unwrap();
    let loaded = store::load(&path, &creds).unwrap();
    assert!(
        loaded.drive.iter().all(
            |entry| matches!(entry, Entry::Note(note) if !note.loaded && note.record.is_some())
        ),
        "a box read back from disk keeps its note bodies encrypted"
    );
    app.update(cx, |app, cx| app.enter(creds, loaded, path, cx));
    cx.run_until_parked();
    frame(cx);

    click(cx, "tab-Files");
    app.update(cx, |app, cx| {
        app.status = None;
        app.boxes.session.as_mut().unwrap().search = "needle".to_owned();
        cx.notify();
    });
    frame(cx);
    app.read_with(cx, |app, _| {
        assert!(
            app.drive_search_rx.is_some(),
            "note search runs in the background"
        );
        assert_eq!(app.loading_label().as_deref(), Some("Searching notes…"));
    });
    assert!(
        cx.debug_bounds("app-loading").is_some(),
        "searching note text shows a loading indicator"
    );
    for _ in 0..200 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.drive_search_rx.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frame(cx);
    assert!(cx.debug_bounds("drive-card-cold-note").is_some());
    let cached_note = app.read_with(cx, |app, _| {
        app.boxes
            .session
            .as_ref()
            .unwrap()
            .note_cache
            .contains_key("cold-note")
    });
    assert!(
        cached_note,
        "the background search caches the decrypted body"
    );

    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        s.search.clear();
        s.folder = None;
        cx.notify();
    });
    frame(cx);
    click(cx, "drive-card-cold-note");
    app.read_with(cx, |app, _| {
        assert!(
            app.note_rx.is_some(),
            "opening a cold note loads it in the background"
        );
        assert_eq!(app.loading_label().as_deref(), Some("Reading the note…"));
    });
    for _ in 0..200 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.note_rx.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.read_with(cx, |app, _| {
        let s = app.boxes.session.as_ref().unwrap();
        let note = s
            .vault
            .drive
            .iter()
            .find_map(|entry| match entry {
                Entry::Note(note) if note.id == "cold-note" => Some(note),
                _ => None,
            })
            .unwrap();
        assert!(note.loaded);
        assert_eq!(note.body.as_str(), "needle in the note body");
    });
    frame(cx);
    app.read_with(cx, |app, cx| {
        assert_eq!(
            app.area_value("drive_body", cx),
            ui::obscure("needle in the note body")
        );
    });

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.update(cx, |app, cx| {
        app.find.open = true;
        app.find.query = "find-secret".to_owned();
        app.find.at = 0;
        cx.notify();
    });
    frame(cx);
    app.read_with(cx, |app, _| {
        assert!(
            app.find_rx.is_some(),
            "whole-box search decrypts notes off the UI thread"
        );
    });
    for _ in 0..200 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| {
            app.find_rx.is_none() && !app.find.rows.is_empty()
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frame(cx);
    app.read_with(cx, |app, _| {
        assert_eq!(app.find.rows.len(), 1);
        assert_eq!(app.find.rows[0].name, "Hidden");
    });
    assert!(cx.debug_bounds("find-row-0").is_some());
}

#[gpui::test]
fn password_change_saves_off_the_ui_thread(cx: &mut TestAppContext) {
    use pandora::shell::views::state::OpKind;
    use pandora_core::vault::store;
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);
    let path = dir.join("rotate.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, vault) = store::create(&path, "Rotate", "master-pass-123", None).unwrap();
    app.update(cx, |app, cx| app.enter(creds, vault, path.clone(), cx));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.set_field("change_current", "master-pass-123", window, cx);
            app.set_field("change_new", "new-master-pass-456", window, cx);
            app.set_field("change_confirm", "new-master-pass-456", window, cx);
            app.change_password(cx);
            assert!(matches!(app.op_kind, Some(OpKind::ChangePassword)));
        });
    });
    for _ in 0..1000 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.op_kind.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.read_with(cx, |app, _| {
        assert!(app.op_kind.is_none(), "the password change finished");
        assert_eq!(
            app.status.as_ref().map(|s| s.text.as_str()),
            Some("Password updated")
        );
    });
    assert!(store::open(&path, "new-master-pass-456", None).is_ok());
    assert!(store::open(&path, "master-pass-123", None).is_err());
}

#[gpui::test]
fn access_password_can_be_added_and_revoked(cx: &mut TestAppContext) {
    use pandora::shell::views::state::OpKind;
    use pandora_core::vault::store;
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);
    let path = dir.join("shared.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, vault) = store::create(&path, "Shared", "master-pass-123", None).unwrap();
    app.update(cx, |app, cx| app.enter(creds, vault, path.clone(), cx));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.set_field("access_name", "Ana", window, cx);
            app.set_field("access_password", "second-pass-456", window, cx);
            app.add_access(cx);
            assert!(matches!(app.op_kind, Some(OpKind::AddAccess)));
        });
    });
    for _ in 0..1000 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.op_kind.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.read_with(cx, |app, _| {
        assert!(app.op_kind.is_none(), "adding the password finished");
        let session = app.boxes.session.as_ref().unwrap();
        assert_eq!(
            session
                .creds
                .access()
                .iter()
                .filter(|slot| slot.is_password())
                .count(),
            2
        );
        assert_eq!(session.vault.access.len(), 1);
        assert_eq!(session.vault.access[0].name, "Ana");
    });
    assert!(store::open(&path, "master-pass-123", None).is_ok());
    assert!(store::open(&path, "second-pass-456", None).is_ok());

    let id = app.read_with(cx, |app, _| {
        let session = app.boxes.session.as_ref().unwrap();
        session
            .creds
            .access()
            .iter()
            .find(|slot| slot.is_password() && Some(slot.id.as_str()) != session.creds.active())
            .unwrap()
            .id
            .clone()
    });
    app.update(cx, |app, cx| app.revoke_access(id, cx));
    for _ in 0..1000 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.op_kind.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.read_with(cx, |app, _| {
        assert!(app.op_kind.is_none(), "revoking finished");
        assert!(app.boxes.session.as_ref().unwrap().vault.access.is_empty());
    });
    assert!(store::open(&path, "second-pass-456", None).is_err());
    assert!(store::open(&path, "master-pass-123", None).is_ok());
}

#[gpui::test]
fn closing_saves_async_with_visible_feedback(cx: &mut TestAppContext) {
    use pandora::shell::views::state::ExitAction;
    use pandora_core::vault::store;
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);
    let path = dir.join("closing-async.pandora");
    let _ = std::fs::remove_file(&path);
    let (creds, vault) = store::create(&path, "Closing", "master-pass-123", None).unwrap();
    let box_creds = creds.clone();
    app.update(cx, |app, cx| app.enter(creds, vault, path.clone(), cx));
    cx.run_until_parked();
    frame(cx);
    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().unwrap();
        let mut login = Login::new(1);
        login.id = "saved-on-close".to_owned();
        login.name = "Saved on close".to_owned();
        s.vault.logins.push(login);
        s.mark_now();
        app.request_exit(ExitAction::CloseWindow, cx);
        assert!(app.pending_exit.is_some());
        assert_eq!(app.loading_label().as_deref(), Some("Saving…"));
        assert!(app.exit_ready.is_none());
    });
    for _ in 0..400 {
        app.update(cx, |app, cx| app.tick(cx));
        if app.read_with(cx, |app, _| {
            let session = app.boxes.session.as_ref().unwrap();
            app.pending_exit.is_none()
                && !session.save_pending
                && !session.dirty
                && app.pending_saves == 0
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.update(cx, |app, cx| {
        let session = app.boxes.session.as_ref().unwrap();
        assert!(
            app.pending_exit.is_none() && !session.save_pending && !session.dirty,
            "the save finished asynchronously"
        );
        assert_eq!(app.loading_label(), None);
        app.exit_ready = None;
        app.request_exit(ExitAction::CloseWindow, cx);
        assert_eq!(app.exit_ready, Some(ExitAction::CloseWindow));
        app.exit_ready = None;
        cx.notify();
    });
    let saved = store::load(&path, &box_creds).unwrap();
    assert!(
        saved
            .logins
            .iter()
            .any(|login| login.id == "saved-on-close")
    );
    app.update(cx, |app, cx| app.lock(cx));
}

#[gpui::test]
fn picker_and_share_show_loading_feedback(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let dir = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    frame(cx);

    let (tx, rx) = std::sync::mpsc::channel::<Vec<PathBuf>>();
    app.update(cx, |app, cx| {
        app.pick_rx = Some((pandora::shell::views::state::Pick::BoxFile, rx));
        cx.notify();
    });
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.loading_label().as_deref(),
            Some("Opening file chooser…")
        );
    });
    frame(cx);
    assert!(
        cx.debug_bounds("app-loading").is_some(),
        "an open file chooser shows a loading indicator"
    );
    drop(tx);
    app.update(cx, |app, cx| {
        app.pick_rx = None;
        cx.notify();
    });
    app.read_with(cx, |app, _| {
        assert_eq!(app.loading_label(), None);
    });
    frame(cx);
    assert!(cx.debug_bounds("app-loading").is_none());

    let share = dir.join("plain-share.txt");
    std::fs::write(&share, b"not a share").unwrap();
    app.update(cx, |app, cx| {
        app.reset_share();
        app.load_share_info(share.clone(), cx);
    });
    app.read_with(cx, |app, _| {
        assert!(app.show_share);
        assert!(app.share_info.is_none());
        assert_eq!(app.loading_label().as_deref(), Some("Working…"));
    });
    frame(cx);
    assert!(
        cx.debug_bounds("app-loading").is_some(),
        "reading share metadata shows a loading indicator"
    );
    for _ in 0..200 {
        app.update(cx, |app, cx| {
            app.tick(cx);
            cx.notify();
        });
        if app.read_with(cx, |app, _| app.share_info.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.read_with(cx, |app, _| {
        assert!(matches!(app.share_info, Some(Ok(None))));
        assert_eq!(app.loading_label(), None);
    });
    frame(cx);
}

//! Screen-reader semantics and keyboard reachability over the real GPUI window.

use std::path::PathBuf;

use gpui::{
    KeyUpEvent, Keystroke, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
};
use pandora::boxes::domain::{Confirm, Screen, Tab};
use pandora::shared::theme;
use pandora::shell::views::App;
use pandora_core::vault::model::{Login, Vault};
use serde_json::Value;
use zeroize::Zeroizing;

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("pandora-gpui-a11y-{}", std::process::id()));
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

fn tree(cx: &mut VisualTestContext) -> Value {
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility tree is captured");
    serde_json::from_str(&json).expect("valid accessibility JSON")
}

fn nodes(tree: &Value) -> Vec<&Value> {
    tree["nodes"]
        .as_object()
        .expect("nodes map")
        .values()
        .collect()
}

fn with_role<'a>(tree: &'a Value, role: &str, label: &str) -> Option<&'a Value> {
    nodes(tree)
        .into_iter()
        .map(|node| &node["aria"])
        .find(|aria| aria["role"] == role && aria["label"] == label)
}

fn named(tree: &Value, screen: &str, role: &str, label: &str) -> Value {
    with_role(tree, role, label)
        .unwrap_or_else(|| panic!("{screen}: missing {role} named {label:?}"))
        .clone()
}

fn assert_actionable(tree: &Value, screen: &str, role: &str, label: &str) {
    let node = named(tree, screen, role, label);
    let actions = node["on_action"].as_array().expect("accessibility actions");
    assert!(
        actions.iter().any(|action| action == "Click"),
        "{screen}: {role} {label:?} cannot be clicked by a screen reader"
    );
    assert!(
        actions.iter().any(|action| action == "Focus"),
        "{screen}: {role} {label:?} cannot take keyboard focus"
    );
}

fn assert_named(tree: &Value, screen: &str) {
    for node in nodes(tree) {
        let aria = &node["aria"];
        let role = aria["role"].as_str().unwrap_or("");
        if matches!(
            role,
            "Button"
                | "Tab"
                | "CheckBox"
                | "ComboBox"
                | "MenuItem"
                | "MenuItemRadio"
                | "Link"
                | "Slider"
                | "TextInput"
                | "PasswordInput"
                | "MultilineTextInput"
        ) {
            let label = aria["label"].as_str().unwrap_or("");
            assert!(!label.trim().is_empty(), "{screen}: unnamed {role}: {aria}");
        }
    }
}

fn by_name(name: &str, digital: &str) -> (PathBuf, Vault) {
    let path = home().join(format!("{digital}.pandora"));
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, name, "master-pass-123", None).expect("a box");
    let mut login = Login::new(1);
    login.id = "github".to_owned();
    login.name = "GitHub".to_owned();
    login.username = "ana".to_owned();
    login.password = Zeroizing::new("hunter2-hunter2".to_owned());
    login.url = "https://github.com".to_owned();
    vault.logins.push(login);
    let _ = creds;
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    (path, vault)
}

#[gpui::test]
fn accessibility_semantics_and_keyboard_flows(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    frame(cx);

    let boot = tree(cx);
    assert_named(&boot, "sources");
    assert_eq!(
        named(&boot, "sources", "Tab", "Recent boxes")["selected"],
        true
    );
    assert_eq!(
        named(&boot, "sources", "Tab", "Boxes on this machine")["selected"],
        false
    );
    assert_actionable(&boot, "sources", "Tab", "Recent boxes");
    assert_actionable(&boot, "sources", "Button", "General settings");
    assert_actionable(&boot, "sources", "Button", "Generate a password");
    assert_eq!(
        named(&boot, "sources", "TextInput", "Search")["placeholder"],
        "Search"
    );

    // Two open boxes for Ctrl+Tab rotation.
    let (first_path, first_vault) = by_name("Personal", "a11y-one");
    let (second_path, second_vault) = by_name("Work", "a11y-two");
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.enter(creds.clone(), first_vault, first_path, cx);
    });
    cx.run_until_parked();
    app.update(cx, |app, cx| {
        app.enter(creds, second_vault, second_path, cx);
    });
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().vault.name, "Work");
        assert_eq!(app.boxes.active, 1);
    });
    cx.simulate_keystrokes("ctrl-tab");
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().vault.name, "Personal");
        assert_eq!(app.boxes.active, 0);
    });
    cx.simulate_keystrokes("ctrl-shift-tab");
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert_eq!(app.boxes.session.as_ref().unwrap().vault.name, "Work");
        assert_eq!(app.boxes.active, 1);
    });
    cx.simulate_keystrokes("ctrl-tab");
    cx.run_until_parked();
    frame(cx);

    let passwords = tree(cx);
    assert_named(&passwords, "passwords");
    assert_eq!(
        named(&passwords, "passwords", "Tab", "Personal")["selected"],
        true
    );
    assert_eq!(
        named(&passwords, "passwords", "Tab", "Work")["selected"],
        false
    );
    let row = named(&passwords, "passwords", "Button", "GitHub ana");
    assert_eq!(row["selected"], false);
    assert_actionable(&passwords, "passwords", "Button", "GitHub ana");
    assert_actionable(&passwords, "passwords", "Button", "Copy username");
    assert_actionable(&passwords, "passwords", "Button", "Copy password");
    assert_eq!(
        named(&passwords, "passwords", "Tab", "Passwords")["selected"],
        true
    );

    // Selecting the row opens the editor with labelled fields and controls.
    click(cx, "login-github");
    let editor = tree(cx);
    assert_named(&editor, "editor");
    assert_eq!(
        named(&editor, "editor", "Button", "GitHub ana")["selected"],
        true
    );
    assert_eq!(named(&editor, "editor", "Tab", "Current")["selected"], true);
    assert_actionable(&editor, "editor", "Button", "URL rule: Domain");
    let rule = named(&editor, "editor", "Button", "URL rule: Domain");
    assert_eq!(rule["expanded"], false);
    for field in ["Name", "Username", "https://…", "Password", "Notes…"] {
        let node = nodes(&editor)
            .into_iter()
            .map(|node| &node["aria"])
            .find(|aria| aria["label"] == field)
            .unwrap_or_else(|| panic!("editor: missing field {field:?}"));
        assert!(
            matches!(
                node["role"].as_str(),
                Some("TextInput" | "PasswordInput" | "MultilineTextInput")
            ),
            "editor: {field:?} has the wrong role: {node}"
        );
    }

    // The URL-rule control opens from the keyboard as well as the pointer.
    click(cx, "entry-rule");
    app.read_with(cx, |app, _| {
        assert!(
            app.dropdown
                .as_ref()
                .is_some_and(|(key, _)| *key == "url_rule")
        );
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert!(app.dropdown.is_none()));
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(
            app.dropdown
                .as_ref()
                .is_some_and(|(key, _)| *key == "url_rule")
        );
    });
    frame(cx);
    let dropdown = tree(cx);
    assert_eq!(
        named(&dropdown, "url rule", "Button", "URL rule: Domain")["expanded"],
        true
    );
    let menu = named(&dropdown, "url rule", "Menu", "URL rule");
    assert_eq!(menu["role"], "Menu");
    assert_eq!(
        named(&dropdown, "url rule", "MenuItemRadio", "Domain")["selected"],
        true
    );
    assert_eq!(
        named(&dropdown, "url rule", "MenuItemRadio", "Host")["selected"],
        false
    );
    assert_actionable(&dropdown, "url rule", "MenuItemRadio", "Host");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Box settings: the inactivity dropdown, sliders and checkboxes are named.
    app.update(cx, |app, cx| {
        app.boxes.pane(Tab::Settings);
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let settings = tree(cx);
    assert_named(&settings, "settings");
    assert_actionable(&settings, "settings", "Button", "Lock on inactivity");
    assert_eq!(
        named(&settings, "settings", "Button", "Lock on inactivity")["expanded"],
        false
    );
    app.update(cx, |app, cx| {
        app.dropdown = Some(("lock_after", point(px(220.0), px(260.0))));
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let lock = tree(cx);
    assert_eq!(
        named(&lock, "lock dropdown", "Button", "Lock on inactivity")["expanded"],
        true
    );
    let menu = named(&lock, "lock dropdown", "Menu", "Lock on inactivity");
    assert_eq!(menu["role"], "Menu");
    assert_eq!(
        named(&lock, "lock dropdown", "MenuItemRadio", "15 minutes")["selected"],
        true
    );
    assert_actionable(&lock, "lock dropdown", "MenuItemRadio", "15 minutes");
    app.update(cx, |app, cx| {
        app.dropdown = None;
        cx.notify();
    });
    cx.run_until_parked();

    // General settings is a named modal dialog with labelled controls.
    app.update(cx, |app, cx| {
        app.prefs_open = true;
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let general = tree(cx);
    assert_named(&general, "general settings");
    assert_eq!(
        named(&general, "general settings", "Dialog", "General settings")["role"],
        "Dialog"
    );
    assert_eq!(
        named(&general, "general settings", "Button", "Dark")["selected"],
        true
    );
    assert_eq!(
        named(
            &general,
            "general settings",
            "CheckBox",
            "Hide this window when it loses focus"
        )["toggled"],
        "True"
    );
    app.update(cx, |app, cx| {
        app.prefs_open = false;
        app.confirm = Some(Confirm::Box);
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    let confirm = tree(cx);
    assert_named(&confirm, "confirm");
    assert_eq!(
        named(&confirm, "confirm", "Dialog", "Delete box file?")["role"],
        "Dialog"
    );
    assert_actionable(&confirm, "confirm", "Button", "Cancel");
    assert_actionable(&confirm, "confirm", "Button", "Delete");
    click(cx, "confirm-cancel");
    app.read_with(cx, |app, _| assert!(app.confirm.is_none()));
    cx.update(|window, cx| {
        let focused = window.focused(cx).expect("focus returns to the app root");
        assert!(
            focused.is_rendered(window),
            "closing a dialog kept focus on an element that no longer exists"
        );
    });
    cx.run_until_parked();

    // Files and Codes keep every control named too.
    for (tab, screen) in [(Tab::Drive, "drive"), (Tab::Codes, "codes")] {
        app.update(cx, |app, cx| {
            app.boxes.pane(tab);
            cx.notify();
        });
        cx.run_until_parked();
        frame(cx);
        assert_named(&tree(cx), screen);
    }

    assert_eq!(app.read_with(cx, |app, _| app.screen), Screen::Main);
}

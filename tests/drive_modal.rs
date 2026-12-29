//! The opened document keeps its preview, its controls and its actions inside
//! the viewport at desktop modal and compact widths.

use std::path::PathBuf;

use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, px, size};
use pandora::boxes::domain::Tab;
use pandora::drive::domain::{CachedPreview, load_preview};
use pandora::shared::theme;
use pandora::shell::views::App;
use pandora_core::vault::model::{Entry, File as FileEntry, Vault};

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("pandora-gpui-modal-{}", std::process::id()));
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

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} was not painted"))
}

fn assert_inside(b: Bounds<Pixels>, area: Bounds<Pixels>, label: &str) {
    assert!(
        b.left() >= area.left()
            && b.right() <= area.right()
            && b.top() >= area.top()
            && b.bottom() <= area.bottom(),
        "{label} leaves its area: {b:?} outside {area:?}"
    );
}

fn assert_h_inside(b: Bounds<Pixels>, area: Bounds<Pixels>, label: &str) {
    assert!(
        b.left() >= area.left() && b.right() <= area.right(),
        "{label} overflows horizontally: {b:?} outside {area:?}"
    );
}

fn box_with_files() -> (PathBuf, Vault) {
    let path = home().join("modal.pandora");
    let (creds, mut vault) =
        pandora_core::vault::store::create(&path, "Modal", "master-pass-123", None).unwrap();
    let pdf = std::fs::read("tests/preview.pdf").expect("pdf fixture");
    let mut pdf_entry = FileEntry::new("preview.pdf".to_owned(), pdf, 10);
    pdf_entry.id = "pdf1".to_owned();
    vault.drive.push(Entry::File(pdf_entry));
    let audio = std::fs::read("tests/audio.mp3").expect("audio fixture");
    let mut audio_entry = FileEntry::new("audio.mp3".to_owned(), audio, 11);
    audio_entry.id = "audio1".to_owned();
    vault.drive.push(Entry::File(audio_entry));
    let text = "a long line that keeps the preview scrollable\n".repeat(200);
    let mut text_entry = FileEntry::new("notes.txt".to_owned(), text.into_bytes(), 12);
    text_entry.id = "text1".to_owned();
    vault.drive.push(Entry::File(text_entry));
    pandora_core::vault::store::save(&path, &mut vault, &creds).unwrap();
    (path, vault)
}

fn previews(vault: &Vault) -> Vec<(&'static str, CachedPreview)> {
    vault
        .drive
        .iter()
        .filter_map(|entry| match entry {
            Entry::File(file) => Some((file.id.as_str(), load_preview(vault, file))),
            _ => None,
        })
        .map(|(id, cached)| match id {
            "pdf1" => ("pdf1", cached),
            "audio1" => ("audio1", cached),
            "text1" => ("text1", cached),
            _ => unreachable!(),
        })
        .collect()
}

fn open(cx: &mut VisualTestContext, app: &gpui::Entity<App>, id: &str) {
    app.update(cx, |app, cx| {
        let s = app.boxes.session.as_mut().expect("box open");
        s.tab = Tab::Drive;
        s.selected = Some(id.to_owned());
        s.editing_entry = Some(id.to_owned());
        cx.notify();
    });
    frame(cx);
}

#[gpui::test]
fn drive_file_modal_controls_fit_desktop_and_compact_windows(cx: &mut TestAppContext) {
    let _guard = SERIAL.lock().unwrap();
    let _ = home();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    cx.simulate_resize(size(px(700.0), px(560.0)));
    cx.run_until_parked();
    frame(cx);

    let (path, vault) = box_with_files();
    let loaded = previews(&vault);
    let creds = pandora_core::vault::store::Credentials::rekey("master-pass-123", None).unwrap();
    app.update(cx, |app, cx| {
        app.enter(creds, vault, path, cx);
        for (id, cached) in loaded {
            app.previews.insert(id.to_owned(), cached);
        }
    });
    cx.run_until_parked();
    frame(cx);

    open(cx, &app, "pdf1");
    let panel = bounds(cx, "drive-editor-panel");
    assert!(
        panel.size.width.as_f32() >= 597.0,
        "the modal widens on a narrow desktop instead of staying at 62%: {}",
        panel.size.width.as_f32()
    );
    for selector in [
        "drive-move",
        "drive-close",
        "pdf-zoom-out",
        "pdf-zoom-in",
        "pdf-fit",
        "pdf-prev",
        "pdf-next",
        "drive-delete",
        "drive-export",
    ] {
        assert_inside(bounds(cx, selector), panel, selector);
    }
    let zoom = bounds(cx, "pdf-zoom-out");
    let prev = bounds(cx, "pdf-prev");
    assert!(
        (zoom.size.height.as_f32() - prev.size.height.as_f32()).abs() < 1.0,
        "the PDF controls share one height: {zoom:?} vs {prev:?}"
    );
    assert!(
        bounds(cx, "pdf-fit").right() <= prev.left(),
        "the PDF toolbar groups do not overlap"
    );
    let delete = bounds(cx, "drive-delete");
    let export = bounds(cx, "drive-export");
    assert!(
        export.right() <= delete.left() && (delete.left() - export.right()).as_f32() <= 12.0,
        "the document actions sit together in the footer: {export:?} {delete:?}"
    );

    open(cx, &app, "text1");
    let panel = bounds(cx, "drive-editor-panel");
    let preview_bar = bounds(cx, "drive-preview-scrollbar");
    let export = bounds(cx, "drive-export");
    assert_inside(preview_bar, panel, "text preview scrollbar");
    assert_inside(export, panel, "save action");
    assert!(
        preview_bar.bottom() <= export.top(),
        "the document scrolls inside its pane while the actions stay put: {preview_bar:?} {export:?}"
    );

    open(cx, &app, "audio1");
    let panel = bounds(cx, "drive-editor-panel");
    for selector in ["audio-back", "audio-toggle", "audio-fwd", "audio-mute"] {
        assert_inside(bounds(cx, selector), panel, selector);
    }
    assert!(
        bounds(cx, "audio-toggle").right() <= bounds(cx, "audio-fwd").left()
            && bounds(cx, "audio-back").right() <= bounds(cx, "audio-toggle").left(),
        "the transport buttons do not overlap"
    );

    cx.simulate_resize(size(px(400.0), px(800.0)));
    cx.run_until_parked();
    frame(cx);
    let viewport =
        cx.update(|window, _| Bounds::new(point(px(0.0), px(0.0)), window.viewport_size()));
    open(cx, &app, "pdf1");
    for selector in [
        "drive-move",
        "drive-close",
        "pdf-zoom-out",
        "pdf-zoom-in",
        "pdf-fit",
        "pdf-prev",
        "pdf-next",
        "drive-delete",
        "drive-export",
    ] {
        assert_h_inside(bounds(cx, selector), viewport, selector);
    }
    assert!(
        bounds(cx, "pdf-fit").bottom() <= bounds(cx, "pdf-prev").top(),
        "the PDF pagination drops to its own row on a compact width"
    );
    let export = bounds(cx, "drive-export");
    let delete = bounds(cx, "drive-delete");
    assert!(
        export.size.width.as_f32() >= 44.0
            && (export.size.width.as_f32() - delete.size.width.as_f32()).abs() < 1.0
            && export.right() <= delete.left()
            && (delete.top() - export.top()).as_f32().abs() < 1.0,
        "compact document actions share one row of touch-sized icon buttons: {export:?} {delete:?}"
    );

    open(cx, &app, "audio1");
    for selector in ["audio-back", "audio-toggle", "audio-fwd", "audio-mute"] {
        assert_h_inside(bounds(cx, selector), viewport, selector);
    }
    assert!(
        bounds(cx, "audio-mute").top() >= bounds(cx, "audio-back").bottom(),
        "the volume controls drop below the transport on a compact width"
    );
}

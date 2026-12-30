use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use pandora::boxes::domain::Screen;
use pandora::shared::theme;
use pandora::shell::views::App;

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

fn press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    frame(cx);
    frame(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    frame(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    frame(cx);
}

#[gpui::test]
fn recent_row_forget_button_removes_without_opening(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("pandora-gpui-recents-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    pandora_core::vault::store::set_data_dir(dir.clone());

    let alpha = dir.join("alpha.pandora");
    let beta = dir.join("beta.pandora");
    for (path, name) in [(&alpha, "Alpha"), (&beta, "Beta")] {
        pandora_core::vault::store::create(path, name, "master-pass-123", None).unwrap();
    }
    pandora::auth::domain::remember(&alpha, None);
    pandora::auth::domain::remember(&beta, None);

    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let (app, cx) = cx.add_window_view(App::boot);
    cx.run_until_parked();
    for _ in 0..200 {
        app.update(cx, |app, cx| app.tick(cx));
        if app.read_with(cx, |app, _| !app.recents_loading) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frame(cx);

    app.read_with(cx, |app, _| {
        assert_eq!(app.recents.len(), 2);
        assert_eq!(app.screen, Screen::Sources);
    });

    let beta_selector: &'static str =
        Box::leak(format!("recent-{}", beta.display()).into_boxed_str());
    let row = cx.debug_bounds(beta_selector).expect("recent row painted");
    let list = cx
        .debug_bounds("sources-list")
        .expect("recents list painted");
    assert!(
        (row.right() - list.right()).as_f32().abs() < 1.0,
        "a list that does not scroll leaves no gutter: {row:?} in {list:?}"
    );
    assert!(
        cx.debug_bounds("sources-recents-scrollbar").is_none(),
        "no scrollbar is painted when the list fits"
    );
    press(
        cx,
        point(row.origin.x + row.size.width - px(23.0), row.center().y),
    );

    app.read_with(cx, |app, _| {
        assert_eq!(app.screen, Screen::Sources, "forget must not open the box");
        let labels: Vec<_> = app.recents.iter().map(|r| r.label()).collect();
        assert_eq!(labels, vec!["alpha".to_owned()]);
    });
    assert!(
        cx.debug_bounds(beta_selector).is_none(),
        "forgotten row is gone"
    );

    cx.simulate_resize(size(px(380.0), px(520.0)));
    cx.run_until_parked();
    frame(cx);
    let alpha_selector: &'static str =
        Box::leak(format!("recent-{}", alpha.display()).into_boxed_str());
    let row = cx
        .debug_bounds(alpha_selector)
        .expect("compact recent row painted");
    press(
        cx,
        point(row.origin.x + row.size.width - px(33.0), row.center().y),
    );

    app.read_with(cx, |app, _| {
        assert_eq!(
            app.screen,
            Screen::Sources,
            "compact forget must not open the box"
        );
        assert!(app.recents.is_empty());
    });
    assert!(
        cx.debug_bounds(alpha_selector).is_none(),
        "compact row is gone"
    );

    // Two boxes with the same file name in different folders stay separate rows.
    cx.simulate_resize(size(px(1000.0), px(700.0)));
    cx.run_until_parked();
    frame(cx);
    let nested = dir.join("copy");
    std::fs::create_dir_all(&nested).unwrap();
    let twin = nested.join("alpha.pandora");
    pandora_core::vault::store::create(&twin, "Twin", "master-pass-123", None).unwrap();
    pandora::auth::domain::remember(&alpha, None);
    pandora::auth::domain::remember(&twin, None);
    app.update(cx, |app, cx| {
        app.recents = pandora::auth::domain::load();
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    app.read_with(cx, |app, _| assert_eq!(app.recents.len(), 2));
    let twin_selector: &'static str =
        Box::leak(format!("recent-{}", twin.display()).into_boxed_str());
    let row = cx.debug_bounds(twin_selector).expect("twin row painted");
    press(
        cx,
        point(row.origin.x + row.size.width - px(23.0), row.center().y),
    );
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.screen,
            Screen::Sources,
            "twin forget must not open the box"
        );
        let labels: Vec<_> = app.recents.iter().map(|r| r.label()).collect();
        assert_eq!(labels, vec!["alpha".to_owned()]);
        assert_eq!(
            app.recents[0].path, alpha,
            "the clicked twin was the one forgotten"
        );
    });

    let filler: Vec<_> = (0..12)
        .map(|i| pandora::auth::domain::Recent::at(dir.join(format!("filler-{i}.pandora"))))
        .collect();
    let filler_selector: &'static str =
        Box::leak(format!("recent-{}", filler[0].path.display()).into_boxed_str());
    app.update(cx, |app, cx| {
        app.recents = filler;
        cx.notify();
    });
    cx.run_until_parked();
    frame(cx);
    frame(cx);
    let list = cx
        .debug_bounds("sources-list")
        .expect("scrolling recents list painted");
    let row = cx
        .debug_bounds(filler_selector)
        .expect("scrolling recent row painted");
    assert!(
        cx.debug_bounds("sources-recents-scrollbar").is_some(),
        "the scrollbar is painted when the list overflows"
    );
    assert!(
        list.right() - row.right() >= px(10.0),
        "a scrolling list keeps room for its bar: {row:?} in {list:?}"
    );
}

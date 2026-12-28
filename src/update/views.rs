use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement, Styled, div, px,
};
use pandora_core::shared::i18n::{t, tf};

use crate::settings::domain as prefs;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::domain::Update;
use pandora_core::update::model::State;

fn progress(update: &Update) -> Option<u64> {
    match update.state {
        State::Downloading(progress) => progress.percent(),
        _ => None,
    }
}

pub fn status(update: &Update) -> String {
    match &update.state {
        State::Checking => t("checking…").to_owned(),
        State::Downloading(progress) => match progress.percent() {
            Some(percent) => tf("updating… {percent}%", &[("percent", &percent)]),
            None => t("updating…").to_owned(),
        },
        State::Failed(why) => tf(
            "could not look for a new version: {error}",
            &[("error", why)],
        ),
        State::Idle => match (&update.info, update.checked) {
            (Some(info), _) => tf(
                "Pandora {version} is available",
                &[("version", &info.latest)],
            ),
            (None, true) => t("up to date").to_owned(),
            (None, false) => String::new(),
        },
    }
}

pub(crate) fn strip(app: &mut App, cx: &mut Context<App>) -> Option<AnyElement> {
    let info = app.update.info.clone()?;
    if app.prefs.skip == info.latest {
        return None;
    }
    let p = theme::palette();
    let downloading = matches!(app.update.state, State::Downloading(_));
    let message = match progress(&app.update) {
        Some(percent) => tf("updating… {percent}%", &[("percent", &percent)]),
        None if downloading => t("updating…").to_owned(),
        None => tf("{version} is out", &[("version", &info.latest)]),
    };
    let mark = if info.installable {
        Icon::Download
    } else {
        Icon::Globe
    };
    let later = {
        let latest = info.latest.clone();
        cx.listener(move |this: &mut App, _, _, cx| {
            this.prefs.skip = latest.clone();
            prefs::save_async(&this.prefs);
            cx.notify();
        })
    };
    let install = cx.listener(|this: &mut App, _, _, cx| this.install_update(cx));
    let page = {
        let url = info.url.clone();
        cx.listener(move |_this: &mut App, _, _, cx| cx.open_url(&url))
    };
    let mut bar = div()
        .id("update-strip")
        .debug_selector(|| "update-strip".to_owned())
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .p(px(10.0))
        .bg(p.elev)
        .child(theme::icon(mark, 15.0, ACCENT))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(ui::text(message, 15.0, p.text)),
        );
    if !downloading {
        bar = bar.child(ui::button(
            "update-later",
            t("Later"),
            None,
            ui::Kind::Quiet,
            true,
            later,
        ));
        if info.installable {
            bar = bar.child(ui::button(
                "update-install",
                t("Update"),
                None,
                ui::Kind::Primary,
                true,
                install,
            ));
        } else {
            bar = bar.child(ui::button(
                "update-open",
                t("Open release page"),
                None,
                ui::Kind::Primary,
                true,
                page,
            ));
        }
    }
    Some(bar.into_any_element())
}

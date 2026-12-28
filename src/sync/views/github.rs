use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::shared::theme::{self};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub(crate) fn github(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let compact = ui::compact();
    if app.github_token.is_some() {
        let mut children = div()
            .id("github-account")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .when(compact, |d| d.flex_1().min_h(px(0.0)).overflow_y_scroll());
        if app.github_busy {
            children = children.child(ui::hint(t("working…")));
        }
        if let Some(repo) = app.github_repo.as_deref() {
            if app.github_boxes.is_empty() {
                children = children.child(ui::hint(t("no boxes in this repo yet")));
            } else {
                for file in &app.github_boxes {
                    let repo_name = SharedString::from(repo);
                    let file_click = SharedString::from(file.as_str());
                    let file_text = file_click.clone();
                    children = children.child(
                        div()
                            .id(gpui::ElementId::Name(format!("gh-box-{file}").into()))
                            .w_full()
                            .h(px(46.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(p.hair)
                            .bg(p.panel)
                            .hover(|s| s.bg(p.elev))
                            .cursor_pointer()
                            .role(gpui::Role::Button)
                            .aria_label(file_click.clone())
                            .focusable()
                            .tab_stop(true)
                            .ring()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.github_open(&repo_name, &file_click, window, cx);
                                ui::restore_later(window, cx);
                            }))
                            .child(theme::icon(theme::Icon::LockKeyhole, 15.0, p.muted))
                            .child(ui::text(file_text, 15.0, p.text)),
                    );
                }
            }
            children = children.child(ui::button(
                "github-back",
                t("Back to repos"),
                Some(theme::Icon::Back),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| {
                    this.github_repo = None;
                    this.github_boxes.clear();
                    cx.notify();
                }),
            ));
        } else if app.github_repos.is_empty() {
            if !app.github_busy {
                children = children.child(ui::hint(t("no repositories yet")));
            }
        } else {
            for repo in &app.github_repos {
                let name = SharedString::from(repo.full_name.as_str());
                let name_click = name.clone();
                let private = repo.private;
                children = children.child(
                    div()
                        .id(gpui::ElementId::Name(format!("gh-repo-{name}").into()))
                        .w_full()
                        .h(px(46.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(p.hair)
                        .bg(p.panel)
                        .hover(|s| s.bg(p.elev))
                        .when(!private, |d| d.opacity(0.5))
                        .cursor_pointer()
                        .role(gpui::Role::Button)
                        .aria_label(name_click.clone())
                        .focusable()
                        .tab_stop(true)
                        .ring()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if name_private(&name_click, &this.github_repos) {
                                this.github_list(&name_click, cx);
                            } else {
                                this.fail("That repo is public — a box needs a private one");
                            }
                            ui::restore_later(window, cx);
                        }))
                        .child(theme::icon(theme::Icon::Folder, 15.0, p.muted))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.0))
                                .child(ui::text(name.clone(), 15.0, p.text))
                                .when(!private, |d| {
                                    d.child(ui::text(
                                        t("public — not usable for a box"),
                                        12.5,
                                        p.faint,
                                    ))
                                }),
                        ),
                );
            }
        }
        children = children
            .child(ui::checkbox(
                "github-remember",
                app.prefs.remember,
                t("Keep me signed in"),
                cx.listener(|this, _, _, cx| this.toggle_github_remember(cx)),
            ))
            .child(ui::hint(t(
                "the token goes to your system keyring, never to a plain file",
            )))
            .child(ui::button(
                "github-signout",
                t("Sign out"),
                Some(theme::Icon::LogOut),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| this.github_sign_out(cx)),
            ));
        return children.into_any_element();
    }
    let mut body = div()
        .id("github-signin")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .when(compact, |d| d.flex_1().min_h(px(0.0)).overflow_y_scroll());
    if let Some((code, verify, open)) = app.github_code.clone() {
        body = body
            .child(ui::label("GitHub"))
            .child(ui::mono(code.clone(), 22.0, p.text))
            .child(ui::hint(tf(
                "type this code at {page}",
                &[("page", &verify)],
            )))
            .child(
                ui::button(
                    "github-code-copy",
                    t("Copy code"),
                    Some(theme::Icon::Copy),
                    ui::Kind::Secondary,
                    true,
                    cx.listener(move |this, _, _, cx| this.copy_text(&code, cx)),
                )
                .w_full(),
            )
            .child(
                ui::button(
                    "github-open",
                    t("Open GitHub"),
                    Some(theme::Icon::Upload),
                    ui::Kind::Secondary,
                    true,
                    cx.listener(move |_this, _, _, cx| cx.open_url(&open)),
                )
                .w_full(),
            );
    } else if app.github_code.is_none() && app.github_busy {
        body = body.child(ui::hint(t("asking GitHub for a code…")));
    }
    body = body
        .child(ui::checkbox(
            "github-remember",
            app.prefs.remember,
            t("Keep me signed in"),
            cx.listener(|this, _, _, cx| this.toggle_github_remember(cx)),
        ))
        .child(ui::hint(t(
            "the token goes to your system keyring, never to a plain file",
        )))
        .child(
            ui::button(
                "github-signin",
                if app.github_busy {
                    t("Signing in…")
                } else {
                    t("Sign in to GitHub")
                },
                Some(theme::Brand::Github).map(|_| theme::Icon::Upload),
                ui::Kind::Primary,
                !app.github_busy,
                cx.listener(|this, _, _, cx| this.github_login(cx)),
            )
            .w_full(),
        );
    body.into_any_element()
}

fn name_private(name: &str, repos: &[pandora_core::github_sync::Repo]) -> bool {
    repos.iter().any(|r| r.full_name == name && r.private)
}

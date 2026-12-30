use std::time::Duration;

use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::model::Entry;

use crate::boxes::domain::{Confirm, Field, StatusKind};
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
fn modal_width(viewport: f32) -> f32 {
    let room = (viewport - 2.0 * (16.0 + ui::card_padding(false) + 1.0)).max(0.0);
    (viewport * 0.62)
        .clamp(320.0, 760.0)
        .max(room.min(560.0))
        .min(room)
        .min(760.0)
}

pub(super) fn editor(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
    modal: bool,
) -> AnyElement {
    let p = theme::palette();
    let needs_notes = app
        .boxes
        .session
        .as_mut()
        .is_some_and(crate::drive::app::ensure_drive);
    if needs_notes {
        app.request_drive_notes(cx);
    }
    app.request_file_kinds();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(id) = s.editing_entry.clone() else {
        return div().into_any_element();
    };
    let Some(entry_index) = s.drive_index(&id) else {
        return div().into_any_element();
    };
    let Some(entry) = s.vault.drive.get(entry_index) else {
        return div().into_any_element();
    };
    let body_shown = s.shown(&id, Field::Notes);
    let kind = entry.kind();
    let name = entry.name().to_owned();
    let is_file = matches!(entry, Entry::File(_));
    let note_waiting = matches!(entry, Entry::Note(note) if !note.loaded && note.record.is_some());
    let note_error = app
        .note_error
        .as_ref()
        .filter(|(failed, _)| failed == &id)
        .map(|(_, error)| error.clone());
    if note_waiting
        && note_error.is_none()
        && !app
            .note_rx
            .as_ref()
            .is_some_and(|(_, pending, _)| pending == &id)
    {
        let id = id.clone();
        cx.defer_in(window, move |this, _, cx| this.load_note_text(&id, cx));
    }
    let file_bytes = match entry {
        Entry::File(f) => f.bytes(),
        _ => 0,
    };
    let preview_key = match entry {
        Entry::File(f) => Some(crate::drive::domain::preview_key(f)),
        _ => None,
    };
    let cached_preview = app
        .previews
        .get(&id)
        .filter(|cached| Some(cached.key) == preview_key)
        .map(|cached| cached.data.clone());
    let fill_modal = !matches!(
        cached_preview,
        Some(
            crate::drive::domain::Preview::Audio { .. }
                | crate::drive::domain::Preview::Unsupported(_)
        )
    );
    let preview_missing = cached_preview.is_none();
    if is_file && preview_missing && app.preview_rx.is_none() {
        let id = id.clone();
        cx.defer_in(window, move |this, _, cx| this.load_preview(&id, cx));
    }
    let audio_state = app
        .audio
        .as_ref()
        .filter(|audio| audio.entry == id)
        .map(|audio| {
            (
                audio.playing(),
                audio.failed.clone(),
                audio.position(),
                audio.total,
            )
        });
    let audio_muted = app.audio_muted;
    let preview_handle = ui::scroll_handle("drive-preview", window, cx);
    let pdf_handle = ui::scroll_handle("drive-pdf-canvas", window, cx);
    if let Some(audio) = app.audio.as_ref().filter(|audio| audio.entry == id) {
        let mut values = vec![("audio_vol", app.audio_level * 100.0)];
        if let Some(total) = audio.total
            && total.as_secs_f32() > 0.0
        {
            let frac = (audio.position().as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0);
            values.push(("audio_seek", frac * 1000.0));
        }
        let mut updates = Vec::new();
        for (slider_id, value) in values {
            if let Some(entity) = app.sliders.get(slider_id).cloned() {
                let current = match entity.read(cx).value() {
                    gpui_kit::component::slider::SliderValue::Single(v) => v,
                    gpui_kit::component::slider::SliderValue::Range(v, _) => v,
                };
                if (current - value).abs() > 0.5 {
                    updates.push((entity, value));
                }
            }
        }
        if !updates.is_empty() {
            cx.defer_in(window, move |_, window, cx| {
                for (entity, value) in updates {
                    entity.update(cx, |state, cx| {
                        state.set_value(
                            gpui_kit::component::slider::SliderValue::Single(value),
                            window,
                            cx,
                        );
                    });
                }
            });
        }
    }
    let name_state = app.fields["drive_name"].clone();
    let body_state = app.areas["drive_body"].clone();
    let tint = theme::tag_color(kind);

    let id_move = id.clone();
    let compact = ui::compact();
    let shift = if compact { 0.0 } else { 7.0 };
    let head_shift = if compact { 0.0 } else { 9.0 };
    let viewport_width = window.viewport_size().width.as_f32();
    let content_width = if modal {
        modal_width(viewport_width)
    } else if compact {
        (viewport_width - 2.0 * theme::page(true)).max(0.0)
    } else {
        (viewport_width - 58.0).max(0.0)
    };
    let narrow = content_width < 420.0;
    let side = if compact { 48.0 } else { 32.0 };
    let glyph = if compact { 18.0 } else { 16.0 };
    let glyph_size = ui::grow(15.0);
    let head_icon = div()
        .relative()
        .top(px(1.0))
        .child(theme::icon(
            if is_file {
                content::file_icon(s, &id)
            } else {
                Icon::Note
            },
            glyph_size,
            tint,
        ))
        .into_any_element();
    let move_button = ui::icon_button(
        "drive-move",
        Icon::Folder,
        p.muted,
        glyph,
        side,
        true,
        "Move to…",
        cx.listener(move |this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.moving_entry = Some(id_move.clone());
            }
            cx.notify();
        }),
    )
    .debug_selector(|| "drive-move".to_owned());
    let close_button = ui::icon_button(
        "drive-close",
        Icon::X,
        p.muted,
        glyph,
        side,
        true,
        "Close entry",
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.discard_drafts();
                s.editing_entry = None;
                s.selected = None;
            }
            cx.notify();
        }),
    )
    .debug_selector(|| "drive-close".to_owned());
    let name_field = div()
        .min_w(px(0.0))
        .child(ui::record_field(&name_state, false));
    let head: AnyElement = if compact {
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w_full()
                    .child(head_icon)
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .mr(px(-head_shift))
                            .child(move_button)
                            .child(close_button),
                    ),
            )
            .child(div().h(px(8.0)))
            .child(name_field)
            .into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .child(head_icon)
            .child(div().flex_1().min_w(px(0.0)).child(name_field))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .mr(px(-head_shift))
                    .child(move_button)
                    .child(close_button),
            )
            .into_any_element()
    };

    let body: AnyElement = if is_file {
        let id_export = id.clone();
        let id_del = id.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .flex_1()
            .min_h(px(0.0))
            .child(ui::hint(tf(
                "{name} · {size}",
                &[("name", &name), ("size", &ui::size_human(file_bytes))],
            )))
            .when_some(cached_preview, |d, preview| {
                use crate::drive::domain::Preview;
                match preview {
                    Preview::Text {
                        body, truncated, ..
                    } if modal => d
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .flex_1()
                                .min_h(px(0.0))
                                .child(
                                    div()
                                        .id("drive-preview")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&preview_handle)
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(p.hair)
                                        .bg(p.elev)
                                        .p(px(12.0))
                                        .pr(px(16.0))
                                        .child(ui::mono(body, 13.0, p.text)),
                                )
                                .child(ui::scrollbar(
                                    "drive-preview",
                                    &preview_handle,
                                    4.0,
                                    compact,
                                    window,
                                    cx,
                                )),
                        )
                        .when(truncated, |d| {
                            d.child(ui::hint(t("showing the beginning of this file")))
                                .child(ui::hint(t("save a copy to see the rest")))
                        }),
                    Preview::Text {
                        body, truncated, ..
                    } => d
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .child(
                                    div()
                                        .id("drive-preview")
                                        .w_full()
                                        .max_h(px(300.0))
                                        .overflow_y_scroll()
                                        .track_scroll(&preview_handle)
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(p.hair)
                                        .bg(p.elev)
                                        .p(px(12.0))
                                        .pr(px(16.0))
                                        .child(ui::mono(body, 13.0, p.text)),
                                )
                                .child(ui::scrollbar(
                                    "drive-preview",
                                    &preview_handle,
                                    4.0,
                                    compact,
                                    window,
                                    cx,
                                )),
                        )
                        .when(truncated, |d| {
                            d.child(ui::hint(t("showing the beginning of this file")))
                        })
                        .when(truncated, |d| {
                            d.child(ui::hint(t("save a copy to see the rest")))
                        }),
                    Preview::Image {
                        image,
                        width,
                        height,
                    } => d
                        .child(
                            div()
                                .w_full()
                                .when(modal, |d| d.flex_1().min_h(px(0.0)))
                                .when(!modal, |d| d.h(px(280.0)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(p.hair)
                                .bg(p.elev)
                                .child(gpui::img(image).w_full().h_full()),
                        )
                        .child(ui::hint(tf(
                            "{width} × {height}",
                            &[("width", &width), ("height", &height)],
                        ))),
                    Preview::Pdf {
                        image,
                        page,
                        pages,
                        width,
                        height,
                    } => {
                        let page_loading = app.preview_rx.is_some();
                        let page_text = (page + 1).to_string();
                        if app.fields["pdf_page"].read(cx).value().as_ref() != page_text {
                            let page_text = page_text.clone();
                            cx.defer_in(window, move |this, window, cx| {
                                if this.fields["pdf_page"].read(cx).value().as_ref() != page_text {
                                    this.set_field("pdf_page", &page_text, window, cx);
                                }
                            });
                        }
                        let id_prev = id.clone();
                        let id_next = id.clone();
                        let handle_down = pdf_handle.clone();
                        let handle_move = pdf_handle.clone();
                        let zoom = app.pdf_zoom.clamp(0.5, 3.0);
                        let base_h = 300.0;
                        let base_w = base_h * (width as f32 / height.max(1) as f32);
                        let scaled_w = (base_w * zoom).max(60.0);
                        let scaled_h = (base_h * zoom).max(60.0);
                        let mut canvas = div()
                            .id("pdf-canvas")
                            .w_full()
                            .when(modal, |d| d.flex_1().min_h(px(0.0)))
                            .when(!modal, |d| d.h(px(320.0)))
                            .overflow_scroll()
                            .track_scroll(&pdf_handle)
                            .cursor_grab()
                            .on_drag(PdfPanDrag, |_, _, _, cx| cx.new(|_| PdfPanPreview))
                            .on_drag_move(cx.listener(
                                move |this, event: &gpui::DragMoveEvent<PdfPanDrag>, _, cx| {
                                    let Some((sx, sy, ox, oy)) = this.pdf_drag else {
                                        return;
                                    };
                                    let dx = event.event.position.x.as_f32() - sx;
                                    let dy = event.event.position.y.as_f32() - sy;
                                    let max = handle_move.max_offset();
                                    let nx = (ox + dx).clamp(-max.x.as_f32().max(0.0), 0.0);
                                    let ny = (oy + dy).clamp(-max.y.as_f32().max(0.0), 0.0);
                                    handle_move.set_offset(gpui::point(px(nx), px(ny)));
                                    cx.notify();
                                },
                            ))
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                    let off = handle_down.offset();
                                    this.pdf_drag = Some((
                                        event.position.x.as_f32(),
                                        event.position.y.as_f32(),
                                        off.x.as_f32(),
                                        off.y.as_f32(),
                                    ));
                                    cx.notify();
                                }),
                            )
                            .on_pinch(cx.listener(|this, event: &gpui::PinchEvent, _, cx| {
                                this.pdf_zoom = (this.pdf_zoom + event.delta).clamp(0.5, 3.0);
                                cx.notify();
                            }))
                            .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, _, cx| {
                                if !(event.modifiers.control || event.modifiers.platform) {
                                    return;
                                }
                                let delta = match event.delta {
                                    gpui::ScrollDelta::Pixels(point) => point.y.as_f32(),
                                    gpui::ScrollDelta::Lines(point) => point.y * 24.0,
                                    gpui::ScrollDelta::Pages(point) => point.y * 240.0,
                                };
                                if delta != 0.0 {
                                    this.pdf_zoom = (this.pdf_zoom
                                        + delta.clamp(-120.0, 120.0) / 600.0)
                                        .clamp(0.5, 3.0);
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .w(px(scaled_w))
                                    .h(px(scaled_h))
                                    .flex_none()
                                    .child(gpui::img(image).w(px(scaled_w)).h(px(scaled_h))),
                            );
                        canvas = canvas
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(p.hair)
                            .bg(p.elev);
                        let zoom_group = div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                ui::button(
                                    "pdf-zoom-out",
                                    "−",
                                    None,
                                    ui::Kind::Secondary,
                                    true,
                                    cx.listener(|this, _, _, cx| {
                                        this.pdf_zoom = (this.pdf_zoom - 0.25).max(0.5);
                                        cx.notify();
                                    }),
                                )
                                .debug_selector(|| "pdf-zoom-out".to_owned()),
                            )
                            .child(
                                ui::button(
                                    "pdf-zoom-in",
                                    "+",
                                    None,
                                    ui::Kind::Secondary,
                                    true,
                                    cx.listener(|this, _, _, cx| {
                                        this.pdf_zoom = (this.pdf_zoom + 0.25).min(3.0);
                                        cx.notify();
                                    }),
                                )
                                .debug_selector(|| "pdf-zoom-in".to_owned()),
                            )
                            .child(
                                ui::button(
                                    "pdf-fit",
                                    t("Fit"),
                                    None,
                                    ui::Kind::Secondary,
                                    true,
                                    cx.listener(|this, _, _, cx| {
                                        this.pdf_zoom = 1.0;
                                        cx.notify();
                                    }),
                                )
                                .debug_selector(|| "pdf-fit".to_owned()),
                            );
                        let page_group = div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                ui::icon_button(
                                    "pdf-prev",
                                    Icon::Back,
                                    p.muted,
                                    15.0,
                                    40.0,
                                    page > 0 && !page_loading,
                                    t("previous page"),
                                    cx.listener(move |this, _, _, cx| {
                                        if page > 0 {
                                            this.load_pdf_page(&id_prev, page - 1, cx);
                                        }
                                    }),
                                )
                                .debug_selector(|| "pdf-prev".to_owned()),
                            )
                            .child(div().w(px(56.0)).flex_none().child(ui::field_sized(
                                &app.fields["pdf_page"].clone(),
                                false,
                                40.0,
                                10.0,
                                false,
                            )))
                            .child(ui::hint(tf("/ {pages}", &[("pages", &pages)])))
                            .child(
                                ui::icon_button(
                                    "pdf-next",
                                    Icon::ChevronRight,
                                    p.muted,
                                    15.0,
                                    40.0,
                                    page + 1 < pages && !page_loading,
                                    t("next page"),
                                    cx.listener(move |this, _, _, cx| {
                                        if page + 1 < pages {
                                            this.load_pdf_page(&id_next, page + 1, cx);
                                        }
                                    }),
                                )
                                .debug_selector(|| "pdf-next".to_owned()),
                            );
                        let toolbar = if narrow {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .w_full()
                                .child(div().flex().w_full().justify_center().child(zoom_group))
                                .child(div().flex().w_full().justify_center().child(page_group))
                        } else {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .w_full()
                                .child(zoom_group)
                                .child(page_group)
                        };
                        d.child(canvas)
                            .when(page_loading, |d| {
                                d.child(ui::loading_row(t("Loading the page…")))
                            })
                            .child(toolbar)
                            .child(ui::hint(t("save a copy to open it outside the box")))
                            .child(ui::hint(t("drag to pan, or use the zoom controls")))
                    }
                    Preview::Audio { .. } => {
                        let id_play = id.clone();
                        let id_back = id.clone();
                        let id_fwd = id.clone();
                        let (playing, failed, position, total) =
                            audio_state
                                .clone()
                                .unwrap_or((false, None, Duration::ZERO, None));
                        let audio_loading = app.audio_loading.as_deref() == Some(id.as_str());
                        let seek_state = app.sliders.get("audio_seek").cloned();
                        let vol_state = app.sliders.get("audio_vol").cloned();
                        let mut audio = div()
                            .w_full()
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(p.hair)
                            .bg(p.paper)
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0));
                        if audio_loading {
                            audio = audio.child(ui::loading_row(t("Loading audio…")));
                        } else if let Some(error) = failed {
                            audio = audio.child(ui::hint(error));
                        } else {
                            if let Some(seek) = seek_state.as_ref() {
                                audio = audio.child(
                                    div().w_full().child(
                                        gpui_kit::component::slider::Slider::new(seek)
                                            .accessibility_label("Seek audio")
                                            .cursor_grab()
                                            .bg(p.hair)
                                            .text_color(ACCENT),
                                    ),
                                );
                            }
                            audio = audio
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .w_full()
                                        .child(ui::hint(crate::drive::app::player::clock(position)))
                                        .child(ui::hint(
                                            total
                                                .map(crate::drive::app::player::clock)
                                                .unwrap_or_else(|| "--:--".to_owned()),
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(12.0))
                                        .w_full()
                                        .child(
                                            ui::icon_button(
                                                "audio-back",
                                                Icon::Rewind,
                                                p.muted,
                                                18.0,
                                                40.0,
                                                true,
                                                t("back 15 seconds"),
                                                cx.listener(move |this, _, _, cx| {
                                                    this.audio_skip(&id_back, -15.0, cx)
                                                }),
                                            )
                                            .debug_selector(|| "audio-back".to_owned()),
                                        )
                                        .child(
                                            ui::icon_button(
                                                "audio-toggle",
                                                if playing { Icon::Pause } else { Icon::Play },
                                                ACCENT,
                                                22.0,
                                                40.0,
                                                true,
                                                if playing { t("pause") } else { t("play") },
                                                cx.listener(move |this, _, _, cx| {
                                                    this.audio_toggle(&id_play, cx)
                                                }),
                                            )
                                            .debug_selector(|| "audio-toggle".to_owned()),
                                        )
                                        .child(
                                            ui::icon_button(
                                                "audio-fwd",
                                                Icon::Forward,
                                                p.muted,
                                                18.0,
                                                40.0,
                                                true,
                                                t("forward 15 seconds"),
                                                cx.listener(move |this, _, _, cx| {
                                                    this.audio_skip(&id_fwd, 15.0, cx)
                                                }),
                                            )
                                            .debug_selector(|| "audio-fwd".to_owned()),
                                        ),
                                )
                                .child({
                                    let mut volume =
                                        div().flex().items_center().gap(px(8.0)).w_full();
                                    volume = volume.child(
                                        ui::icon_button(
                                            "audio-mute",
                                            if audio_muted {
                                                Icon::Mute
                                            } else {
                                                Icon::Volume
                                            },
                                            p.muted,
                                            18.0,
                                            40.0,
                                            true,
                                            if audio_muted { t("unmute") } else { t("mute") },
                                            cx.listener(|this, _, _, cx| this.audio_mute(cx)),
                                        )
                                        .debug_selector(|| "audio-mute".to_owned()),
                                    );
                                    if let Some(vol) = vol_state.as_ref() {
                                        volume = volume.child(
                                            div().flex_1().min_w(px(0.0)).child(
                                                gpui_kit::component::slider::Slider::new(vol)
                                                    .accessibility_label("Volume")
                                                    .cursor_grab()
                                                    .bg(p.hair)
                                                    .text_color(ACCENT),
                                            ),
                                        );
                                    }
                                    div()
                                        .flex()
                                        .justify_center()
                                        .w_full()
                                        .child(volume.max_w(px(260.0)))
                                });
                        }
                        d.child(audio)
                    }
                    Preview::Unsupported(message) => d.child(ui::hint(message)),
                }
            })
            .when(preview_missing, |d| {
                d.child(ui::loading_row(t("Reading the preview…")))
            })
            .when(!modal, |d| d.child(div().flex_1()))
            .child({
                let export = ui::icon_button(
                    "drive-export",
                    Icon::Download,
                    p.muted,
                    16.0,
                    28.0,
                    true,
                    t("save to disk"),
                    cx.listener(move |this, _, _, cx| {
                        this.confirm = Some(Confirm::ExportFile {
                            id: id_export.clone(),
                            neutral: false,
                        });
                        cx.notify();
                    }),
                )
                .debug_selector(|| "drive-export".to_owned());
                let delete = ui::icon_button(
                    "drive-delete",
                    Icon::Trash,
                    p.error,
                    16.0,
                    28.0,
                    true,
                    t("Delete entry"),
                    cx.listener(move |this, _, _, cx| {
                        this.confirm = Some(Confirm::Entry(id_del.clone()));
                        cx.notify();
                    }),
                )
                .debug_selector(|| "drive-delete".to_owned())
                .mr(px(-shift));
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .w_full()
                    .pt(px(4.0))
                    .child(export)
                    .child(delete)
            })
            .into_any_element()
    } else {
        let del_id = id.clone();
        let notes_id = id.clone();
        let copy_id = id.clone();
        let editor_body = if let Some(error) = note_error.clone() {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .p(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.hair)
                .bg(p.elev)
                .child(ui::text(error, 14.0, p.error))
                .into_any_element()
        } else if note_waiting {
            div()
                .flex()
                .flex_col()
                .justify_center()
                .p(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.hair)
                .bg(p.elev)
                .child(ui::loading_row(t("Reading the note…")))
                .into_any_element()
        } else {
            ui::notes(
                &body_state,
                &format!("drive-notes-{id}"),
                body_shown,
                app.copied.as_ref().is_some_and(|(key, field, _)| {
                    key == &id && *field == crate::entries::app::Secret::Notes
                }),
                cx.listener(move |this, _, window, cx| this.toggle_notes(&notes_id, window, cx)),
                cx.listener(move |this, _, _, cx| {
                    let text = this
                        .boxes
                        .session
                        .as_ref()
                        .and_then(|s| s.vault.drive.iter().find(|e| e.id() == copy_id))
                        .and_then(|e| match e {
                            Entry::Note(note) => Some(note.body.to_string()),
                            Entry::File(_) => None,
                        })
                        .unwrap_or_default();
                    if !text.is_empty() {
                        this.copy_text(&text, cx);
                        this.copied = Some((
                            copy_id.clone(),
                            crate::entries::app::Secret::Notes,
                            std::time::Instant::now(),
                        ));
                        this.set_status(
                            pandora_core::shared::i18n::t("copied to clipboard"),
                            StatusKind::Saved,
                        );
                        cx.notify();
                    }
                }),
            )
            .min_h(px(220.0))
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .flex_1()
            .min_h(px(280.0))
            .child(editor_body)
            .child({
                let delete = ui::icon_button(
                    "drive-delete",
                    Icon::Trash,
                    p.error,
                    16.0,
                    28.0,
                    true,
                    t("Delete entry"),
                    cx.listener(move |this, _, _, cx| {
                        this.confirm = Some(Confirm::Entry(del_id.clone()));
                        cx.notify();
                    }),
                )
                .debug_selector(|| "drive-delete".to_owned())
                .mr(px(-shift));
                div()
                    .flex()
                    .justify_end()
                    .w_full()
                    .pt(px(4.0))
                    .child(delete)
            })
            .into_any_element()
    };

    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().flex_none().child(head))
        .child(ui::divider());

    if modal {
        let width = modal_width(viewport_width);
        let panel = if fill_modal {
            let card = card.h(px(ui::editor_height(window, true)));
            card.child(body)
        } else {
            card.child(body)
        };
        ui::overlay(
            "drive-editor",
            name.clone(),
            window,
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.discard_drafts();
                    s.editing_entry = None;
                    s.selected = None;
                }
                cx.notify();
            }),
            width,
            panel.into_any_element(),
        )
    } else if compact {
        let card = card.flex_1().child(body);
        let scroll_handle = ui::scroll_handle("drive-editor-pane", window, cx);
        div()
            .size_full()
            .bg(p.paper)
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .id("drive-editor-pane")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll_handle)
                            .child(
                                div()
                                    .w_full()
                                    .min_h(gpui::relative(1.0))
                                    .p(px(theme::page(true)))
                                    .flex()
                                    .flex_col()
                                    .child(card),
                            ),
                    )
                    .child(ui::scrollbar(
                        "drive-editor-pane",
                        &scroll_handle,
                        ui::page_rail(theme::page(true)),
                        true,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    } else {
        let card = card.flex_1().child(body);
        let scroll_handle = ui::scroll_handle("drive-editor-pane", window, cx);
        div()
            .size_full()
            .bg(p.paper)
            .py(px(theme::page(false)))
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .id("drive-editor-pane")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll_handle)
                            .px(px(theme::page(false)))
                            .child(
                                div()
                                    .w_full()
                                    .min_h(gpui::relative(1.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(p.hair)
                                    .bg(p.panel)
                                    .p(px(ui::card_padding(false)))
                                    .flex()
                                    .flex_col()
                                    .child(card),
                            ),
                    )
                    .child(ui::scrollbar(
                        "drive-editor-pane",
                        &scroll_handle,
                        ui::page_rail(theme::page(false)),
                        false,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

pub fn editor_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if ui::compact() {
        return None;
    }
    let s = app.boxes.session.as_ref()?;
    let id = s.editing_entry.as_deref()?;
    if s.is_folder(id) {
        return None;
    }
    Some(editor(app, window, cx, true))
}

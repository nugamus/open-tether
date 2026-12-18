//! Main panel: menu bar, tabs, capture controls, status bar, sections, settings tiles,
//! destination and transfers cards, flyout pickers, footer and help.

use crate::app::{App, HelpKind, PickerState, Tab, TileDef, TileKind};
use crate::protocol::{fmt_size, percent, Snapshot};
use crate::theme::*;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2,
};
use serde_json::json;

const TILES_PHOTO_EXPOSURE: &[TileDef] = &[
    TileDef {
        key: "mode",
        cap: "",
        kind: TileKind::Mode,
    },
    TileDef {
        key: "shutter",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "aperture",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "iso",
        cap: "ISO",
        kind: TileKind::Iso,
    },
    TileDef {
        key: "ev",
        cap: "",
        kind: TileKind::Ev,
    },
    TileDef {
        key: "metering",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "wb",
        cap: "WB",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "picture",
        cap: "PICT",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "adl",
        cap: "ADL",
        kind: TileKind::Normal,
    },
];
const TILES_PHOTO_FOCUS: &[TileDef] = &[
    TileDef {
        key: "focus",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "release",
        cap: "",
        kind: TileKind::Mode,
    },
    TileDef {
        key: "vr",
        cap: "VR",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "quality",
        cap: "QUAL",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "size",
        cap: "SIZE",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "lv_compression",
        cap: "LV",
        kind: TileKind::Normal,
    },
];
const TILES_PHOTO_MORE: &[TileDef] = &[
    TileDef {
        key: "af_area",
        cap: "AF AREA",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "low_light_af",
        cap: "LOW AF",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "lv_preview",
        cap: "LV PREV",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "face_detect",
        cap: "FACE",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "flicker",
        cap: "FLICKER",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "nr_high_iso",
        cap: "NR ISO",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "nr_long_exp",
        cap: "NR LONG",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "iso_auto_max",
        cap: "ISO MAX",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "auto_iso_shutter",
        cap: "MIN SH",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "flash",
        cap: "FLASH",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "color_space",
        cap: "COLOR",
        kind: TileKind::Normal,
    },
];
const TILES_VIDEO_EXPOSURE: &[TileDef] = &[
    TileDef {
        key: "mode",
        cap: "",
        kind: TileKind::Mode,
    },
    TileDef {
        key: "m_shutter",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_aperture",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_iso",
        cap: "ISO",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_ev",
        cap: "",
        kind: TileKind::Ev,
    },
    TileDef {
        key: "m_metering",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_wb",
        cap: "WB",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_picture",
        cap: "PICT",
        kind: TileKind::Normal,
    },
];
const TILES_VIDEO_FOCUS: &[TileDef] = &[
    TileDef {
        key: "m_focus",
        cap: "",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_af_area",
        cap: "AF-AREA",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_vr",
        cap: "VR",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "m_mic",
        cap: "MIC",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "lv_compression",
        cap: "LV",
        kind: TileKind::Normal,
    },
];
const TILES_VIDEO_MORE: &[TileDef] = &[
    TileDef {
        key: "movie_screen",
        cap: "VIDEO",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_file_type",
        cap: "FILE",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_quality",
        cap: "V QUAL",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_wind_nr",
        cap: "WIND",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_auto_iso",
        cap: "AUTO ISO",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_auto_iso_max",
        cap: "ISO MAX",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "movie_adl",
        cap: "ADL",
        kind: TileKind::Normal,
    },
    TileDef {
        key: "lv_preview",
        cap: "LV PREV",
        kind: TileKind::Normal,
    },
];

pub fn status_text(status: &str) -> &'static str {
    match status {
        "connected" => "Connected",
        "connecting" => "Connecting…",
        "error" => "Not connected",
        _ => "Disconnected",
    }
}

pub fn shots_text(n: i64) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

pub fn show_main(app: &mut App, ui_root: &mut egui::Ui) {
    let ctx = ui_root.ctx().clone();
    // ---- menu bar ----
    egui::Panel::top("menubar")
        .exact_size(28.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(BAR).inner_margin(Margin::symmetric(2, 0)))
        .show(ui_root, |ui| {
            ui.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.style_mut().visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
            ui.style_mut().visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x44, 0x44, 0x44);
            ui.style_mut().visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x44, 0x44, 0x44);
            ui.style_mut().visuals.widgets.open.weak_bg_fill = Color32::from_rgb(0x44, 0x44, 0x44);
            ui.style_mut().spacing.button_padding = egui::vec2(9.0, 4.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.menu_button("File", |ui| {
                    ui.set_min_width(220.0);
                    if ui.button("Choose destination folder…").clicked() {
                        app.action_browse();
                        ui.close();
                    }
                    if ui.button("Open destination folder").clicked() {
                        app.action_open_folder();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        app.action_quit(&ctx);
                        ui.close();
                    }
                });
                ui.menu_button("Camera", |ui| {
                    ui.set_min_width(220.0);
                    if ui.button("Connection…").clicked() {
                        app.open_connection_sheet();
                        ui.close();
                    }
                    if ui.button("Connect").clicked() {
                        app.action_connect();
                        ui.close();
                    }
                    if ui.button("Disconnect").clicked() {
                        app.action_disconnect();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Live view window").clicked() {
                        if app.connected() {
                            app.send("liveview", json!({ "on": 1 }), crate::app::Pending::Other);
                            app.live_open = true;
                        }
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    ui.set_min_width(220.0);
                    if ui.button("Keyboard shortcuts").clicked() {
                        app.help = Some(HelpKind::Shortcuts);
                        ui.close();
                    }
                    if ui.button("About OpenTether").clicked() {
                        app.help = Some(HelpKind::About);
                        ui.close();
                    }
                });
            });
        });

    // ---- tabs + capture strip ----
    egui::Panel::top("strip")
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(STRIP).inner_margin(Margin::same(0)))
        .show(ui_root, |ui| {
            tabs_row(app, ui);
            capture_row(app, ui);
        });

    // ---- status bar ----
    egui::Panel::top("status")
        .exact_size(34.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(STATUS_BG)
                .inner_margin(Margin::symmetric(20, 0)),
        )
        .show(ui_root, |ui| status_bar(app, ui));

    // ---- footer ----
    egui::Panel::bottom("footer")
        .exact_size(28.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(BAR)
                .inner_margin(Margin::symmetric(12, 0)),
        )
        .show(ui_root, |ui| footer(app, ui));

    // ---- body ----
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(0)))
        .show(ui_root, |ui| {
            if app.sheet_open {
                crate::connection::connection_sheet(app, ui);
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        main_sections(app, ui);
                        ui.add_space(12.0);
                    });
            }
        });

    // ---- picker flyout ----
    show_picker(app, &ctx);

    // ---- toast ----
    if let Some((text, _)) = app.toast.clone() {
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -42.0])
            .interactable(false)
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x2b, 0x2b, 0x2b))
                    .stroke(Stroke::new(1.0, ACCENT))
                    .corner_radius(CornerRadius::same(3))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 160),
                    })
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).size(12.5).color(TEXT));
                    });
            });
    }
}

fn tabs_row(app: &mut App, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 52.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, STRIP);
    p.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, Color32::from_rgb(0x22, 0x22, 0x22)),
    );
    let connected = app.connected();
    let lv = app.lv_on();

    // Lv toggle button
    let lv_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 19.0),
        Vec2::new(60.0, 38.0),
    );
    let lv_resp = ui.interact(lv_rect, ui.scope_id().with("lv_btn"), Sense::click());
    let lv_bg = if lv {
        ACCENT
    } else {
        Color32::from_rgb(0xc8, 0xc8, 0xc8)
    };
    let lv_fg = if lv {
        ACCENT_TEXT
    } else {
        Color32::from_rgb(0x22, 0x22, 0x22)
    };
    let lv_bg = if !connected {
        if lv {
            Color32::from_rgb(0x8a, 0x8a, 0x30)
        } else {
            Color32::from_rgb(0x55, 0x55, 0x55)
        }
    } else if lv_resp.hovered() {
        if lv {
            Color32::from_rgb(0xff, 0xff, 0x55)
        } else {
            Color32::from_rgb(0xd8, 0xd8, 0xd8)
        }
    } else {
        lv_bg
    };
    ui.painter().rect_filled(lv_rect, CornerRadius::same(3), lv_bg);
    ui.painter().text(
        lv_rect.center(),
        Align2::CENTER_CENTER,
        "Lv",
        FontId::new(15.0, FontFamily::Proportional),
        lv_fg,
    );
    if connected && lv_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let lv_resp = lv_resp.on_hover_text("Live view (L)");
    if lv_resp.clicked() {
        app.action_toggle_liveview();
    }

    // Photo / Video tabs
    let tabs_left = lv_rect.right() + 8.0;
    let tabs_w = (rect.right() - 8.0 - tabs_left).max(0.0);
    let tw = tabs_w / 2.0;
    for (i, (label, tab)) in [("Photo", Tab::Photo), ("Video", Tab::Video)].iter().enumerate() {
        let tab_rect = Rect::from_min_size(
            Pos2::new(tabs_left + tw * i as f32, rect.top()),
            Vec2::new(tw, rect.height()),
        );
        let resp = ui.interact(tab_rect, ui.scope_id().with(("tab", i)), Sense::click());
        let active = app.tab == *tab;
        if resp.hovered() && !active {
            ui.painter()
                .rect_filled(tab_rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
        }
        let fg = if active { TAB_ACTIVE } else { TEXT_DIM };
        let g = ui.painter().layout_no_wrap(
            (*label).to_string(),
            FontId::new(13.0, FontFamily::Proportional),
            fg,
        );
        let total_w = 18.0 + 7.0 + g.size().x;
        let start_x = tab_rect.center().x - total_w / 2.0;
        let cy = tab_rect.center().y - 1.0;
        let p = ui.painter();
        let stroke = Stroke::new(1.6, fg);
        if *tab == Tab::Photo {
            // Camera outline: body + lens + top bump
            let body = Rect::from_min_size(Pos2::new(start_x, cy - 5.5), Vec2::new(18.0, 12.0));
            p.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.circle_stroke(body.center(), 3.2, Stroke::new(1.4, fg));
            p.rect_filled(
                Rect::from_min_size(Pos2::new(start_x + 5.5, cy - 8.0), Vec2::new(6.0, 2.5)),
                CornerRadius::same(1),
                fg,
            );
        } else {
            // Video camera: body + lens triangle
            let body = Rect::from_min_size(Pos2::new(start_x, cy - 5.5), Vec2::new(11.5, 12.0));
            p.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(start_x + 13.0, cy - 1.5),
                    Pos2::new(start_x + 18.0, cy - 4.5),
                    Pos2::new(start_x + 18.0, cy + 4.5),
                    Pos2::new(start_x + 13.0, cy + 1.5),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        p.galley(Pos2::new(start_x + 25.0, cy - g.size().y / 2.0), g, fg);
        if active {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(tab_rect.left(), tab_rect.bottom() - 3.0),
                    Vec2::new(tab_rect.width(), 3.0),
                ),
                0.0,
                TAB_ACTIVE,
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            app.tab = *tab;
            app.picker = None;
        }
    }
}

fn capture_row(app: &mut App, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 112.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, STRIP);

    let connected = app.connected();
    let battery_value = app
        .snap
        .as_ref()
        .and_then(|s| s.settings.get("battery"))
        .and_then(|s| s.value.as_i64());
    let recording = app.snap.as_ref().map(|s| s.recording).unwrap_or(false);
    let bulb = app.snap.as_ref().map(|s| s.bulb).unwrap_or(false);
    let cx = rect.center().x;

    // Self-timer selector (app-side countdown, like SnapBridge remote 3/5/10 s)
    let timer_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.center().y - 19.0),
        Vec2::new(64.0, 38.0),
    );
    let timer_resp = ui.interact(timer_rect, ui.scope_id().with("timer_btn"), Sense::click());
    let timer_on = app.self_timer_secs > 0;
    let timer_bg = if timer_on {
        ACCENT
    } else if timer_resp.hovered() {
        TILE_HOVER
    } else {
        TILE
    };
    let timer_fg = if timer_on { ACCENT_TEXT } else { TEXT };
    ui.painter()
        .rect_filled(timer_rect, CornerRadius::same(3), timer_bg);
    ui.painter().text(
        Pos2::new(timer_rect.center().x, timer_rect.top() + 10.5),
        Align2::CENTER_CENTER,
        "TIMER",
        FontId::new(8.5, FontFamily::Proportional),
        timer_fg,
    );
    let timer_text = if app.self_timer_secs == 0 {
        "Off".to_string()
    } else {
        format!("{}s", app.self_timer_secs)
    };
    ui.painter().text(
        Pos2::new(timer_rect.center().x, timer_rect.center().y + 5.0),
        Align2::CENTER_CENTER,
        timer_text,
        FontId::new(13.0, FontFamily::Proportional),
        timer_fg,
    );
    if timer_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let timer_tip = if app.self_timer_secs == 0 {
        "Self-timer off (click to set 3 s)".to_string()
    } else {
        format!(
            "Self-timer {} s (countdown before remote shutter); click to change",
            app.self_timer_secs
        )
    };
    if timer_resp.on_hover_text(timer_tip).clicked() {
        app.cycle_self_timer();
    }

    // AF button
    let af_center = Pos2::new(cx - 78.0, rect.center().y - 8.0);
    let af_rect = Rect::from_center_size(af_center, Vec2::new(48.0, 48.0));
    let af_resp = ui.interact(af_rect, ui.scope_id().with("af_btn"), Sense::click());
    let af_resp = af_resp.on_hover_text("Autofocus (F)");
    let (stroke_col, text_col) = if !connected {
        (Color32::from_rgb(0x5a, 0x5a, 0x5a), TEXT_OFF)
    } else if app.af_busy {
        (ACCENT, ACCENT)
    } else if app.af_ok {
        (OK, OK)
    } else {
        (Color32::from_rgb(0xd8, 0xd8, 0xd8), TEXT)
    };
    if connected && af_resp.hovered() {
        ui.painter().circle_filled(
            af_center,
            24.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter()
        .circle_stroke(af_center, 23.0, Stroke::new(2.0, stroke_col));
    ui.painter().text(
        af_center,
        Align2::CENTER_CENTER,
        "AF",
        FontId::new(13.0, FontFamily::Proportional),
        text_col,
    );
    ui.painter().text(
        Pos2::new(af_center.x, af_rect.bottom() + 12.0),
        Align2::CENTER_CENTER,
        &app.af_state,
        FontId::new(11.0, FontFamily::Proportional),
        TEXT_DIM,
    );
    if af_resp.clicked() {
        app.action_af();
    }

    // Shutter button
    let sh_center = Pos2::new(cx + 62.0, rect.center().y - 2.0);
    let sh_rect = Rect::from_center_size(sh_center, Vec2::new(64.0, 64.0));
    let sh_resp = ui.interact(sh_rect, ui.scope_id().with("shutter_btn"), Sense::click());
    let video = app.tab == Tab::Video;
    let countdown = app.timer_remaining();
    let tip = if countdown.is_some() {
        "Cancel self-timer (Space)".to_string()
    } else if video {
        if recording {
            "Stop recording (Space)".to_string()
        } else {
            "Start recording (Space)".to_string()
        }
    } else if app.self_timer_secs > 0 {
        format!("Shoot with {} s self-timer (Space)", app.self_timer_secs)
    } else {
        "Shoot (Space)".to_string()
    };
    let sh_resp = sh_resp.on_hover_text(tip);
    let hovered = connected && sh_resp.hovered();
    let (outer, inner, ring) = if connected {
        (
            if hovered {
                Color32::from_rgb(0xff, 0xff, 0xff)
            } else {
                Color32::from_rgb(0xe8, 0xe8, 0xe8)
            },
            if hovered {
                Color32::from_rgb(0xff, 0xff, 0xff)
            } else {
                Color32::from_rgb(0xf4, 0xf4, 0xf4)
            },
            Color32::from_rgb(0x9a, 0x9a, 0x9a),
        )
    } else {
        (
            Color32::from_rgb(0x6a, 0x6a, 0x6a),
            Color32::from_rgb(0x5a, 0x5a, 0x5a),
            Color32::from_rgb(0x4a, 0x4a, 0x4a),
        )
    };
    let p = ui.painter();
    p.circle_filled(sh_center, 32.0, outer);
    p.circle_filled(sh_center, 20.0, inner);
    p.circle_stroke(sh_center, 20.0, Stroke::new(2.0, ring));
    if video {
        let col = if connected {
            RECORD
        } else {
            Color32::from_rgb(0x7a, 0x40, 0x38)
        };
        if recording {
            p.rect_filled(
                Rect::from_center_size(sh_center, Vec2::new(18.0, 18.0)),
                CornerRadius::same(2),
                col,
            );
        } else {
            p.circle_filled(sh_center, 11.0, col);
        }
    } else if bulb {
        let col = if connected {
            RECORD
        } else {
            Color32::from_rgb(0x7a, 0x40, 0x38)
        };
        p.circle_filled(sh_center, 10.0, col);
    }
    if let Some(rem) = countdown {
        p.circle_filled(sh_center, 31.0, Color32::from_rgba_unmultiplied(0, 0, 0, 200));
        p.circle_stroke(sh_center, 30.0, Stroke::new(2.0, ACCENT));
        p.text(
            sh_center,
            Align2::CENTER_CENTER,
            rem.to_string(),
            FontId::new(26.0, FontFamily::Proportional),
            ACCENT,
        );
    }
    if connected && sh_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if sh_resp.clicked() {
        app.action_shoot();
    }

    // Battery indicator (top right)
    let bat_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 44.0, rect.top() + 10.0),
        Vec2::new(32.0, 16.0),
    );
    let bat_resp = ui.interact(
        bat_rect.expand(6.0),
        ui.scope_id().with("battery"),
        Sense::hover(),
    );
    let bat_value = battery_value;
    let tip = match bat_value {
        Some(pct) => format!("Battery {pct}%"),
        None => "Battery".to_string(),
    };
    let _ = bat_resp.on_hover_text(tip);
    let p = ui.painter();
    let body = Rect::from_min_size(bat_rect.min, Vec2::new(28.0, 16.0));
    p.rect_stroke(
        body,
        CornerRadius::same(2),
        Stroke::new(1.0, TEXT_DIM),
        StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_min_size(
            Pos2::new(body.right() + 1.0, body.center().y - 3.0),
            Vec2::new(3.0, 6.0),
        ),
        CornerRadius::same(1),
        TEXT_DIM,
    );
    if let Some(pct) = bat_value {
        let frac = (pct.clamp(0, 100) as f32) / 100.0;
        let inner = body.shrink(2.0);
        let fill_w = inner.width() * frac;
        let col = if pct <= 20 { WARN } else { OK };
        p.rect_filled(
            Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height())),
            CornerRadius::same(1),
            col,
        );
    }
}

fn status_bar(app: &App, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let snap = app.snap.as_ref();
    let label = |k: &str| -> String {
        snap.and_then(|s| s.settings.get(k))
            .map(|x| x.label.clone())
            .unwrap_or_else(|| "--".to_string())
    };
    let v = if app.tab == Tab::Video { "m_" } else { "" };
    let items = [
        label("mode"),
        label(&format!("{v}shutter")),
        label(&format!("{v}aperture")),
        format!("ISO {}", label(&format!("{v}iso"))),
    ];
    let font = FontId::new(14.0, FontFamily::Proportional);
    let p = ui.painter();
    let mut x = rect.left();
    for item in &items {
        let g = p.layout_no_wrap(item.clone(), font.clone(), TEXT);
        let y = rect.center().y - g.size().y / 2.0;
        p.galley(Pos2::new(x, y), g.clone(), TEXT);
        x += g.size().x + 22.0;
    }
    let activity = if snap.map(|s| s.recording).unwrap_or(false) {
        "[REC]".to_string()
    } else if snap.map(|s| s.bulb).unwrap_or(false) {
        "[BULB]".to_string()
    } else if let Some(t) = snap.and_then(|s| s.transfer.as_ref()) {
        format!("[↓ {}%]", percent(t))
    } else if snap.map(|s| s.lv).unwrap_or(false) {
        format!(
            "[{} fps]",
            crate::protocol::format_fps(snap.map(|s| s.fps).unwrap_or(0.0))
        )
    } else if app.tab == Tab::Photo {
        match snap
            .and_then(|s| s.settings.get("remaining"))
            .and_then(|s| s.value.as_i64())
        {
            Some(n) => format!("[{}]", shots_text(n)),
            None => "[--]".to_string(),
        }
    } else {
        "[--]".to_string()
    };
    let g = p.layout_no_wrap(activity, font, TEXT);
    let y = rect.center().y - g.size().y / 2.0;
    p.galley(Pos2::new(rect.right() - g.size().x, y), g, TEXT);
}

fn footer(app: &mut App, ui: &mut egui::Ui) {
    let msg = if let Some((text, _)) = &app.toast {
        text.clone()
    } else if !app.online {
        "OpenTether server is not running.".to_string()
    } else if let Some(s) = &app.snap {
        match s.status.as_str() {
            "connecting" => "Connecting to the camera…".to_string(),
            "error" => s.message.clone(),
            _ if !s.paired => "No camera paired.".to_string(),
            "connected" => format!("{} connected", s.camera.as_deref().unwrap_or("Camera")),
            _ => "Disconnected".to_string(),
        }
    } else {
        "Connecting to the bridge…".to_string()
    };
    ui.horizontal_centered(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        let status = if app.online {
            app.snap
                .as_ref()
                .map(|s| s.status.as_str())
                .unwrap_or("disconnected")
        } else {
            "error"
        };
        let color = match status {
            "connected" => OK,
            "connecting" => ACCENT,
            "error" => ERROR_DOT,
            _ => DOT_OFF,
        };
        ui.painter().circle_filled(dot_rect.center(), 4.0, color);
        ui.add(egui::Label::new(RichText::new(msg).size(12.0).color(TEXT_DIM)).truncate());
    });
}

fn section_header(ui: &mut egui::Ui, id: &str, title: &str, open: &mut bool) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgb(0x34, 0x34, 0x34)
    } else {
        BAR
    };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, bg);
    let tri_c = Pos2::new(rect.left() + 16.0, rect.center().y);
    if *open {
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(tri_c.x - 5.0, tri_c.y - 3.5),
                Pos2::new(tri_c.x + 5.0, tri_c.y - 3.5),
                Pos2::new(tri_c.x, tri_c.y + 3.5),
            ],
            Color32::from_rgb(0xdd, 0xdd, 0xdd),
            Stroke::NONE,
        ));
    } else {
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(tri_c.x - 3.5, tri_c.y - 5.0),
                Pos2::new(tri_c.x + 3.5, tri_c.y),
                Pos2::new(tri_c.x - 3.5, tri_c.y + 5.0),
            ],
            Color32::from_rgb(0xdd, 0xdd, 0xdd),
            Stroke::NONE,
        ));
    }
    let g = p.layout_no_wrap(
        title.to_string(),
        FontId::new(14.0, FontFamily::Proportional),
        TEXT,
    );
    p.galley(
        Pos2::new(rect.left() + 28.0, rect.center().y - g.size().y / 2.0),
        g,
        TEXT,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let _ = id;
    if resp.clicked() {
        *open = !*open;
    }
    *open
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(0.0));
            add(ui)
        })
        .inner
}

fn main_sections(app: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
    let snap = app.snap.clone();

    // Record Settings (camera card + destination)
    {
        let open = &mut app.sections_open[0];
        let is_open = section_header(ui, "record", "Record Settings", open);
        if is_open {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    camera_card(app, ui, snap.as_deref());
                    destination_card(app, ui, snap.as_deref());
                });
        }
    }

    // Shooting Settings (exposure + focus tiles)
    {
        let open = &mut app.sections_open[1];
        let is_open = section_header(ui, "shooting", "Shooting Settings", open);
        if is_open {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let (exposure, focus) = if app.tab == Tab::Video {
                        (TILES_VIDEO_EXPOSURE, TILES_VIDEO_FOCUS)
                    } else {
                        (TILES_PHOTO_EXPOSURE, TILES_PHOTO_FOCUS)
                    };
                    tiles_card(ui, app, exposure);
                    tiles_card(ui, app, focus);
                });
        }
    }

    // More Settings
    {
        let open = &mut app.sections_open[2];
        let is_open = section_header(ui, "more", "More Settings", open);
        if is_open {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    let defs = if app.tab == Tab::Video {
                        TILES_VIDEO_MORE
                    } else {
                        TILES_PHOTO_MORE
                    };
                    tiles_card(ui, app, defs);
                });
        }
    }

    // Transfers
    {
        let open = &mut app.sections_open[3];
        let is_open = section_header(ui, "transfers", "Transfers", open);
        if is_open {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    transfers_card(app, ui, snap.as_deref());
                });
        }
    }
}

fn camera_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgb(0x2e, 0x2e, 0x2e)
    } else {
        CARD
    };
    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    let status = snap.map(|s| s.status.as_str()).unwrap_or("disconnected");
    let paired = snap.map(|s| s.paired).unwrap_or(false);
    let dot_color = match status {
        "connected" => OK,
        "connecting" => ACCENT,
        "error" => ERROR_DOT,
        _ => DOT_OFF,
    };
    ui.painter().circle_filled(
        Pos2::new(rect.left() + 14.0 + 5.0, rect.center().y),
        5.0,
        dot_color,
    );
    let text_x = rect.left() + 36.0;
    let p = ui.painter();
    let g1 = p.layout_no_wrap(
        "Connected Camera".to_string(),
        FontId::new(12.0, FontFamily::Proportional),
        TEXT_DIM,
    );
    p.galley(Pos2::new(text_x, rect.top() + 12.0), g1, TEXT_DIM);
    let name = if paired {
        snap.and_then(|s| s.camera.clone())
            .unwrap_or_else(|| "Camera".to_string())
    } else {
        "No camera paired".to_string()
    };
    let g2 = p.layout_no_wrap(name, FontId::new(15.0, FontFamily::Proportional), TEXT);
    p.galley(Pos2::new(text_x, rect.top() + 27.0), g2, TEXT);
    let (sub, sub_col) = if !paired {
        ("Pair a camera to start".to_string(), TEXT_DIM)
    } else if status == "error" {
        (
            snap.map(|s| s.message.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| status_text(status).to_string()),
            WARN,
        )
    } else {
        (
            format!(
                "{} · {}",
                status_text(status),
                snap.and_then(|s| s.host.clone()).unwrap_or_default()
            ),
            TEXT_DIM,
        )
    };
    let g3 = p.layout_no_wrap(sub, FontId::new(12.0, FontFamily::Proportional), sub_col);
    p.galley(Pos2::new(text_x, rect.top() + 47.0), g3, sub_col);
    p.text(
        Pos2::new(rect.right() - 18.0, rect.center().y),
        Align2::CENTER_CENTER,
        "›",
        FontId::new(20.0, FontFamily::Proportional),
        TEXT_DIM,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text("Connection settings");
    if resp.clicked() {
        app.open_connection_sheet();
    }
}

fn destination_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    card(ui, |ui| {
        let destination = snap.map(|s| s.destination.as_str()).unwrap_or("both");
        ui.label(RichText::new("Destination").size(12.0).color(TEXT_DIM));
        ui.add_space(2.0);
        // Segmented control
        let width = ui.available_width();
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
        ui.painter().rect_filled(row_rect, CornerRadius::same(3), RAISED);
        let inner = row_rect.shrink(3.0);
        let half = (inner.width() - 3.0) / 2.0;
        for (i, (label, value)) in [("Computer + Card", "both"), ("Card only", "card")]
            .iter()
            .enumerate()
        {
            let r = Rect::from_min_size(
                Pos2::new(inner.left() + (half + 3.0) * i as f32, inner.top()),
                Vec2::new(half, inner.height()),
            );
            let resp = ui.interact(r, ui.scope_id().with(("dest", i)), Sense::click());
            let on = destination == *value;
            if on {
                ui.painter().rect_filled(r, CornerRadius::same(3), ACCENT);
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(r, CornerRadius::same(3), Color32::from_rgb(0x4a, 0x4a, 0x4a));
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(13.0, FontFamily::Proportional),
                if on { ACCENT_TEXT } else { TEXT },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && !on {
                app.action_destination(json!({ "destination": value }));
            }
        }
        ui.add_space(4.0);
        // Folder row
        let folder = snap.map(|s| s.folder.clone()).unwrap_or_default();
        let width = ui.available_width();
        ui.horizontal(|ui| {
            let btn_w = 74.0;
            let path_w = (width - btn_w - 10.0).max(40.0);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(path_w, 30.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(3), RAISED);
            let g = ui.painter().layout(
                folder.clone(),
                FontId::new(12.0, FontFamily::Proportional),
                TEXT_DIM,
                path_w - 16.0,
            );
            let clipped = ui.painter().with_clip_rect(r.shrink2(Vec2::new(8.0, 0.0)));
            clipped.galley(
                Pos2::new(r.left() + 8.0, r.center().y - g.size().y / 2.0),
                g,
                TEXT_DIM,
            );
            let _ = resp.on_hover_text(folder.clone());
            if small_button(ui, "Browse", true).clicked() {
                app.action_browse();
            }
        });
        ui.add_space(2.0);
        let lv_transfer = snap.map(|s| s.lv_during_transfer).unwrap_or(false);
        let (_resp, toggled) = checkbox_row(ui, lv_transfer, "Keep live view running while transferring");
        if let Some(new_val) = toggled {
            app.action_destination(json!({ "lv_during_transfer": if new_val { 1 } else { 0 } }));
        }
        let jpeg_only = snap.map(|s| s.send_jpeg_only).unwrap_or(true);
        let (resp, toggled) = checkbox_row(ui, jpeg_only, "Camera Auto send is set to JPEG only");
        let _ = resp
            .on_hover_text("Match the camera's Connect to PC → Options → Auto send → Send file as setting");
        if let Some(new_val) = toggled {
            app.action_destination(json!({ "send_jpeg_only": if new_val { 1 } else { 0 } }));
        }
    });
}

fn tiles_card(ui: &mut egui::Ui, app: &mut App, defs: &[TileDef]) {
    card(ui, |ui| {
        let width = ui.available_width();
        let cols = 5usize;
        let gap_x = ((width - TILE_SIZE * cols as f32) / (cols as f32 - 1.0)).max(0.0);
        for row in defs.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap_x;
                for def in row {
                    tile_widget(ui, app, def);
                }
            });
            ui.add_space(TILE_GAP_Y - 6.0);
        }
    });
}

fn tile_widget(ui: &mut egui::Ui, app: &mut App, def: &TileDef) {
    let setting = app.snap.as_ref().and_then(|s| s.settings.get(def.key)).cloned();
    let usable = setting
        .as_ref()
        .map(|s| s.writable && s.options.len() > 1)
        .unwrap_or(false);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(TILE_SIZE, TILE_SIZE), Sense::click());
    let bg = if !usable {
        TILE_OFF
    } else if resp.hovered() {
        TILE_HOVER
    } else {
        TILE
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), bg);
    let fg = if usable { TEXT } else { TEXT_OFF };
    match &setting {
        None => {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "--",
                FontId::new(15.0, FontFamily::Proportional),
                fg,
            );
        }
        Some(s) => {
            let label = if def.kind == TileKind::Iso && app.auto_iso_on() {
                "AUTO".to_string()
            } else {
                s.label.clone()
            };
            if def.kind == TileKind::Mode {
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    &label,
                    FontId::new(26.0, FontFamily::Proportional),
                    fg,
                );
            } else {
                let val_size = if label.chars().count() > 7 {
                    11.0
                } else if label.chars().count() > 5 {
                    13.0
                } else {
                    15.0
                };
                let has_cap = !def.cap.is_empty();
                let cap_g = if has_cap {
                    Some(p.layout_no_wrap(
                        def.cap.to_string(),
                        FontId::new(10.0, FontFamily::Proportional),
                        fg,
                    ))
                } else {
                    None
                };
                let val_g = p.layout_no_wrap(label, FontId::new(val_size, FontFamily::Proportional), fg);
                let cap_h = cap_g.as_ref().map(|g| g.size().y).unwrap_or(0.0);
                let total = cap_h + val_g.size().y;
                let start_y = rect.center().y - total / 2.0;
                if let Some(g) = cap_g {
                    p.galley(Pos2::new(rect.center().x - g.size().x / 2.0, start_y), g, fg);
                }
                p.galley(
                    Pos2::new(rect.center().x - val_g.size().x / 2.0, start_y + cap_h),
                    val_g,
                    fg,
                );
            }
        }
    }
    let tip = match &setting {
        Some(s) => {
            if usable {
                format!("{}: {}", s.title, s.label)
            } else {
                format!("{}: {} (set on the camera)", s.title, s.label)
            }
        }
        None => "Not available".to_string(),
    };
    if usable && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tip);
    if usable && resp.clicked() {
        let already = app.picker.as_ref().map(|p| p.key == def.key).unwrap_or(false);
        if already {
            app.picker = None;
        } else {
            app.picker = Some(PickerState {
                key: def.key.to_string(),
                anchor_bottom: rect.bottom(),
                opened_at: crate::clock::now_ms(),
                slider_value: None,
            });
        }
    }
}

fn transfers_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    card(ui, |ui| {
        let Some(s) = snap else {
            return;
        };
        if let Some(t) = &s.transfer {
            let width = ui.available_width();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new((width - 118.0).max(60.0), 24.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(egui::Label::new(RichText::new(&t.name).size(15.0).strong()).truncate());
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}% · {} MB/s", percent(t), t.speed))
                            .size(12.0)
                            .color(TEXT_DIM),
                    );
                });
            });
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(2), RAISED);
            let frac = if t.size > 0 {
                (t.done as f32 / t.size as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height())),
                CornerRadius::same(2),
                ACCENT,
            );
            ui.add_space(6.0);
        }
        for item in &s.recent {
            let width = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(3), RAISED);
            }
            let p = ui.painter();
            let name = p.layout_no_wrap(
                item.name.clone(),
                FontId::new(13.0, FontFamily::Proportional),
                TEXT,
            );
            p.galley(
                Pos2::new(rect.left() + 8.0, rect.center().y - name.size().y / 2.0),
                name,
                TEXT,
            );
            let meta_text = format!("{} · {}", fmt_size(item.size), item.time);
            let meta = p.layout_no_wrap(meta_text, FontId::new(12.0, FontFamily::Proportional), TEXT_DIM);
            p.galley(
                Pos2::new(
                    rect.right() - 8.0 - meta.size().x,
                    rect.center().y - meta.size().y / 2.0,
                ),
                meta,
                TEXT_DIM,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let resp = resp.on_hover_text(format!("Open {}", item.name));
            if resp.clicked() {
                let name = item.name.clone();
                app.action_open_photo(&name);
            }
        }
        ui.add_space(4.0);
        let hint = if s.destination == "card" {
            "Card only: photos stay on the camera.".to_string()
        } else if !s.recent.is_empty() || s.transfer.is_some() {
            format!(
                "{}{}",
                if s.queued > 0 {
                    format!("{} waiting · ", s.queued)
                } else {
                    String::new()
                },
                "Saved to the destination folder"
            )
        } else {
            "Shots taken on the camera arrive here when its Auto send is on.".to_string()
        };
        let width = ui.available_width();
        ui.horizontal(|ui| {
            let btn_w = 88.0;
            let hint_w = (width - btn_w - 10.0).max(40.0);
            ui.allocate_ui_with_layout(
                Vec2::new(hint_w, 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(TEXT_DIM)).truncate());
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if small_button(ui, "Open folder", true).clicked() {
                    app.action_open_folder();
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Picker flyout
// ---------------------------------------------------------------------------

fn show_picker(app: &mut App, ctx: &egui::Context) {
    let Some(picker) = app.picker.as_ref() else { return };
    let key = picker.key.clone();
    let anchor_bottom = picker.anchor_bottom;
    let opened_at = picker.opened_at;
    let Some(snap) = app.snap.clone() else {
        app.picker = None;
        return;
    };
    let Some(setting) = snap.settings.get(&key).cloned() else {
        app.picker = None;
        return;
    };
    if setting.options.is_empty() {
        app.picker = None;
        return;
    }
    let n = setting.options.len();
    let long = n > 12;
    let current_idx = setting
        .options
        .iter()
        .position(|o| o.value == setting.value)
        .unwrap_or(0);
    // Clear local slider drag once the camera echoed the value.
    if let Some(sel) = app.picker.as_ref().and_then(|p| p.slider_value) {
        if sel < n && setting.options[sel].value == setting.value {
            if let Some(p) = app.picker.as_mut() {
                p.slider_value = None;
            }
        }
    }
    let screen = ctx.content_rect();
    let x = screen.left() + 10.0;
    let width = (screen.width() - 20.0).max(200.0);
    let extras = if key == "iso" && snap.settings.get("iso_auto").map(|s| s.writable).unwrap_or(false) {
        30.0
    } else {
        0.0
    };
    let est_h = if long {
        150.0 + extras
    } else {
        let rows = (n + 3) / 4;
        rows as f32 * (TILE_SIZE + 14.0) + 54.0 + extras
    };
    let mut top = anchor_bottom + 10.0;
    if top + est_h > screen.bottom() - 10.0 {
        top = anchor_bottom - est_h - 10.0;
    }
    let top = top.clamp(10.0, (screen.bottom() - est_h - 10.0).max(10.0));

    let mut close = false;
    let mut set_request: Option<(String, serde_json::Value)> = None;
    let area = egui::Area::new(egui::Id::unique("picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, top))
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::Frame::new()
                .fill(FLYOUT_BG)
                .stroke(Stroke::new(2.0, FLYOUT_BORDER))
                .corner_radius(CornerRadius::same(3))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 30,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 180),
                })
                .inner_margin(Margin {
                    left: 18,
                    right: 18,
                    top: 14,
                    bottom: 16,
                })
                .show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    ui.horizontal(|ui| {
                        let g = ui.painter().layout_no_wrap(
                            setting.title.clone(),
                            FontId::new(14.0, FontFamily::Proportional),
                            TEXT,
                        );
                        let h = g.size().y.max(26.0);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(ui.available_width() - 32.0, h), Sense::hover());
                        ui.painter().galley(
                            Pos2::new(rect.left(), rect.center().y - g.size().y / 2.0),
                            g,
                            TEXT,
                        );
                        if ui
                            .add(egui::Button::new(RichText::new("×").size(20.0)).frame(false))
                            .on_hover_text("Close (Esc)")
                            .clicked()
                        {
                            close = true;
                        }
                    });
                    ui.add_space(6.0);
                    if long {
                        ui.horizontal(|ui| {
                            let step_btn = |ui: &mut egui::Ui, label: &str, enabled: bool| -> bool {
                                square_button(ui, label, enabled, false, Vec2::new(38.0, 36.0)).clicked()
                            };
                            if step_btn(ui, "-5", current_idx >= 5) {
                                let target = current_idx.saturating_sub(5);
                                set_request = Some((key.clone(), setting.options[target].value.to_json()));
                            }
                            if step_btn(ui, "-1", current_idx > 0) {
                                let target = current_idx - 1;
                                set_request = Some((key.clone(), setting.options[target].value.to_json()));
                            }
                            let local = app.picker.as_ref().and_then(|p| p.slider_value);
                            let shown = local
                                .and_then(|i| setting.options.get(i))
                                .map(|o| o.label.clone())
                                .unwrap_or_else(|| setting.label.clone());
                            let avail = ui.available_width();
                            ui.allocate_ui_with_layout(
                                Vec2::new((avail - 96.0).max(60.0), 36.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    ui.add(egui::Label::new(RichText::new(shown).size(20.0)).truncate());
                                },
                            );
                            if step_btn(ui, "+1", current_idx + 1 < n) {
                                let target = current_idx + 1;
                                set_request = Some((key.clone(), setting.options[target].value.to_json()));
                            }
                            if step_btn(ui, "+5", current_idx + 5 < n) {
                                let target = current_idx + 5;
                                set_request = Some((key.clone(), setting.options[target].value.to_json()));
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&setting.options[0].label)
                                    .size(12.0)
                                    .color(TEXT_DIM),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(&setting.options[n - 1].label)
                                        .size(12.0)
                                        .color(TEXT_DIM),
                                );
                            });
                        });
                        let local = app.picker.as_ref().and_then(|p| p.slider_value);
                        let mut idx_val = local.unwrap_or(current_idx) as f32;
                        let resp = ui.add(
                            egui::Slider::new(&mut idx_val, 0.0..=(n - 1) as f32)
                                .step_by(1.0)
                                .show_value(false),
                        );
                        if resp.changed() || resp.dragged() {
                            let idx = (idx_val.round() as usize).min(n - 1);
                            if let Some(p) = app.picker.as_mut() {
                                p.slider_value = Some(idx);
                            }
                        }
                        let chosen = app
                            .picker
                            .as_ref()
                            .and_then(|p| p.slider_value)
                            .unwrap_or(current_idx);
                        if (resp.drag_stopped() || (resp.changed() && !resp.dragged()))
                            && chosen != current_idx
                        {
                            set_request = Some((key.clone(), setting.options[chosen].value.to_json()));
                        }
                    } else {
                        let cols = 4usize;
                        let inner_w = width - 36.0;
                        let gap = ((inner_w - TILE_SIZE * cols as f32) / (cols as f32 - 1.0)).max(0.0);
                        for (ri, row) in setting.options.chunks(cols).enumerate() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for (ci, opt) in row.iter().enumerate() {
                                    let gidx = ri * cols + ci;
                                    let (rect, resp) = ui
                                        .allocate_exact_size(Vec2::new(TILE_SIZE, TILE_SIZE), Sense::click());
                                    let on = gidx == current_idx;
                                    let bg = if on {
                                        ACCENT
                                    } else if resp.hovered() {
                                        TILE_HOVER
                                    } else {
                                        TILE
                                    };
                                    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
                                    let fg = if on { ACCENT_TEXT } else { TEXT };
                                    let size = if opt.label.chars().count() > 6 { 13.0 } else { 15.0 };
                                    let g = ui.painter().layout(
                                        opt.label.clone(),
                                        FontId::new(size, FontFamily::Proportional),
                                        fg,
                                        TILE_SIZE - 4.0,
                                    );
                                    let gh = g.size().y;
                                    ui.painter().galley(
                                        Pos2::new(
                                            rect.center().x - g.size().x / 2.0,
                                            rect.center().y - gh / 2.0,
                                        ),
                                        g,
                                        fg,
                                    );
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    let resp = resp.on_hover_text(&opt.label);
                                    if resp.clicked() && !on {
                                        set_request = Some((key.clone(), opt.value.to_json()));
                                    }
                                }
                            });
                            ui.add_space(14.0);
                        }
                    }
                    if key == "iso" {
                        if let Some(auto) = snap.settings.get("iso_auto") {
                            if auto.writable {
                                let checked = auto.value.as_i64() == Some(1);
                                let mut text = "Auto ISO sensitivity control".to_string();
                                if let Some(max) = snap.settings.get("iso_auto_max") {
                                    text.push_str(&format!(" · max {}", max.label));
                                }
                                let (_resp, toggled) = checkbox_row(ui, checked, &text);
                                if let Some(new_val) = toggled {
                                    set_request =
                                        Some(("iso_auto".to_string(), json!(if new_val { 1 } else { 0 })));
                                }
                            }
                        }
                    }
                });
        });
    let picker_rect = area.response.rect;
    if let Some((k, v)) = set_request {
        app.action_set(&k, v);
    }
    if close {
        app.picker = None;
        return;
    }
    // Click outside closes the flyout (unless it just opened or another tile was clicked).
    let clicked_outside = ctx.input(|i| {
        i.pointer
            .primary_clicked()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if let Some(pos) = clicked_outside {
        if !picker_rect.contains(pos) && crate::clock::now_ms() - opened_at > 30.0 {
            let new_picker_recent = app
                .picker
                .as_ref()
                .map(|p| crate::clock::now_ms() - p.opened_at < 80.0)
                .unwrap_or(false);
            if !new_picker_recent {
                app.picker = None;
            }
        }
    }
}

impl App {
    pub fn show_help(&mut self, ctx: &egui::Context, kind: HelpKind) {
        let mut close = false;
        let title = match kind {
            HelpKind::Shortcuts => "Keyboard shortcuts",
            HelpKind::About => "About OpenTether",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                match kind {
                    HelpKind::Shortcuts => {
                        let rows = [
                            ("Space", "Shoot / record"),
                            ("F", "Autofocus (again to cancel)"),
                            ("L", "Live view on/off"),
                            (
                                "H / G / Z / I",
                                "Live view overlays: histogram / grid / highlight warning / info",
                            ),
                            ("A", "AE lock (live view)"),
                            ("[ / ]", "Manual focus step − / + (live view)"),
                            ("Esc", "Close a panel"),
                        ];
                        egui::Grid::new("shortcut_grid")
                            .num_columns(2)
                            .spacing([14.0, 8.0])
                            .show(ui, |ui| {
                                for (key, desc) in rows {
                                    ui.label(
                                        RichText::new(key)
                                            .size(11.0)
                                            .strong()
                                            .color(TEXT)
                                            .background_color(RAISED),
                                    );
                                    ui.label(RichText::new(desc).size(12.0).color(TEXT_SOFT));
                                    ui.end_row();
                                }
                            });
                    }
                    HelpKind::About => {
                        ui.label(
                            RichText::new(
                                "Open-source wireless tethering for cameras that speak PTP/IP.\n\
                                 Not affiliated with or endorsed by Nikon.",
                            )
                            .size(12.0)
                            .color(TEXT_SOFT),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("MIT License.").size(12.0).color(TEXT_SOFT));
                    }
                }
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        if close {
            self.help = None;
        }
    }
}

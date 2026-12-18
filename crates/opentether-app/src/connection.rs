//! Connection sheet: status, discovered cameras, pairing instructions, manual IP, diagnostics.

use crate::app::App;
use crate::panel::status_text;
use crate::protocol::{fmt_gb, format_objects, Snapshot};
use crate::theme::*;
use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Vec2};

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

pub fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    parts.iter().all(|p| {
        !p.is_empty()
            && p.len() <= 3
            && p.chars().all(|c| c.is_ascii_digit())
            && p.parse::<u32>().map(|n| n <= 255).unwrap_or(false)
    })
}

pub fn connection_sheet(app: &mut App, ui: &mut egui::Ui) {
    let snap = app.snap.clone();
    let width = ui.available_width();

    // Header
    let (head_rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::hover());
    ui.painter().rect_filled(head_rect, 0.0, BAR);
    let g = ui.painter().layout_no_wrap(
        "Connection".to_string(),
        FontId::new(14.0, egui::FontFamily::Proportional),
        TEXT,
    );
    ui.painter().galley(
        egui::Pos2::new(head_rect.left() + 12.0, head_rect.center().y - g.size().y / 2.0),
        g,
        TEXT,
    );
    let paired = snap.as_ref().map(|s| s.paired).unwrap_or(false);
    if paired {
        let close_rect = egui::Rect::from_min_size(
            egui::Pos2::new(head_rect.right() - 36.0, head_rect.top() + 3.0),
            Vec2::new(30.0, 30.0),
        );
        let resp = ui.interact(
            close_rect,
            ui.scope_id().with("sheet_close"),
            egui::Sense::click(),
        );
        let resp = resp.on_hover_text("Close (Esc)");
        if resp.hovered() {
            ui.painter().rect_filled(
                close_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.painter().text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            FontId::new(22.0, egui::FontFamily::Proportional),
            TEXT,
        );
        if resp.clicked() {
            app.sheet_open = false;
        }
    }

    egui::Frame::new()
        .inner_margin(Margin::symmetric(6, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 4.0).max(100.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    status_card(app, ui, snap.as_deref());
                    cameras_card(app, ui, snap.as_deref());
                    pairing_card(ui);
                    ip_card(app, ui);
                    sleep_card(app, ui, snap.as_deref());
                    diagnostics_card(app, ui, snap.as_deref());
                    ui.add_space(8.0);
                });
        });
}

fn status_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    let status = snap.map(|s| s.status.as_str()).unwrap_or("disconnected");
    let paired = snap.map(|s| s.paired).unwrap_or(false);
    let camera = snap.and_then(|s| s.camera.clone());
    let host = snap.and_then(|s| s.host.clone());
    let message = snap.map(|s| s.message.clone()).unwrap_or_default();
    let live = status == "connected" || status == "connecting";
    let confirm = app.confirm_forget;
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
            let color = match status {
                "connected" => OK,
                "connecting" => ACCENT,
                "error" => ERROR_DOT,
                _ => DOT_OFF,
            };
            ui.painter().circle_filled(dot_rect.center(), 5.0, color);
            ui.vertical(|ui| {
                let title = if paired {
                    format!(
                        "{} · {}",
                        camera.as_deref().unwrap_or("Camera"),
                        status_text(status)
                    )
                } else {
                    "No camera paired yet".to_string()
                };
                ui.label(RichText::new(title).size(15.0).strong());
                let sub = if !paired {
                    "Pair a camera below to get started.".to_string()
                } else if status == "error" {
                    message
                } else {
                    host.clone().unwrap_or_default()
                };
                ui.label(RichText::new(sub).size(12.0).color(TEXT_DIM));
            });
        });
        ui.add_space(8.0);
        if confirm {
            ui.label(
                RichText::new("Forget this camera? You will need to pair it again.")
                    .size(12.0)
                    .color(TEXT_SOFT),
            );
            ui.horizontal(|ui| {
                if primary_button(ui, "Forget", true).clicked() {
                    app.action_forget();
                }
                if small_button(ui, "Cancel", true).clicked() {
                    app.confirm_forget = false;
                }
            });
        } else {
            ui.horizontal(|ui| {
                let label = if live { "Disconnect" } else { "Connect" };
                if small_button(ui, label, paired).clicked() {
                    if live {
                        app.action_disconnect();
                    } else {
                        app.action_connect();
                    }
                }
                if small_button(ui, "Forget camera", paired).clicked() {
                    app.confirm_forget = true;
                }
            });
        }
    });
}

fn cameras_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    let cameras = app.cameras.clone();
    let status = snap.map(|s| s.status.as_str()).unwrap_or("disconnected");
    let pair_busy = app.pair_busy.clone();
    card(ui, |ui| {
        ui.label(
            RichText::new("Cameras on this network")
                .size(12.0)
                .color(TEXT_DIM),
        );
        if cameras.is_empty() {
            ui.label(
                RichText::new(
                    "Searching… Turn on the camera's Wi-Fi (Connect to PC → Wi-Fi connection) and join the same network as this computer.",
                )
                .size(12.0)
                .color(TEXT_DIM),
            );
            return;
        }
        let mut link_local = false;
        for cam in &cameras {
            if cam.link_local {
                link_local = true;
            }
            egui::Frame::new()
                .fill(ROW)
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    let width = ui.available_width();
                    ui.horizontal(|ui| {
                        let btn_area = 92.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new((width - btn_area).max(80.0), 34.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&cam.name).size(14.0));
                                    ui.label(RichText::new(&cam.host).size(12.0).color(TEXT_DIM));
                                });
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let waiting = cam.apps.as_deref() == Some("PAIR");
                            if waiting {
                                let busy = pair_busy.as_deref() == Some(cam.host.as_str());
                                let label = if busy { "Pairing…" } else { "Pair" };
                                if primary_button(ui, label, !busy).clicked() {
                                    let host = cam.host.clone();
                                    app.action_pair(&host);
                                }
                            } else if !(cam.current && status == "connected") {
                                if small_button(ui, "Connect", true).clicked() {
                                    let host = cam.host.clone();
                                    app.action_use(&host);
                                }
                            }
                            if cam.link_local {
                                chip(ui, "No IP address", CHIP_WARN_BG, CHIP_WARN_FG);
                            } else if waiting {
                                chip(ui, "Waiting to pair", ACCENT, ACCENT_TEXT);
                            } else if cam.paired {
                                chip(ui, "Paired", CHIP_OK_BG, CHIP_OK_FG);
                            } else {
                                chip(ui, "Ready", CHIP_BG, TEXT);
                            }
                        });
                    });
                });
        }
        if link_local {
            ui.label(
                RichText::new(
                    "A camera with a 169.254.x address got no IP from the router. In its connection wizard choose Enter manually and give it a free address with the same first three numbers as this computer.",
                )
                .size(12.0)
                .color(TEXT_DIM),
            );
        }
    });
}

fn pairing_card(ui: &mut egui::Ui) {
    card(ui, |ui| {
        ui.label(RichText::new("Pair a new camera").size(12.0).color(TEXT_DIM));
        ui.add_space(2.0);
        let steps = [
            "1. On the camera: Connect to PC → Network settings → Create profile → Connection wizard, and join the same Wi-Fi as this computer.",
            "2. When it waits for the computer, it appears above as Waiting to pair.",
            "3. Press Pair. The camera remembers this computer from then on.",
        ];
        for step in steps {
            ui.label(RichText::new(step).size(12.0).color(TEXT_SOFT));
        }
    });
}

fn ip_card(app: &mut App, ui: &mut egui::Ui) {
    let mut submit = false;
    card(ui, |ui| {
        ui.label(RichText::new("Connect by IP address").size(12.0).color(TEXT_DIM));
        ui.add_space(2.0);
        let width = ui.available_width();
        ui.horizontal(|ui| {
            let field = egui::TextEdit::singleline(&mut app.ip_input)
                .hint_text("e.g. 192.168.1.60")
                .desired_width((width - 88.0).max(80.0))
                .background_color(RAISED)
                .text_color(TEXT)
                .margin(Margin::symmetric(8, 6));
            let resp = ui.add(field);
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            if small_button(ui, "Connect", true).clicked() {
                submit = true;
            }
        });
        ui.label(
            RichText::new("For a camera already paired with this computer.")
                .size(12.0)
                .color(TEXT_DIM),
        );
    });
    if submit {
        let ip = app.ip_input.trim().to_string();
        if is_ipv4(&ip) {
            app.action_use(&ip);
        } else {
            app.notify("Enter an IPv4 address such as 192.168.1.60.");
        }
    }
}

fn sleep_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    let keep = snap.map(|s| s.keep_awake).unwrap_or(true);
    let mut toggled = None;
    card(ui, |ui| {
        ui.label(RichText::new("Camera sleep").size(12.0).color(TEXT_DIM));
        ui.add_space(2.0);
        let (resp, t) = checkbox_row(ui, keep, "Keep camera awake while connected");
        let _ =
            resp.on_hover_text("Sends a small heartbeat to the camera every 10 s while the session is open");
        toggled = t;
        ui.label(
            RichText::new(
                "Recommended: on the camera set Custom Settings → C3 Power off delay → Standby timer to No limit. When OpenTether is closed the camera may still sleep after its own timer expires.",
            )
            .size(11.5)
            .color(TEXT_DIM),
        );
    });
    if let Some(new_val) = toggled {
        app.action_keep_awake(new_val);
    }
}

fn diagnostics_card(app: &mut App, ui: &mut egui::Ui, snap: Option<&Snapshot>) {
    let diag = app.diagnostics.clone();
    let storage = snap.and_then(|s| s.storage.clone());
    let mut service_toggle: Option<bool> = None;
    card(ui, |ui| {
        ui.label(RichText::new("Diagnostics").size(12.0).color(TEXT_DIM));
        let Some(d) = diag else {
            ui.label(RichText::new("Reading…").size(12.0).color(TEXT_DIM));
            return;
        };
        diag_row(
            ui,
            "This computer",
            d.local_ip.as_deref().unwrap_or("No network"),
            if d.local_ip.is_some() { TEXT } else { WARN },
            "",
        );
        if let Some(host) = &d.camera_host {
            diag_row(
                ui,
                "Camera address",
                host,
                if host.starts_with("169.254.") { WARN } else { TEXT },
                "",
            );
        }
        if let Some(reach) = d.camera_reachable {
            if reach {
                diag_row(ui, "Camera reachable", "Yes", OK_LIGHT, "");
            } else {
                diag_row(ui, "Camera reachable", "No — is its Wi-Fi on?", WARN, "");
            }
        }
        if d.same_subnet == Some(false) {
            diag_row(
                ui,
                "Same network",
                "No — camera and computer are on different networks",
                WARN,
                "",
            );
        }
        if let Some(st) = &storage {
            let value = if st.label.is_empty() {
                "Storage"
            } else {
                st.label.as_str()
            };
            let mut extra = format!("{} free", fmt_gb(st.free_bytes));
            if let Some(objs) = st.objects {
                extra.push_str(&format!(" · {} files", format_objects(objs)));
            }
            let tone = if st.free_bytes < 500_000_000 { WARN } else { TEXT };
            diag_row(ui, "Card", value, tone, &extra);
        }
        if d.nikon_service != "absent" {
            let running = d.nikon_service == "running";
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(124.0, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(RichText::new("Nikon transfer service").size(12.0).color(TEXT_DIM));
                    },
                );
                ui.label(
                    RichText::new(if running {
                        "Running — holds the camera"
                    } else {
                        "Paused"
                    })
                    .size(12.0)
                    .color(if running { WARN } else { OK_LIGHT }),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_button(ui, if running { "Pause" } else { "Resume" }, true).clicked() {
                        service_toggle = Some(!running);
                    }
                });
            });
        }
    });
    if let Some(running) = service_toggle {
        app.action_vendor_service(running);
    }
}

fn diag_row(ui: &mut egui::Ui, key: &str, value: &str, value_color: egui::Color32, extra: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(124.0, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(key).size(12.0).color(TEXT_DIM));
            },
        );
        ui.label(RichText::new(value).size(12.0).color(value_color));
        if !extra.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(extra).size(12.0).color(TEXT_DIM));
            });
        }
    });
}

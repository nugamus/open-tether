//! OpenTether visual theme: compact dark tethering-panel palette and egui widgets.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
pub const CARD: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
pub const BAR: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x2d);
pub const STRIP: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const RAISED: Color32 = Color32::from_rgb(0x3d, 0x3d, 0x3d);
pub const ROW: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
pub const TILE: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);
pub const TILE_HOVER: Color32 = Color32::from_rgb(0x63, 0x63, 0x63);
pub const TILE_OFF: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
pub const LINE: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4a);
pub const STATUS_BG: Color32 = Color32::BLACK;

pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xa3, 0xa3, 0xa3);
pub const TEXT_OFF: Color32 = Color32::from_rgb(0x70, 0x70, 0x70);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xd0, 0xd0, 0xd0);

pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0xff, 0x00);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
pub const TAB_ACTIVE: Color32 = Color32::from_rgb(0xc4, 0xc4, 0x3a);
pub const OK: Color32 = Color32::from_rgb(0x7b, 0xd1, 0x3a);
pub const OK_LIGHT: Color32 = Color32::from_rgb(0x9f, 0xe0, 0x7a);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xb3, 0x5c);
pub const RECORD: Color32 = Color32::from_rgb(0xff, 0x2a, 0x12);
pub const ERROR_DOT: Color32 = Color32::from_rgb(0xff, 0x6b, 0x4a);
pub const DOT_OFF: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);
pub const FLYOUT_BORDER: Color32 = Color32::from_rgb(0xc8, 0xc8, 0xc8);
pub const FLYOUT_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const CHIP_BG: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
pub const CHIP_OK_BG: Color32 = Color32::from_rgb(0x2f, 0x5a, 0x1f);
pub const CHIP_OK_FG: Color32 = Color32::from_rgb(0xc9, 0xf2, 0xb0);
pub const CHIP_WARN_BG: Color32 = Color32::from_rgb(0x6a, 0x3a, 0x1a);
pub const CHIP_WARN_FG: Color32 = Color32::from_rgb(0xff, 0xd2, 0xb0);

pub const TILE_SIZE: f32 = 60.0;
pub const TILE_GAP_Y: f32 = 14.0;

fn widget(bg: Color32, fg: Color32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::NONE,
        corner_radius: CornerRadius::same(3),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    }
}

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.window_corner_radius = CornerRadius::same(3);
    visuals.menu_corner_radius = CornerRadius::same(0);
    visuals.extreme_bg_color = RAISED;
    visuals.faint_bg_color = CARD;
    visuals.text_edit_bg_color = Some(RAISED);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = ERROR_DOT;
    visuals.widgets.noninteractive = widget(CARD, TEXT);
    visuals.widgets.inactive = widget(TILE, TEXT);
    visuals.widgets.hovered = widget(TILE_HOVER, TEXT);
    visuals.widgets.active = widget(TILE_HOVER, TEXT);
    visuals.widgets.open = widget(TILE_HOVER, TEXT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::new(13.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::new(15.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace));
        style.spacing.button_padding = egui::vec2(8.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.scroll.bar_width = 8.0;
    });
}

/// Small rounded button ("small" in CSS: 30px tall, 12px horizontal padding).
pub fn small_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), TEXT);
    let size = egui::vec2(g.size().x + 24.0, 30.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (bg, fg, stroke) = if !enabled {
        (TILE_OFF, TEXT_OFF, Stroke::NONE)
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0x4a, 0x4a, 0x4a), TEXT, Stroke::NONE)
    } else if resp.hovered() {
        (TILE_HOVER, TEXT, Stroke::NONE)
    } else {
        (TILE, TEXT, Stroke::NONE)
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), bg);
    if stroke != Stroke::NONE {
        p.rect_stroke(rect, CornerRadius::same(3), stroke, egui::StrokeKind::Inside);
    }
    let g = p.layout_no_wrap(label.to_string(), FontId::proportional(12.0), fg);
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x / 2.0,
            rect.center().y - g.size().y / 2.0,
        ),
        g,
        fg,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), ACCENT_TEXT);
    let size = egui::vec2(g.size().x + 28.0, 30.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (bg, fg) = if !enabled {
        (TILE_OFF, TEXT_OFF)
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0xd8, 0xd8, 0x00), ACCENT_TEXT)
    } else if resp.hovered() {
        (Color32::from_rgb(0xff, 0xff, 0x55), ACCENT_TEXT)
    } else {
        (ACCENT, ACCENT_TEXT)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), fg);
    ui.painter().galley(
        egui::pos2(
            rect.center().x - g.size().x / 2.0,
            rect.center().y - g.size().y / 2.0,
        ),
        g,
        fg,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Square tile-style button used by picker steppers.
pub fn square_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    selected: bool,
    min_size: egui::Vec2,
) -> egui::Response {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), TEXT);
    let size = egui::vec2(
        min_size.x.max(g.size().x + 12.0),
        min_size.y.max(g.size().y + 8.0),
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (bg, fg) = if !enabled {
        (TILE_OFF, TEXT_OFF)
    } else if selected {
        (ACCENT, ACCENT_TEXT)
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0x4a, 0x4a, 0x4a), TEXT)
    } else if resp.hovered() {
        (TILE_HOVER, TEXT)
    } else {
        (TILE, TEXT)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), fg);
    ui.painter().galley(
        egui::pos2(
            rect.center().x - g.size().x / 2.0,
            rect.center().y - g.size().y / 2.0,
        ),
        g,
        fg,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Checkbox row with an accent-yellow check box.
/// Returns `(response, new_value)`; `new_value` is `None` if not clicked this frame.
pub fn checkbox_row(ui: &mut egui::Ui, checked: bool, label: &str) -> (egui::Response, Option<bool>) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::click());
    let p = ui.painter();
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 1.0, rect.center().y - 7.0),
        egui::vec2(14.0, 14.0),
    );
    let stroke = if resp.hovered() && !checked {
        Stroke::new(1.0, ACCENT)
    } else if checked {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::new(1.0, LINE)
    };
    if checked {
        p.rect_filled(box_rect, CornerRadius::same(2), ACCENT);
    } else {
        p.rect_filled(box_rect, CornerRadius::same(2), RAISED);
    }
    p.rect_stroke(box_rect, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    if checked {
        let c = box_rect.center();
        p.line_segment(
            [egui::pos2(c.x - 4.0, c.y), egui::pos2(c.x - 1.0, c.y + 3.0)],
            Stroke::new(2.0, ACCENT_TEXT),
        );
        p.line_segment(
            [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.0, c.y - 3.0)],
            Stroke::new(2.0, ACCENT_TEXT),
        );
    }
    let fg = if resp.hovered() { TEXT } else { TEXT_DIM };
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), fg);
    ui.painter().galley(
        egui::pos2(box_rect.right() + 8.0, rect.center().y - g.size().y / 2.0),
        g,
        fg,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    (resp, if clicked { Some(!checked) } else { None })
}

pub fn chip(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(11.0), fg);
    let pad = egui::vec2(7.0, 3.0);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

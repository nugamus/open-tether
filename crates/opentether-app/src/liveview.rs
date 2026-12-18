//! Live view window/panel: frame decoding, rotation/zoom/pan, overlays, histogram, zebra,
//! camera AF box, click-to-focus, MF/AE-L and toolbar.

use crate::app::{App, Pending};
use crate::protocol::{percent, Transfer};
use crate::theme::*;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use serde_json::json;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, SyncSender};

pub struct Overlays {
    pub hist: bool,
    pub info: bool,
    pub grid: bool,
    pub zebra: bool,
    pub zoomtool: bool,
    /// Draw the camera AF overlay (focus box / Auto-area corners + detection boxes).
    pub focus_ui: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            hist: true,
            info: true,
            grid: false,
            zebra: false,
            zoomtool: false,
            focus_ui: true,
        }
    }
}

struct DecodedFrame {
    epoch: u64,
    base_rgb: Vec<u8>,
    base_w: usize,
    base_h: usize,
    rot: i32,
    rotated: Option<(usize, usize, Vec<u8>)>,
    hist: Vec<u32>,
    zebra: Vec<(f32, f32)>,
    grid_w: usize,
    grid_h: usize,
}

#[cfg(not(target_arch = "wasm32"))]
struct DecodeJob {
    epoch: u64,
    jpeg: Vec<u8>,
    rot: i32,
}

/// Background JPEG decoder for the native build. Decoding + rotation + analysis used to run
/// synchronously inside `App::ui`, stalling the whole UI (and scrolling) for tens of ms per frame.
#[cfg(not(target_arch = "wasm32"))]
struct FrameDecoder {
    jobs: Option<SyncSender<DecodeJob>>,
    results: Receiver<DecodedFrame>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl FrameDecoder {
    fn spawn(ctx: egui::Context) -> Self {
        let (job_tx, job_rx) = mpsc::sync_channel::<DecodeJob>(1);
        let (res_tx, res_rx) = mpsc::channel::<DecodedFrame>();
        let thread = std::thread::Builder::new()
            .name("opentether-lv-decode".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    if let Some(frame) = decode_jpeg(&job.jpeg, job.rot, job.epoch) {
                        if res_tx.send(frame).is_ok() {
                            ctx.request_repaint();
                        }
                    }
                }
            })
            .ok();
        Self {
            jobs: Some(job_tx),
            results: res_rx,
            thread,
        }
    }

    /// Queue a frame. If the worker is still busy the in-flight frame wins and this one is
    /// dropped; another camera frame arrives within ~40 ms.
    fn submit(&self, job: DecodeJob) {
        if let Some(tx) = &self.jobs {
            let _ = tx.try_send(job);
        }
    }

    fn drain_latest(&self) -> Option<DecodedFrame> {
        let mut latest = None;
        while let Ok(frame) = self.results.try_recv() {
            latest = Some(frame);
        }
        latest
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for FrameDecoder {
    fn drop(&mut self) {
        // Closing the job channel ends the worker loop so join() returns promptly.
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct LiveViewState {
    pub header: Option<crate::protocol::LvInfo>,
    pub pending_jpeg: Option<Vec<u8>>,
    pub base_rgb: Vec<u8>,
    pub base_w: usize,
    pub base_h: usize,
    pub tex: Option<TextureHandle>,
    pub tex_w: usize,
    pub tex_h: usize,
    pub rot: i32,
    pub rot_applied: i32,
    pub zoom: f32,
    pub zoom_center: (f32, f32),
    pub overlays: Overlays,
    pub focus_point: Option<(f32, f32, f64)>,
    pub hist: Vec<u32>,
    pub zebra: Vec<(f32, f32)>,
    pub grid_w: usize,
    pub grid_h: usize,
    pub has_frame: bool,
    /// Last Auto-area AF detection boxes from the Ex header (held briefly so they don't flicker).
    pub last_boxes: Vec<[u16; 4]>,
    pub last_boxes_at: f64,
    /// Incremented on every stream reset so late worker results cannot resurrect old frames.
    pub epoch: u64,
    #[cfg(not(target_arch = "wasm32"))]
    decoder: Option<FrameDecoder>,
}

impl Default for LiveViewState {
    fn default() -> Self {
        Self {
            header: None,
            pending_jpeg: None,
            base_rgb: Vec::new(),
            base_w: 0,
            base_h: 0,
            tex: None,
            tex_w: 0,
            tex_h: 0,
            rot: 0,
            rot_applied: 0,
            zoom: 1.0,
            zoom_center: (0.5, 0.5),
            overlays: Overlays::default(),
            focus_point: None,
            hist: vec![0; 64],
            zebra: Vec::new(),
            grid_w: 160,
            grid_h: 106,
            has_frame: false,
            last_boxes: Vec::new(),
            last_boxes_at: 0.0,
            epoch: 0,
            #[cfg(not(target_arch = "wasm32"))]
            decoder: None,
        }
    }
}

impl LiveViewState {
    fn header_rotation_cw(&self) -> i32 {
        match self.header.as_ref().map(|h| h.rotation).unwrap_or(0) {
            1 => 270, // header says 90 deg CCW
            2 => 90,  // header says 90 deg CW
            3 => 180,
            _ => 0,
        }
    }

    /// Total clockwise rotation applied to the displayed frame: camera orientation hint + user rotate.
    pub fn effective_rot(&self) -> i32 {
        (self.header_rotation_cw() + self.rot).rem_euclid(360)
    }

    pub fn reset_stream(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.has_frame || self.tex.is_some() || self.pending_jpeg.is_some() {
            self.has_frame = false;
            self.tex = None;
            self.base_rgb.clear();
            self.base_w = 0;
            self.base_h = 0;
            self.tex_w = 0;
            self.tex_h = 0;
            self.rot_applied = 0;
            self.pending_jpeg = None;
            self.focus_point = None;
            self.last_boxes.clear();
            self.last_boxes_at = 0.0;
        }
    }

    pub fn process(&mut self, ctx: &egui::Context) {
        if let Some(h) = &self.header {
            if h.af_mode >= 2 && h.af_number > 0 {
                let boxes: Vec<[u16; 4]> = h
                    .af_areas
                    .iter()
                    .take(h.af_number as usize)
                    .copied()
                    .filter(|a| a.iter().any(|v| *v != 0))
                    .collect();
                if !boxes.is_empty() {
                    self.last_boxes = boxes;
                    self.last_boxes_at = crate::clock::now_ms();
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.decoder.is_none() {
                self.decoder = Some(FrameDecoder::spawn(ctx.clone()));
            }
            if let Some(jpeg) = self.pending_jpeg.take() {
                if let Some(decoder) = &self.decoder {
                    decoder.submit(DecodeJob {
                        epoch: self.epoch,
                        jpeg,
                        rot: self.effective_rot(),
                    });
                }
            }
            let latest = self.decoder.as_ref().and_then(FrameDecoder::drain_latest);
            if let Some(frame) = latest {
                if frame.epoch == self.epoch {
                    self.apply_decoded(ctx, frame);
                }
            }
            if self.has_frame && self.effective_rot() != self.rot_applied {
                self.upload(ctx);
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            // Web builds have no worker threads; decode inline (wasm release is fast enough).
            if let Some(jpeg) = self.pending_jpeg.take() {
                if let Some(frame) = decode_jpeg(&jpeg, self.effective_rot(), self.epoch) {
                    if frame.epoch == self.epoch {
                        self.apply_decoded(ctx, frame);
                    }
                }
            } else if self.has_frame && self.effective_rot() != self.rot_applied {
                self.upload(ctx);
            }
        }
    }

    fn apply_decoded(&mut self, ctx: &egui::Context, frame: DecodedFrame) {
        self.base_rgb = frame.base_rgb;
        self.base_w = frame.base_w;
        self.base_h = frame.base_h;
        self.hist = frame.hist;
        self.zebra = frame.zebra;
        self.grid_w = frame.grid_w;
        self.grid_h = frame.grid_h;
        self.has_frame = true;
        let cur_rot = self.effective_rot();
        if frame.rot == cur_rot {
            if let Some((w, h, rgb)) = frame.rotated {
                set_texture(ctx, &mut self.tex, &mut self.tex_w, &mut self.tex_h, w, h, &rgb);
            } else {
                set_texture(
                    ctx,
                    &mut self.tex,
                    &mut self.tex_w,
                    &mut self.tex_h,
                    frame.base_w,
                    frame.base_h,
                    &self.base_rgb,
                );
            }
            self.rot_applied = cur_rot;
        } else {
            // Rotation changed while the frame was being decoded; re-rotate from the base.
            self.upload(ctx);
        }
    }

    /// Re-upload the current base frame with the effective rotation (used when the user rotates
    /// without a new camera frame arriving).
    fn upload(&mut self, ctx: &egui::Context) {
        if self.base_w == 0 || self.base_h == 0 {
            return;
        }
        let rot = self.effective_rot();
        if rot == 0 {
            set_texture(
                ctx,
                &mut self.tex,
                &mut self.tex_w,
                &mut self.tex_h,
                self.base_w,
                self.base_h,
                &self.base_rgb,
            );
        } else {
            let (w, h, rgb) = rotate_rgb(&self.base_rgb, self.base_w, self.base_h, rot);
            set_texture(ctx, &mut self.tex, &mut self.tex_w, &mut self.tex_h, w, h, &rgb);
        }
        self.rot_applied = rot;
    }
}

fn set_texture(
    ctx: &egui::Context,
    tex: &mut Option<TextureHandle>,
    tex_w: &mut usize,
    tex_h: &mut usize,
    w: usize,
    h: usize,
    rgb: &[u8],
) {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return;
    }
    let image = egui::ColorImage::from_rgb([w, h], rgb);
    let same_size = tex.is_some() && *tex_w == w && *tex_h == h;
    if same_size {
        if let Some(t) = tex {
            t.set(image, TextureOptions::LINEAR);
        }
    } else {
        *tex = Some(ctx.load_texture("opentether-liveview-frame", image, TextureOptions::LINEAR));
    }
    *tex_w = w;
    *tex_h = h;
}

fn analyse_rgb(rgb: &[u8], w: usize, h: usize) -> (Vec<u32>, Vec<(f32, f32)>, usize, usize) {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return (vec![0; 64], Vec::new(), 160, 106);
    }
    let gw = 160usize;
    let gh = ((gw as f64 * h as f64 / w as f64).round() as usize).max(1);
    let mut hist = vec![0u32; 64];
    let mut zebra = Vec::new();
    for gy in 0..gh {
        let y = (gy * h / gh).min(h - 1);
        for gx in 0..gw {
            let x = (gx * w / gw).min(w - 1);
            let i = (y * w + x) * 3;
            let (r, g, b) = (rgb[i] as f32, rgb[i + 1] as f32, rgb[i + 2] as f32);
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            let bin = ((luma as usize) >> 2).min(63);
            hist[bin] = hist[bin].saturating_add(1);
            if r > 248.0 && g > 248.0 && b > 248.0 && (gx + gy) % 4 < 2 {
                zebra.push(((gx as f32 + 0.5) / gw as f32, (gy as f32 + 0.5) / gh as f32));
            }
        }
    }
    (hist, zebra, gw, gh)
}

/// Decode one JPEG, compute histogram/zebra from the unrotated image and pre-rotate for display.
fn decode_jpeg(jpeg: &[u8], rot: i32, epoch: u64) -> Option<DecodedFrame> {
    let img = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).ok()?;
    let rgb = img.to_rgb8();
    let w = rgb.width() as usize;
    let h = rgb.height() as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let base_rgb = rgb.into_raw();
    let (hist, zebra, grid_w, grid_h) = analyse_rgb(&base_rgb, w, h);
    let rot = rot.rem_euclid(360);
    let rotated = if rot == 0 {
        None
    } else {
        Some(rotate_rgb(&base_rgb, w, h, rot))
    };
    Some(DecodedFrame {
        epoch,
        base_rgb,
        base_w: w,
        base_h: h,
        rot,
        rotated,
        hist,
        zebra,
        grid_w,
        grid_h,
    })
}

/// Rotate an RGB buffer clockwise by `rot` degrees (multiple of 90).
fn rotate_rgb(src: &[u8], w: usize, h: usize, rot: i32) -> (usize, usize, Vec<u8>) {
    let mut out = vec![0u8; src.len()];
    match rot.rem_euclid(360) {
        90 => {
            let (nw, nh) = (h, w);
            for y in 0..h {
                for x in 0..w {
                    let nx = h - 1 - y;
                    let ny = x;
                    let si = (y * w + x) * 3;
                    let di = (ny * nw + nx) * 3;
                    out[di..di + 3].copy_from_slice(&src[si..si + 3]);
                }
            }
            (nw, nh, out)
        }
        180 => {
            for y in 0..h {
                for x in 0..w {
                    let nx = w - 1 - x;
                    let ny = h - 1 - y;
                    let si = (y * w + x) * 3;
                    let di = (ny * w + nx) * 3;
                    out[di..di + 3].copy_from_slice(&src[si..si + 3]);
                }
            }
            (w, h, out)
        }
        270 => {
            let (nw, nh) = (h, w);
            for y in 0..h {
                for x in 0..w {
                    let nx = y;
                    let ny = w - 1 - x;
                    let si = (y * w + x) * 3;
                    let di = (ny * nw + nx) * 3;
                    out[di..di + 3].copy_from_slice(&src[si..si + 3]);
                }
            }
            (nw, nh, out)
        }
        _ => (w, h, src.to_vec()),
    }
}

/// Map unrotated normalized uv -> displayed (rotated) normalized uv for clockwise `rot`.
fn rotate_uv(rot: i32, u: f32, v: f32) -> (f32, f32) {
    match rot.rem_euclid(360) {
        90 => (1.0 - v, u),
        180 => (1.0 - u, 1.0 - v),
        270 => (v, 1.0 - u),
        _ => (u, v),
    }
}

/// Inverse of `rotate_uv`: displayed uv -> unrotated uv.
fn unrotate_uv(rot: i32, u: f32, v: f32) -> (f32, f32) {
    match rot.rem_euclid(360) {
        90 => (v, 1.0 - u),
        180 => (1.0 - u, 1.0 - v),
        270 => (1.0 - v, u),
        _ => (u, v),
    }
}

fn toolbar_button(
    ui: &mut Ui,
    label: &str,
    on: bool,
    enabled: bool,
    tip: &str,
    min_size: Vec2,
) -> egui::Response {
    // Overlay toggles are borderless icon-style buttons; focus/AE/rotation/zoom are boxed.
    let boxed = !matches!(
        label,
        "Hist" | "Grid" | "Zebra" | "Info" | "Zoom" | "AF" | "H" | "G" | "Z" | "I"
    );
    let measure = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), TEXT);
    let size = Vec2::new(min_size.x.max(measure.size().x + 10.0), min_size.y);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (bg, fg) = if !enabled {
        (
            if boxed {
                Color32::from_rgb(0x2b, 0x2b, 0x2b)
            } else {
                Color32::TRANSPARENT
            },
            Color32::from_rgb(0x66, 0x66, 0x66),
        )
    } else if on {
        (ACCENT, ACCENT_TEXT)
    } else if boxed {
        let bg = if resp.is_pointer_button_down_on() {
            Color32::from_rgb(0x3c, 0x3c, 0x3c)
        } else if resp.hovered() {
            Color32::from_rgb(0x55, 0x55, 0x55)
        } else {
            Color32::from_rgb(0x44, 0x44, 0x44)
        };
        (bg, Color32::from_rgb(0xdd, 0xdd, 0xdd))
    } else {
        let bg = if resp.is_pointer_button_down_on() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else if resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::TRANSPARENT
        };
        (
            bg,
            if resp.hovered() {
                Color32::from_rgb(0xee, 0xee, 0xee)
            } else {
                Color32::from_rgb(0xc8, 0xc8, 0xc8)
            },
        )
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
    }
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.0), fg);
    ui.painter().galley(
        Pos2::new(
            rect.center().x - g.size().x / 2.0,
            rect.center().y - g.size().y / 2.0,
        ),
        g,
        fg,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

fn separator(ui: &mut Ui) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
    ui.add_space(4.0);
}

impl App {
    pub fn live_view_ui(&mut self, ui: &mut Ui) {
        // Copy the small bits of snapshot state needed for this frame.
        let snap = self.snap.clone();
        let connected = snap.as_ref().map(|s| s.status == "connected").unwrap_or(false);
        let lv_on = snap.as_ref().map(|s| s.lv).unwrap_or(false);
        let paused_transfer: Option<Transfer> = snap
            .as_ref()
            .filter(|s| !s.lv_during_transfer)
            .and_then(|s| s.transfer.clone());
        let ae_locked = snap
            .as_ref()
            .and_then(|s| s.settings.get("ae_lock"))
            .and_then(|s| s.value.as_i64())
            == Some(1);
        let fps = snap.as_ref().map(|s| s.fps).unwrap_or(0.0);
        let status = snap.as_ref().map(|s| s.status.clone()).unwrap_or_default();
        let selector_video = snap
            .as_ref()
            .and_then(|s| s.settings.get("selector"))
            .and_then(|s| s.value.as_i64())
            == Some(1);
        let af_area_key = if selector_video { "m_af_area" } else { "af_area" };
        let focus_key = if selector_video { "m_focus" } else { "focus" };
        let af_area_setting = snap
            .as_ref()
            .and_then(|s| s.settings.get(af_area_key).or_else(|| s.settings.get("af_area")));
        let af_area_value = af_area_setting.and_then(|s| s.value.as_i64()).unwrap_or(0x8011);
        let af_area_label = af_area_setting
            .map(|s| s.label.clone())
            .unwrap_or_else(|| "Auto".to_string());
        let focus_label = snap
            .as_ref()
            .and_then(|s| s.settings.get(focus_key).or_else(|| s.settings.get("focus")))
            .map(|s| s.label.clone())
            .unwrap_or_default();
        let is_auto_area = af_area_value == 0x8011;
        let is_af_c = focus_label.eq_ignore_ascii_case("AF-C");
        let movie_remaining = self.live.header.as_ref().map(|h| h.movie_remaining).unwrap_or(0);

        let narrow = ui.available_width() < 780.0;
        let compact = ui.available_width() < 420.0;
        let toolbar_h = if narrow { 92.0 } else { 52.0 };
        egui::Panel::top("lv_toolbar")
            .exact_size(toolbar_h)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(STRIP)
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ui, |ui| {
                if narrow {
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, 36.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            self.toolbar_left(ui, connected, lv_on, ae_locked);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                self.toolbar_rotate(ui);
                            });
                        },
                    );
                    ui.add_space(2.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, 36.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            self.toolbar_overlays(ui, compact);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                self.toolbar_zoom(ui);
                            });
                        },
                    );
                } else {
                    ui.horizontal_centered(|ui| {
                        self.toolbar_left(ui, connected, lv_on, ae_locked);
                        self.toolbar_overlays(ui, false);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.toolbar_zoom(ui);
                            separator(ui);
                            self.toolbar_rotate(ui);
                        });
                    });
                }
            });

        // Apply a rotation/orientation/zoom change immediately so the stage paints the new
        // orientation this frame.
        self.live.process(ui.ctx());
        let eff_rot = self.live.effective_rot();

        let stage_rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(stage_rect, Sense::click());

        let show_frame = lv_on && paused_transfer.is_none() && self.live.has_frame && self.live.tex.is_some();
        let painter = ui.painter().with_clip_rect(stage_rect);
        painter.rect_filled(stage_rect, 0.0, Color32::BLACK);

        if show_frame {
            let (tex_w, tex_h) = (self.live.tex_w as f32, self.live.tex_h as f32);
            let avail = stage_rect.shrink2(Vec2::new(32.0, 18.0));
            let scale = (avail.width() / tex_w).min(avail.height() / tex_h).max(0.01);
            let base_size = Vec2::new(tex_w * scale, tex_h * scale);
            let base_rect = Rect::from_center_size(stage_rect.center(), base_size);
            let zoom = self.live.zoom;
            let (zu, zv) = self.live.zoom_center;
            let origin =
                base_rect.min + Vec2::new(zu * base_size.x * (1.0 - zoom), zv * base_size.y * (1.0 - zoom));
            let display_rect = Rect::from_min_size(origin, base_size * zoom);
            let tex_id = self.live.tex.as_ref().map(|t| t.id()).unwrap();
            painter.image(
                tex_id,
                display_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_stroke(
                display_rect,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(0xbb, 0xbb, 0xbb)),
                StrokeKind::Inside,
            );

            // Grid
            if self.live.overlays.grid {
                let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 128));
                for f in [1.0 / 3.0, 2.0 / 3.0] {
                    let x = display_rect.left() + display_rect.width() * f;
                    painter.line_segment(
                        [
                            Pos2::new(x, display_rect.top()),
                            Pos2::new(x, display_rect.bottom()),
                        ],
                        stroke,
                    );
                    let y = display_rect.top() + display_rect.height() * f;
                    painter.line_segment(
                        [
                            Pos2::new(display_rect.left(), y),
                            Pos2::new(display_rect.right(), y),
                        ],
                        stroke,
                    );
                }
            }

            // Highlight warning (zebra) from the analysed frame samples
            if self.live.overlays.zebra {
                let gw = self.live.grid_w.max(1) as f32;
                let gh = self.live.grid_h.max(1) as f32;
                let sideways = eff_rot.rem_euclid(180) != 0;
                let cell_w = display_rect.width() / if sideways { gh } else { gw };
                let cell_h = display_rect.height() / if sideways { gw } else { gh };
                let col = Color32::from_rgba_unmultiplied(255, 40, 40, 150);
                for &(u, v) in &self.live.zebra {
                    let (du, dv) = rotate_uv(eff_rot, u, v);
                    let c = Pos2::new(
                        display_rect.left() + du * display_rect.width(),
                        display_rect.top() + dv * display_rect.height(),
                    );
                    let r = Rect::from_center_size(c, Vec2::new(cell_w + 0.5, cell_h + 0.5));
                    if display_rect.intersects(r) {
                        painter.rect_filled(r, 0.0, col);
                    }
                }
            }

            // AF overlay: follows the camera's AF-area mode (Single/Wide -> header AF box;
            // Auto-area -> corner brackets + detection boxes); toggleable via the AF toolbar button.
            if self.live.overlays.focus_ui {
                if let Some(info) = &self.live.header {
                    let (ww, wh) = (info.whole[0] as f32, info.whole[1] as f32);
                    if ww > 0.0 && wh > 0.0 {
                        let map_area = |aw: f32, ah: f32, ax: f32, ay: f32| -> Option<Rect> {
                            if aw <= 0.0 || ah <= 0.0 {
                                return None;
                            }
                            let cu = ax / ww;
                            let cv = ay / wh;
                            let hw = aw / ww / 2.0;
                            let hh = ah / wh / 2.0;
                            let corners = [
                                (cu - hw, cv - hh),
                                (cu + hw, cv - hh),
                                (cu + hw, cv + hh),
                                (cu - hw, cv + hh),
                            ];
                            let mut min_u = f32::MAX;
                            let mut min_v = f32::MAX;
                            let mut max_u = f32::MIN;
                            let mut max_v = f32::MIN;
                            for (u, v) in corners {
                                let (du, dv) = rotate_uv(eff_rot, u, v);
                                min_u = min_u.min(du);
                                max_u = max_u.max(du);
                                min_v = min_v.min(dv);
                                max_v = max_v.max(dv);
                            }
                            Some(Rect::from_min_max(
                                Pos2::new(
                                    display_rect.left() + min_u * display_rect.width(),
                                    display_rect.top() + min_v * display_rect.height(),
                                ),
                                Pos2::new(
                                    display_rect.left() + max_u * display_rect.width(),
                                    display_rect.top() + max_v * display_rect.height(),
                                ),
                            ))
                        };
                        let focus_color = match info.focus.as_str() {
                            "match" => Color32::from_rgb(0x3c, 0xff, 0x6a),
                            "deviated" => Color32::from_rgb(0xff, 0x40, 0x30),
                            _ => Color32::from_rgb(0xff, 0x5a, 0x2a),
                        };
                        let box_count = info.af_number as usize;
                        let draw_boxes = |painter: &egui::Painter, skip_primary: bool| {
                            for area in info.af_areas.iter().take(box_count) {
                                if area.iter().all(|v| *v == 0) {
                                    continue;
                                }
                                if skip_primary && *area == info.af {
                                    continue;
                                }
                                let color = if info.af_mode >= 2 {
                                    // Auto-area AF subject-detection boxes (0x9428 Ex header):
                                    // red-orange while searching, green on focus match.
                                    focus_color
                                } else if info.focus == "match" && !is_af_c {
                                    Color32::from_rgb(0x3c, 0xff, 0x6a)
                                } else {
                                    Color32::from_rgb(0xff, 0xb3, 0x5c)
                                };
                                if let Some(r) =
                                    map_area(area[0] as f32, area[1] as f32, area[2] as f32, area[3] as f32)
                                {
                                    painter.rect_stroke(r, 0.0, Stroke::new(2.0, color), StrokeKind::Inside);
                                }
                            }
                        };
                        if is_auto_area {
                            // Auto-area AF: four faint red corner brackets around the 90% AF
                            // coverage frame, plus the detection boxes the camera reports while
                            // focusing (0x9428 Ex header af_areas[0..af_number]).
                            let corner_color = Color32::from_rgba_unmultiplied(255, 90, 42, 215);
                            let x0 = display_rect.left() + display_rect.width() * 0.05;
                            let x1 = display_rect.right() - display_rect.width() * 0.05;
                            let y0 = display_rect.top() + display_rect.height() * 0.05;
                            let y1 = display_rect.bottom() - display_rect.height() * 0.05;
                            let ax = display_rect.width() * 0.075;
                            let ay = display_rect.height() * 0.075;
                            let stroke = Stroke::new(2.0, corner_color);
                            for (cx, cy, sx, sy) in [
                                (x0, y0, 1.0_f32, 1.0_f32),
                                (x1, y0, -1.0, 1.0),
                                (x0, y1, 1.0, -1.0),
                                (x1, y1, -1.0, -1.0),
                            ] {
                                painter
                                    .line_segment([Pos2::new(cx, cy), Pos2::new(cx + sx * ax, cy)], stroke);
                                painter
                                    .line_segment([Pos2::new(cx, cy), Pos2::new(cx, cy + sy * ay)], stroke);
                            }
                            // Detection boxes from the 0x9428 Ex header (afAreas[0..afNumber])
                            // during focusing/half-press; held briefly to avoid flicker.
                            let fresh = crate::clock::now_ms() - self.live.last_boxes_at < 700.0;
                            if fresh {
                                for area in &self.live.last_boxes {
                                    if let Some(r) = map_area(
                                        area[0] as f32,
                                        area[1] as f32,
                                        area[2] as f32,
                                        area[3] as f32,
                                    ) {
                                        painter.rect_stroke(
                                            r,
                                            0.0,
                                            Stroke::new(2.0, focus_color),
                                            StrokeKind::Inside,
                                        );
                                    }
                                }
                            } else {
                                draw_boxes(&painter, false);
                            }
                        } else {
                            // Single / Dynamic / Pinpoint / Wide-S / Wide-L: the primary header AF
                            // box (0x9428: af_areas[0]; 0x9203: offsets 24-31).
                            let (aw, ah, ax, ay) = (
                                info.af[0] as f32,
                                info.af[1] as f32,
                                info.af[2] as f32,
                                info.af[3] as f32,
                            );
                            if let Some(rect) = map_area(aw, ah, ax, ay) {
                                painter.rect_stroke(
                                    rect,
                                    0.0,
                                    Stroke::new(2.0, focus_color),
                                    StrokeKind::Inside,
                                );
                            }
                            draw_boxes(&painter, true);
                        }
                    }
                }
            }

            // Yellow click-focus point (shown briefly, fading out)
            if let Some((u, v, when)) = self.live.focus_point.filter(|_| self.live.overlays.focus_ui) {
                let age = crate::clock::now_ms() - when;
                if age < 1400.0 {
                    let alpha = (((1.0 - age / 1400.0).powf(0.6)) * 255.0).clamp(0.0, 255.0) as u8;
                    let (du, dv) = rotate_uv(eff_rot, u, v);
                    let x = display_rect.left() + du * display_rect.width();
                    let y = display_rect.top() + dv * display_rect.height();
                    let grow = 1.0 + (age / 1400.0) as f32 * 0.25;
                    let mw = (display_rect.width() * 0.05).max(20.0) * grow;
                    let mh = (display_rect.height() * 0.05).max(14.0) * grow;
                    let r = Rect::from_center_size(Pos2::new(x, y), Vec2::new(mw, mh));
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xff, 0xd4, 0x00, alpha)),
                        StrokeKind::Inside,
                    );
                } else {
                    self.live.focus_point = None;
                }
            }

            // Histogram (top-left of the image, clamped into the stage)
            if self.live.overlays.hist {
                let hist_w = 200.0_f32.min(display_rect.width()).min(stage_rect.width());
                let hist_h = (94.0 * hist_w / 200.0).clamp(40.0, 94.0);
                let hx = display_rect.left().clamp(
                    stage_rect.left(),
                    (stage_rect.right() - hist_w).max(stage_rect.left()),
                );
                let hy = display_rect.top().clamp(
                    stage_rect.top(),
                    (stage_rect.bottom() - hist_h).max(stage_rect.top()),
                );
                let hist_rect = Rect::from_min_size(Pos2::new(hx, hy), Vec2::new(hist_w, hist_h));
                painter.rect_filled(hist_rect, 0.0, Color32::from_rgba_unmultiplied(42, 42, 42, 204));
                let guide = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 31));
                for f in [0.25_f32, 0.5, 0.75] {
                    let x = hist_rect.left() + hist_w * f;
                    painter.line_segment(
                        [Pos2::new(x, hist_rect.top()), Pos2::new(x, hist_rect.bottom())],
                        guide,
                    );
                }
                let max_bin = self.live.hist.iter().copied().max().unwrap_or(1).max(1) as f32;
                let bar_w = hist_w / 64.0;
                for (i, &v) in self.live.hist.iter().enumerate() {
                    let h = (v as f32 / max_bin) * (hist_h - 12.0);
                    if h > 0.0 {
                        let x0 = hist_rect.left() + i as f32 * bar_w;
                        let r = Rect::from_min_max(
                            Pos2::new(x0, hist_rect.bottom() - h),
                            Pos2::new(x0 + bar_w + 0.5, hist_rect.bottom()),
                        );
                        painter.rect_filled(r, 0.0, Color32::from_rgb(0xe8, 0xe8, 0xe8));
                    }
                }
            }

            // Shooting info bar (bottom)
            if self.live.overlays.info {
                let info_h = 30.0;
                let info_rect = Rect::from_min_max(
                    Pos2::new(stage_rect.left(), stage_rect.bottom() - info_h),
                    Pos2::new(stage_rect.right(), stage_rect.bottom()),
                );
                painter.rect_filled(info_rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 179));
                let font = FontId::new(15.0, FontFamily::Proportional);
                let mut x = info_rect.left() + 14.0;
                if let Some(s) = &snap {
                    for key in ["mode", "shutter", "aperture", "iso", "ev", "wb"] {
                        if let Some(setting) = s.settings.get(key) {
                            let text = if key == "iso" {
                                format!("ISO {}", setting.label)
                            } else {
                                setting.label.clone()
                            };
                            let g = painter.layout_no_wrap(text, font.clone(), TEXT);
                            if x + g.size().x < info_rect.right() - 80.0 {
                                painter.galley(
                                    Pos2::new(x, info_rect.center().y - g.size().y / 2.0),
                                    g.clone(),
                                    TEXT,
                                );
                                x += g.size().x + 24.0;
                            }
                        }
                    }
                }
                let fps_text = if selector_video && movie_remaining > 0 {
                    let secs = movie_remaining / 1000;
                    format!(
                        "{}m{:02}s  ·  {} fps",
                        secs / 60,
                        secs % 60,
                        crate::protocol::format_fps(fps)
                    )
                } else {
                    format!("{} fps", crate::protocol::format_fps(fps))
                };
                let g = painter.layout_no_wrap(fps_text, font, TEXT);
                painter.galley(
                    Pos2::new(
                        info_rect.right() - 14.0 - g.size().x,
                        info_rect.center().y - g.size().y / 2.0,
                    ),
                    g,
                    TEXT,
                );
            }

            // Current focus / AF-area mode chip (top-right).
            {
                let mut parts: Vec<String> = Vec::new();
                if !focus_label.is_empty() {
                    parts.push(focus_label.clone());
                }
                if !af_area_label.is_empty() {
                    parts.push(format!("AF area {af_area_label}"));
                }
                if !parts.is_empty() {
                    let text = parts.join(" · ");
                    let chip_fg = Color32::from_rgb(0xdd, 0xdd, 0xdd);
                    let g = painter.layout_no_wrap(text, FontId::proportional(12.0), chip_fg);
                    let pad = Vec2::new(8.0, 4.0);
                    let rect = Rect::from_min_size(
                        Pos2::new(
                            stage_rect.right() - 12.0 - g.size().x - pad.x * 2.0,
                            stage_rect.top() + 10.0,
                        ),
                        g.size() + pad * 2.0,
                    );
                    painter.rect_filled(
                        rect,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                    );
                    painter.galley(rect.min + pad, g, chip_fg);
                }
            }

            // Electronic level indicator (angle/roll from the Ex header; -1 = unavailable).
            if self.live.overlays.info {
                if let Some(info) = &self.live.header {
                    if info.level_angle != -1 {
                        // Ex header stores the level as signed 16.16 fixed-point degrees.
                        let mut angle_deg = info.level_angle as f64 / 65536.0;
                        if angle_deg > 180.0 {
                            angle_deg -= 360.0;
                        } else if angle_deg < -180.0 {
                            angle_deg += 360.0;
                        }
                        if angle_deg.is_finite() && angle_deg.abs() <= 180.0 {
                            let c = Pos2::new(display_rect.center().x, stage_rect.bottom() - 74.0);
                            let r = 28.0_f32;
                            let lc = Color32::from_rgba_unmultiplied(255, 255, 255, 130);
                            painter.circle_stroke(c, r, Stroke::new(1.5, lc));
                            let rad = (-angle_deg as f32).to_radians();
                            let (s, co) = rad.sin_cos();
                            let half = r * 0.92;
                            let p1 = Pos2::new(c.x - co * half, c.y - s * half);
                            let p2 = Pos2::new(c.x + co * half, c.y + s * half);
                            painter.line_segment(
                                [p1, p2],
                                Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                            );
                            // small offset parallel lines like the camera's roll indicator
                            for off in [-7.0_f32, 7.0] {
                                let o = Pos2::new(-s * off, co * off);
                                let a = Pos2::new(c.x - co * half * 0.5 + o.x, c.y - s * half * 0.5 + o.y);
                                let b = Pos2::new(c.x + co * half * 0.5 + o.x, c.y + s * half * 0.5 + o.y);
                                painter.line_segment(
                                    [a, b],
                                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 150)),
                                );
                            }
                            let shown = angle_deg.round() as i32;
                            painter.text(
                                Pos2::new(c.x + r + 10.0, c.y),
                                Align2::LEFT_CENTER,
                                format!("{shown}°"),
                                FontId::proportional(14.0),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
                            );
                        }
                    }
                }
            }

            // Self-timer countdown overlay.
            if let Some(rem) = self.timer_remaining() {
                let c = stage_rect.center();
                painter.circle_filled(c, 64.0, Color32::from_rgba_unmultiplied(0, 0, 0, 190));
                painter.circle_stroke(c, 64.0, Stroke::new(3.0, ACCENT));
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    rem.to_string(),
                    FontId::new(56.0, FontFamily::Proportional),
                    ACCENT,
                );
                painter.text(
                    Pos2::new(c.x, c.y + 88.0),
                    Align2::CENTER_CENTER,
                    "Self-timer",
                    FontId::new(14.0, FontFamily::Proportional),
                    Color32::from_rgb(0xdd, 0xdd, 0xdd),
                );
            }

            // Click handling: zoom tool or move AF point + focus
            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let u = (pos.x - display_rect.left()) / display_rect.width();
                    let v = (pos.y - display_rect.top()) / display_rect.height();
                    if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                        if self.live.overlays.zoomtool {
                            self.live.zoom_center = (u, v);
                            self.live.zoom = if self.live.zoom > 1.0 { 1.0 } else { 4.0 };
                            if self.live.zoom <= 1.0 {
                                self.live.zoom_center = (0.5, 0.5);
                            }
                        } else {
                            let (ub, vb) = unrotate_uv(eff_rot, u, v);
                            let (ub, vb) = (ub.clamp(0.0, 1.0), vb.clamp(0.0, 1.0));
                            self.live.focus_point = Some((ub, vb, crate::clock::now_ms()));
                            let (ww, wh) = match &self.live.header {
                                Some(info) if info.whole[0] > 0 && info.whole[1] > 0 => {
                                    (info.whole[0] as f32, info.whole[1] as f32)
                                }
                                _ => (self.live.base_w.max(1) as f32, self.live.base_h.max(1) as f32),
                            };
                            let x = (ub * ww).round();
                            let y = (vb * wh).round();
                            self.send("afarea", json!({ "x": x, "y": y }), Pending::FocusArea);
                        }
                    }
                }
            }
            if self.live.overlays.zoomtool && response.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::ZoomIn);
            }
        } else {
            let (title, sub) = if status != "connected" {
                (
                    "Camera not connected".to_string(),
                    "Connect a camera from the main window.".to_string(),
                )
            } else if let Some(t) = &paused_transfer {
                (
                    format!("Transferring {} · {}%", t.name, percent(t)),
                    "Live view resumes when the transfer finishes.".to_string(),
                )
            } else if lv_on {
                (
                    "Starting live view…".to_string(),
                    "Waiting for the first frame from the camera.".to_string(),
                )
            } else {
                (
                    "Lv OFF".to_string(),
                    "Press Lv or L to start live view. Double-click the image to autofocus.".to_string(),
                )
            };
            painter.text(
                stage_rect.center() - Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                title,
                FontId::new(28.0, FontFamily::Proportional),
                Color32::from_rgb(0xdd, 0xdd, 0xdd),
            );
            painter.text(
                stage_rect.center() + Vec2::new(0.0, 22.0),
                Align2::CENTER_CENTER,
                sub,
                FontId::new(13.0, FontFamily::Proportional),
                TEXT_DIM,
            );
        }
    }
}

impl App {
    fn toolbar_left(&mut self, ui: &mut Ui, connected: bool, lv_on: bool, ae_locked: bool) {
        ui.spacing_mut().item_spacing.x = 4.0;
        let lv_fg = if lv_on {
            ACCENT_TEXT
        } else {
            Color32::from_rgb(0x22, 0x22, 0x22)
        };
        let sense = if connected { Sense::click() } else { Sense::hover() };
        let (lv_rect, lv_resp) = ui.allocate_exact_size(Vec2::new(38.0, 26.0), sense);
        let fill = if !connected {
            Color32::from_rgb(0x55, 0x55, 0x55)
        } else if lv_on {
            if lv_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0xd8, 0xd8, 0x00)
            } else if lv_resp.hovered() {
                Color32::from_rgb(0xff, 0xff, 0x55)
            } else {
                ACCENT
            }
        } else if lv_resp.hovered() {
            Color32::from_rgb(0xd8, 0xd8, 0xd8)
        } else {
            Color32::from_rgb(0xc8, 0xc8, 0xc8)
        };
        ui.painter().rect_filled(lv_rect, CornerRadius::same(3), fill);
        ui.painter().text(
            lv_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Lv",
            FontId::proportional(13.0),
            if connected { lv_fg } else { TEXT_OFF },
        );
        if connected && lv_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if lv_resp.on_hover_text("Live view on/off (L)").clicked() {
            let on = if lv_on { 0 } else { 1 };
            self.send("liveview", json!({ "on": on }), Pending::Other);
        }
        ui.add_space(6.0);
        let mf_enabled = connected && lv_on;
        if toolbar_button(
            ui,
            "MF−",
            false,
            mf_enabled,
            "Manual focus step − ([)",
            Vec2::new(36.0, 36.0),
        )
        .clicked()
        {
            self.action_manual_focus(-1, 10);
        }
        if toolbar_button(
            ui,
            "MF+",
            false,
            mf_enabled,
            "Manual focus step + (])",
            Vec2::new(38.0, 36.0),
        )
        .clicked()
        {
            self.action_manual_focus(1, 10);
        }
        if toolbar_button(
            ui,
            "AE-L",
            ae_locked,
            mf_enabled,
            "AE lock (A)",
            Vec2::new(40.0, 36.0),
        )
        .clicked()
        {
            self.action_ae_lock(!ae_locked);
        }
        separator(ui);
    }

    fn toolbar_overlays(&mut self, ui: &mut Ui, compact: bool) {
        ui.spacing_mut().item_spacing.x = if compact { 3.0 } else { 4.0 };
        let hist = if compact { "H" } else { "Hist" };
        let grid = if compact { "G" } else { "Grid" };
        let zebra = if compact { "Z" } else { "Zebra" };
        let info = if compact { "I" } else { "Info" };
        let small_w = if compact { 28.0 } else { 34.0 };
        let zebra_w = if compact { 30.0 } else { 44.0 };
        let zoom_w = if compact { 40.0 } else { 44.0 };
        if toolbar_button(
            ui,
            hist,
            self.live.overlays.hist,
            true,
            "Histogram (H)",
            Vec2::new(small_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.hist = !self.live.overlays.hist;
        }
        if toolbar_button(
            ui,
            grid,
            self.live.overlays.grid,
            true,
            "Grid (G)",
            Vec2::new(small_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.grid = !self.live.overlays.grid;
        }
        if toolbar_button(
            ui,
            zebra,
            self.live.overlays.zebra,
            true,
            "Highlight warning (Z)",
            Vec2::new(zebra_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.zebra = !self.live.overlays.zebra;
        }
        if toolbar_button(
            ui,
            info,
            self.live.overlays.info,
            true,
            "Shooting info (I)",
            Vec2::new(small_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.info = !self.live.overlays.info;
        }
        if toolbar_button(
            ui,
            "AF",
            self.live.overlays.focus_ui,
            true,
            "Focus UI overlay (AF boxes / Auto-area corners)",
            Vec2::new(small_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.focus_ui = !self.live.overlays.focus_ui;
        }
        if toolbar_button(
            ui,
            "Zoom",
            self.live.overlays.zoomtool,
            true,
            "Click the image to zoom in on that spot",
            Vec2::new(zoom_w, 36.0),
        )
        .clicked()
        {
            self.live.overlays.zoomtool = !self.live.overlays.zoomtool;
            if !self.live.overlays.zoomtool {
                self.live.zoom = 1.0;
                self.live.zoom_center = (0.5, 0.5);
            }
        }
    }

    fn toolbar_zoom(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 4.0;
        if toolbar_button(
            ui,
            "Fit",
            false,
            true,
            "Fit and reset rotation",
            Vec2::new(34.0, 36.0),
        )
        .clicked()
        {
            self.live.rot = 0;
            self.live.zoom = 1.0;
            self.live.zoom_center = (0.5, 0.5);
        }
        if toolbar_button(ui, "+", false, true, "Zoom in", Vec2::new(30.0, 36.0)).clicked() {
            self.live.zoom = (self.live.zoom * 2.0).min(8.0);
        }
        let level = if (self.live.zoom - 1.0).abs() < 0.01 {
            "Fit".to_string()
        } else if (self.live.zoom - self.live.zoom.round()).abs() < 0.01 {
            format!("{}×", self.live.zoom.round() as i32)
        } else {
            format!("{:.1}×", self.live.zoom)
        };
        ui.allocate_ui_with_layout(
            Vec2::new(38.0, 36.0),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.label(RichText::new(level).size(12.0).color(TEXT_DIM));
            },
        );
        if toolbar_button(ui, "−", false, true, "Zoom out", Vec2::new(30.0, 36.0)).clicked() {
            self.live.zoom = (self.live.zoom / 2.0).max(1.0);
            if self.live.zoom <= 1.0 {
                self.live.zoom_center = (0.5, 0.5);
            }
        }
    }

    fn toolbar_rotate(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 4.0;
        if toolbar_button(ui, "↻", false, true, "Rotate right", Vec2::new(30.0, 36.0)).clicked() {
            self.live.rot = (self.live.rot + 90) % 360;
        }
        if toolbar_button(ui, "↺", false, true, "Rotate left", Vec2::new(30.0, 36.0)).clicked() {
            self.live.rot = (self.live.rot + 270) % 360;
        }
    }
}

use std::collections::HashMap;
use std::time::Instant;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap,
    Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

use crate::icons::{draw_battery_cell, draw_icon, rounded_rect_path, Icon};
use crate::state::{AppState, HoverId, PowerMode, View};
use crate::theme::{
    ease_horizon, lerp, lerp_color, rgba, with_alpha, Palette, BODY_PAD_X, COL_GAP, METER_TICKS,
    METER_TICKS_SOUND, PANEL_H_CONTROLS, PANEL_RADIUS, PANEL_W, SWITCH_H, SWITCH_KNOB, SWITCH_W,
    TAB_BAR_H,
};

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HitTarget {
    pub rect: RectF,
    pub id: HoverId,
}

pub struct Renderer {
    font_regular: Font,
    font_bold: Font,
    glyph_cache: HashMap<(char, u16, bool), (Metrics, Vec<u8>)>,
    pub hits: Vec<HitTarget>,
    pub panel_rect: RectF,
    pub brightness_slider_rect: RectF,
    pub volume_slider_rect: RectF,
    pub dial_center: (f32, f32, f32), // cx, cy, r
    pub mic_slider_rect: RectF,
    pub app1_slider_rect: RectF,
    pub app2_slider_rect: RectF,
}

impl Renderer {
    pub fn new() -> Self {
        let regular_candidates = [
            // Windows
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\SegUIVar.ttf",
            // Linux
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
            // macOS
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ];
        let bold_candidates = [
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf",
        ];

        let reg_bytes = load_first_font(&regular_candidates)
            .expect("No system TTF font found. Please install DejaVu Sans or FreeSans.");
        let bold_bytes = load_first_font(&bold_candidates).unwrap_or_else(|| reg_bytes.clone());

        let font_regular =
            Font::from_bytes(reg_bytes, FontSettings::default()).expect("Failed to load regular font");
        let font_bold =
            Font::from_bytes(bold_bytes, FontSettings::default()).expect("Failed to load bold font");

        Self {
            font_regular,
            font_bold,
            glyph_cache: HashMap::with_capacity(512),
            hits: Vec::with_capacity(48),
            panel_rect: RectF { x: 0.0, y: 0.0, w: PANEL_W, h: PANEL_H_CONTROLS },
            brightness_slider_rect: RectF { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            volume_slider_rect: RectF { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            dial_center: (0.0, 0.0, 68.0),
            mic_slider_rect: RectF { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            app1_slider_rect: RectF { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            app2_slider_rect: RectF { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
        }
    }

    pub fn render(&mut self, pixmap: &mut Pixmap, state: &AppState, scale: f32, now: Instant) {
        self.hits.clear();
        let w = pixmap.width() as f32 / scale;
        let h = pixmap.height() as f32 / scale;

        let dark_t = state.anim_dark.current;
        let light_pal = Palette::light();
        let dark_pal = Palette::dark();
        let pal = blend_palette(&light_pal, &dark_pal, dark_t);

        // Panel dimensions & centering inside window margin
        let panel_h = match state.view {
            View::Controls => PANEL_H_CONTROLS,
            View::Today => 510.0,
            View::Sound => 520.0,
            View::Battery => 490.0,
            View::Hardware => 480.0,
            _ => 420.0,
        };
        let px = ((w - PANEL_W) * 0.5).round();
        let py = ((h - panel_h) * 0.5).round().max(12.0);
        self.panel_rect = RectF { x: px, y: py, w: PANEL_W, h: panel_h };

        // Clear full window with subtle transparent/desktop backdrop so frosted glass reads accurately
        pixmap.fill(Color::TRANSPARENT);
        self.draw_desktop_backdrop(pixmap, w, h, state, dark_t, scale);

        // Panel unfold animation (`0.26s`, cubic-bezier(0.2, 0.78, 0.22, 1))
        let open_elapsed = now.duration_since(state.open_at).as_secs_f32();
        let open_t = ease_horizon((open_elapsed / 0.26).clamp(0.0, 1.0));
        let alpha_mult = open_t;
        let panel_dy = (1.0 - open_t) * -6.0;

        // Draw layered soft drop shadow
        self.draw_shadow(pixmap, px, py + panel_dy, PANEL_W, panel_h, PANEL_RADIUS, pal.outer_shadow, scale, alpha_mult);

        // Draw frosted glass panel surface
        self.draw_glass_panel(pixmap, px, py + panel_dy, PANEL_W, panel_h, PANEL_RADIUS, &pal, state, dark_t, scale, alpha_mult);

        // Work with unscaled logical coordinates via a helper offset
        let ox = px;
        let oy = py + panel_dy;

        // Header tabs (`.h-tabs`)
        self.draw_tab_bar(pixmap, ox, oy, PANEL_W, state, &pal, scale, alpha_mult);

        // Sub-view roll transition (`0.22s`, translateY 6px -> 0)
        let view_elapsed = now.duration_since(state.view_changed_at).as_secs_f32();
        let view_t = ease_horizon((view_elapsed / 0.22).clamp(0.0, 1.0));
        let body_y = oy + TAB_BAR_H + (1.0 - view_t) * 6.0;
        let body_alpha = alpha_mult * lerp(0.25, 1.0, view_t);

        match state.view {
            View::Controls => self.draw_controls_view(pixmap, ox, body_y, state, &pal, scale, body_alpha, now),
            View::Wifi => self.draw_wifi_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Bluetooth => self.draw_bluetooth_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Display => self.draw_display_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Sound => self.draw_sound_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Battery => self.draw_battery_view(pixmap, ox, body_y, state, &pal, scale, body_alpha, now),
            View::Hardware => self.draw_hardware_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Devices => self.draw_devices_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Today => self.draw_today_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::GlassLive => self.draw_glasslive_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            View::Notifications => self.draw_notifications_view(pixmap, ox, body_y, state, &pal, scale, body_alpha),
        }

        // Subtle Night Light warm overlay if enabled
        if state.night_light {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, ox, oy, PANEL_W, panel_h, PANEL_RADIUS);
            if let Some(path) = pb.finish() {
                let mut p = Paint::default();
                p.set_color(rgba(255, 168, 76, 0.08 * alpha_mult));
                p.anti_alias = true;
                pixmap.fill_path(&path, &p, FillRule::Winding, Transform::from_scale(scale, scale), None);
            }
        }
    }

    fn draw_desktop_backdrop(
        &self,
        pixmap: &mut Pixmap,
        w: f32,
        h: f32,
        state: &AppState,
        dark_t: f32,
        scale: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);
        // Daylight sky-to-lake gradient matching Glassline's hero wallpaper, blended with Alaskan Aurora in dark mode
        let top = lerp_color(rgba(220, 236, 250, 1.0), rgba(10, 20, 36, 1.0), dark_t);
        let mid = lerp_color(rgba(190, 212, 232, 1.0), rgba(18, 42, 62, 1.0), dark_t);
        let bot = lerp_color(rgba(96, 134, 152, 1.0), rgba(12, 26, 44, 1.0), dark_t);

        let mut pb = PathBuilder::new();
        pb.push_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap());
        if let Some(path) = pb.finish() {
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(0.0, 0.0),
                Point::from_xy(0.0, h),
                vec![
                    GradientStop::new(0.0, top),
                    GradientStop::new(0.55, mid),
                    GradientStop::new(1.0, bot),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }

        // Soft rolling hills / aurora glow behind glass so the frost looks lush and dimensional
        let dim = 1.0 - (1.0 - state.brightness / 100.0) * 0.35;
        let glow_color = lerp_color(rgba(128, 158, 92, 0.42), rgba(56, 214, 158, 0.24), dark_t);
        let mut pb = PathBuilder::new();
        pb.push_circle(w * 0.72, h * 0.68, w * 0.48);
        if let Some(path) = pb.finish() {
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(w * 0.72, h * 0.68),
                Point::from_xy(w * 0.72, h * 0.68),
                w * 0.48,
                vec![
                    GradientStop::new(0.0, glow_color),
                    GradientStop::new(1.0, rgba(0, 0, 0, 0.0)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }

        // Second subtle accent bloom
        let glow2 = lerp_color(rgba(235, 246, 255, 0.55), rgba(88, 130, 232, 0.22), dark_t);
        let mut pb = PathBuilder::new();
        pb.push_circle(w * 0.25, h * 0.25, w * 0.42);
        if let Some(path) = pb.finish() {
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(w * 0.25, h * 0.25),
                Point::from_xy(w * 0.25, h * 0.25),
                w * 0.42,
                vec![
                    GradientStop::new(0.0, glow2),
                    GradientStop::new(1.0, rgba(0, 0, 0, 0.0)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }

        if dim < 0.99 {
            let mut pb = PathBuilder::new();
            pb.push_rect(Rect::from_xywh(0.0, 0.0, w, h).unwrap());
            if let Some(path) = pb.finish() {
                let mut p = Paint::default();
                p.set_color(rgba(0, 0, 0, (1.0 - dim).clamp(0.0, 0.5)));
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }
    }

    fn draw_shadow(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        color: Color,
        scale: f32,
        alpha_mult: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);
        for (expand, dy, a) in [(16.0, 12.0, 0.20), (8.0, 7.0, 0.28), (3.0, 3.0, 0.36)] {
            let mut pb = PathBuilder::new();
            rounded_rect_path(
                &mut pb,
                x - expand * 0.5,
                y - expand * 0.25 + dy,
                w + expand,
                h + expand * 0.6,
                r + expand * 0.35,
            );
            if let Some(path) = pb.finish() {
                let mut p = Paint::default();
                p.set_color(with_alpha(color, a * alpha_mult));
                p.anti_alias = true;
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }
    }

    fn draw_glass_panel(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        pal: &Palette,
        _state: &AppState,
        dark_t: f32,
        scale: f32,
        alpha_mult: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);

        // Main glass fill with subtle top-to-bottom frost luminance gradient
        let mut pb = PathBuilder::new();
        rounded_rect_path(&mut pb, x, y, w, h, r);
        if let Some(path) = pb.finish() {
            let top_tint = with_alpha(pal.glass_tint, alpha_mult * 1.12);
            let bot_tint = with_alpha(
                lerp_color(rgba(218, 232, 236, 0.58), rgba(14, 24, 38, 0.78), dark_t),
                alpha_mult,
            );
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(x, y),
                Point::from_xy(x + w * 0.4, y + h),
                vec![
                    GradientStop::new(0.0, top_tint),
                    GradientStop::new(0.6, with_alpha(pal.glass_tint, alpha_mult)),
                    GradientStop::new(1.0, bot_tint),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                p.anti_alias = true;
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }

            // Inner specular frost rim (`inset 0 0 0 1px #ffffff4a`)
            let mut stroke_paint = Paint::default();
            stroke_paint.set_color(with_alpha(pal.glass_inner_border, alpha_mult));
            stroke_paint.anti_alias = true;
            let st = Stroke { width: 1.25, ..Stroke::default() };
            pixmap.stroke_path(&path, &stroke_paint, &st, tf, None);
        }
    }

    fn draw_tab_bar(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        oy: f32,
        _w: f32,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha_mult: f32,
    ) {
        let tabs = [
            ("Controls", View::Controls),
            ("Today", View::Today),
            ("GlassLive", View::GlassLive),
        ];

        let mut tx = ox + BODY_PAD_X;
        let ty = oy + 14.0;
        let is_controls_family = matches!(
            state.view,
            View::Controls
                | View::Wifi
                | View::Bluetooth
                | View::Display
                | View::Sound
                | View::Battery
                | View::Hardware
                | View::Devices
                | View::Notifications
        );

        for (label, view) in tabs {
            let active = match view {
                View::Controls => is_controls_family && state.view != View::Today && state.view != View::GlassLive,
                _ => state.view == view,
            };
            let hovered = state.hovered == HoverId::Tab(view);
            let opacity = if active {
                1.0
            } else if hovered {
                0.85
            } else {
                0.56
            };
            let color = with_alpha(pal.ink, opacity * alpha_mult);
            let tw = self.draw_text(pixmap, label, tx, ty, 17.5, active, color, scale);
            self.hits.push(HitTarget {
                rect: RectF { x: tx - 4.0, y: oy + 6.0, w: tw + 8.0, h: 34.0 },
                id: HoverId::Tab(view),
            });
            tx += tw + 16.0;
        }

        // Right-side icon buttons: Settings, Bell, Phone
        let icons = [
            (Icon::Settings, HoverId::SettingsBtn),
            (Icon::Bell, HoverId::NotifBtn),
            (Icon::Phone, HoverId::PhoneBtn),
        ];
        let mut ix = tx + 10.0;
        for (icon, id) in icons {
            let hovered = state.hovered == id;
            let rect = RectF { x: ix - 4.0, y: oy + 9.0, w: 28.0, h: 28.0 };
            if hovered {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 7.0, with_alpha(pal.hover_bg, alpha_mult), scale);
            }
            let ic_color = with_alpha(pal.ink, if hovered { 0.92 } else { 0.62 } * alpha_mult);
            draw_icon(pixmap, icon, ix * scale, (oy + 14.0) * scale, 18.0 * scale, ic_color);
            self.hits.push(HitTarget { rect, id });
            ix += 32.0;
        }
    }

    fn draw_controls_view(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        body_y: f32,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha: f32,
        now: Instant,
    ) {
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let col_w = (inner_w - COL_GAP) * 0.5;
        let x0 = ox + BODY_PAD_X;
        let x1 = x0 + col_w + COL_GAP;
        let mut y = body_y + 12.0;

        // --- 1. RADIOS (Wi-Fi & Bluetooth) ---
        let wifi_sub = if state.wifi_on { state.wifi_name.as_str() } else { "Off" };
        let wifi_sub_color = if state.wifi_on { pal.dim } else { with_alpha(pal.dim, 0.72) };
        self.draw_radio_row(
            pixmap,
            x0,
            y,
            col_w,
            Icon::Wifi,
            "Wi-Fi",
            wifi_sub,
            wifi_sub_color,
            state.anim_wifi.current,
            state.hovered == HoverId::WifiRow,
            state.hovered == HoverId::WifiSwitch,
            HoverId::WifiRow,
            HoverId::WifiSwitch,
            pal,
            scale,
            alpha,
        );

        let bt_sub_str = if state.bt_on {
            if state.bt_connected == 1 {
                "1 connected".to_string()
            } else {
                format!("{} connected", state.bt_connected)
            }
        } else {
            "Off".to_string()
        };
        let bt_sub_color = if state.bt_on { pal.dim } else { with_alpha(pal.dim, 0.72) };
        self.draw_radio_row(
            pixmap,
            x1,
            y,
            col_w,
            Icon::Bluetooth,
            "Bluetooth",
            &bt_sub_str,
            bt_sub_color,
            state.anim_bt.current,
            state.hovered == HoverId::BtRow,
            state.hovered == HoverId::BtSwitch,
            HoverId::BtRow,
            HoverId::BtSwitch,
            pal,
            scale,
            alpha,
        );

        y += 58.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        // --- 2. LEVELS (Brightness & Sound 33-tick meters) ---
        // Brightness
        let b_hover = state.hovered == HoverId::BrightnessRow;
        if b_hover {
            self.fill_round_rect(pixmap, x0 - 4.0, y - 4.0, 120.0, 40.0, 7.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        draw_icon(pixmap, Icon::Brightness, x0 * scale, (y + 5.0) * scale, 21.0 * scale, with_alpha(pal.ink, 0.92 * alpha));
        self.draw_text(pixmap, "Brightness", x0 + 30.0, y + 8.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget {
            rect: RectF { x: x0 - 4.0, y: y - 4.0, w: 120.0, h: 40.0 },
            id: HoverId::BrightnessRow,
        });

        let meter_x = x0 + 132.0;
        let meter_w = inner_w - 132.0 - 46.0;
        self.brightness_slider_rect = RectF { x: meter_x, y: y + 1.0, w: meter_w, h: 30.0 };
        self.draw_meter(
            pixmap,
            meter_x,
            y + 1.0,
            meter_w,
            30.0,
            METER_TICKS,
            state.brightness / 100.0,
            false,
            state.anim_meter_b_hover.current,
            14.0,
            pal,
            scale,
            alpha,
        );
        self.hits.push(HitTarget {
            rect: self.brightness_slider_rect,
            id: HoverId::BrightnessSlider,
        });
        let b_lbl = format!("{}%", state.brightness.round() as u32);
        self.draw_text_right(pixmap, &b_lbl, x0 + inner_w, y + 9.0, 12.5, false, with_alpha(pal.dim, alpha), scale);

        y += 46.0;

        // Sound
        let s_mute_hover = state.hovered == HoverId::VolumeMute;
        let mute_rect = RectF { x: x0 - 4.0, y: y, w: 28.0, h: 32.0 };
        if s_mute_hover {
            self.fill_round_rect(pixmap, mute_rect.x, mute_rect.y, mute_rect.w, mute_rect.h, 7.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        let vol_icon = if state.muted || state.volume <= 0.0 {
            Icon::VolumeMuted
        } else {
            Icon::Volume
        };
        draw_icon(pixmap, vol_icon, x0 * scale, (y + 5.0) * scale, 21.0 * scale, with_alpha(pal.ink, 0.92 * alpha));
        self.hits.push(HitTarget { rect: mute_rect, id: HoverId::VolumeMute });

        let s_row_hover = state.hovered == HoverId::SoundRow;
        let s_row_rect = RectF { x: x0 + 26.0, y: y - 4.0, w: 96.0, h: 42.0 };
        if s_row_hover {
            self.fill_round_rect(pixmap, s_row_rect.x, s_row_rect.y, s_row_rect.w, s_row_rect.h, 7.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        self.draw_text(pixmap, "Sound", x0 + 30.0, y + 1.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text(
            pixmap,
            if state.muted { "Muted" } else { "Speakers" },
            x0 + 30.0,
            y + 18.0,
            11.5,
            false,
            with_alpha(pal.dim, alpha),
            scale,
        );
        self.hits.push(HitTarget { rect: s_row_rect, id: HoverId::SoundRow });

        self.volume_slider_rect = RectF { x: meter_x, y: y + 2.0, w: meter_w, h: 30.0 };
        self.draw_meter(
            pixmap,
            meter_x,
            y + 2.0,
            meter_w,
            30.0,
            METER_TICKS,
            state.volume / 100.0,
            state.muted,
            state.anim_meter_v_hover.current,
            14.0,
            pal,
            scale,
            alpha,
        );
        self.hits.push(HitTarget {
            rect: self.volume_slider_rect,
            id: HoverId::VolumeSlider,
        });
        let v_lbl = if state.muted {
            "Muted".to_string()
        } else {
            format!("{}%", state.volume.round() as u32)
        };
        self.draw_text_right(pixmap, &v_lbl, x0 + inner_w, y + 10.0, 12.5, false, with_alpha(pal.dim, alpha), scale);

        y += 54.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        // --- 3. QUICK SWITCHES (2-column grid of 7) ---
        let quick_items: [(Icon, &str, usize); 7] = [
            (Icon::DoNotDisturb, "Do Not Disturb", 0),
            (Icon::DarkMode, "Dark Mode", 1),
            (Icon::KeepAwake, "Keep Awake", 2),
            (Icon::Airplane, "Airplane Mode", 3),
            (Icon::Hotspot, "Hotspot", 4),
            (Icon::NightLight, "Night Light", 5),
            (Icon::Captions, "Live Captions", 6),
        ];

        for (slot, (icon, label, idx)) in quick_items.iter().enumerate() {
            let col = slot % 2;
            let row = slot / 2;
            let rx = if col == 0 { x0 } else { x1 };
            let ry = y + (row as f32) * 39.0;
            let on = state.quick_state(*idx);
            let hovered = state.hovered == HoverId::Quick(*idx);
            let rect = RectF { x: rx - 4.0, y: ry, w: col_w + 8.0, h: 35.0 };
            if hovered {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 7.0, with_alpha(pal.hover_bg, alpha), scale);
            }
            let ic_color = if on {
                with_alpha(pal.active, alpha)
            } else {
                with_alpha(pal.ink, 0.90 * alpha)
            };
            draw_icon(pixmap, *icon, rx * scale, (ry + 7.5) * scale, 20.0 * scale, ic_color);
            self.draw_text(
                pixmap,
                label,
                rx + 30.0,
                ry + 10.5,
                13.0,
                on,
                with_alpha(pal.ink, alpha),
                scale,
            );
            let state_text = if on { "On" } else { "Off" };
            let state_color = if on {
                with_alpha(pal.active, alpha)
            } else {
                with_alpha(pal.dim, alpha)
            };
            self.draw_text_right(pixmap, state_text, rx + col_w, ry + 11.0, 12.0, on, state_color, scale);
            self.hits.push(HitTarget { rect, id: HoverId::Quick(*idx) });
        }

        y += 4.0 * 39.0 + 10.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        // --- 4. TELEMETRY READINGS (Battery + 2x10 Dot Matrices) ---
        let read_w = (inner_w - 18.0) * 0.25;
        let open_s = now.duration_since(state.open_at).as_secs_f32();
        let bat_fill_t = ease_horizon((open_s / 0.75).clamp(0.0, 1.0));

        // 4a. Battery cell
        let bat_rect = RectF { x: x0 - 4.0, y: y - 4.0, w: read_w + 4.0, h: 66.0 };
        if state.hovered == HoverId::ReadingBattery {
            self.fill_round_rect(pixmap, bat_rect.x, bat_rect.y, bat_rect.w, bat_rect.h, 10.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        let bat_pct = state.sys.telemetry.battery_pct;
        let bat_level = (bat_pct as f32 / 100.0) * bat_fill_t;
        draw_battery_cell(
            pixmap,
            (x0 + 14.0) * scale,
            (y + 4.0) * scale,
            19.0 * scale,
            30.0 * scale,
            bat_level,
            with_alpha(pal.ink, 0.85 * alpha),
            with_alpha(pal.healthy_fill_top, alpha),
            with_alpha(pal.healthy_fill_bot, alpha),
            4.0 * scale,
        );
        self.draw_text(
            pixmap,
            &format!("{}%", bat_pct),
            x0 + 40.0,
            y + 11.0,
            13.0,
            true,
            with_alpha(pal.ink, alpha),
            scale,
        );
        let bat_status = if state.sys.telemetry.battery_charging { "Charging" } else { "On battery" };
        self.draw_text_center(pixmap, bat_status, x0 + read_w * 0.5, y + 43.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
        self.hits.push(HitTarget { rect: bat_rect, id: HoverId::ReadingBattery });

        // 4b. Processor
        let cx1 = x0 + read_w + 6.0;
        let cpu_pct = state.sys.telemetry.cpu_pct;
        let cpu_lit = ((cpu_pct as f32 / 100.0) * 20.0).round() as usize;
        self.draw_matrix_reading(
            pixmap,
            cx1,
            y,
            read_w,
            &format!("{}%", cpu_pct),
            "Processor",
            cpu_lit,
            pal.cpu,
            state.hovered == HoverId::ReadingCpu,
            HoverId::ReadingCpu,
            open_s,
            pal,
            scale,
            alpha,
        );

        // 4c. Memory
        let cx2 = x0 + (read_w + 6.0) * 2.0;
        let mem_gb = state.sys.telemetry.mem_used_gb;
        let mem_lit = ((state.sys.telemetry.mem_pct as f32 / 100.0) * 20.0).round() as usize;
        self.draw_matrix_reading(
            pixmap,
            cx2,
            y,
            read_w,
            &format!("{:.1} GB", mem_gb),
            "Memory",
            mem_lit,
            pal.mem,
            state.hovered == HoverId::ReadingMem,
            HoverId::ReadingMem,
            open_s,
            pal,
            scale,
            alpha,
        );

        // 4d. Graphics
        let cx3 = x0 + (read_w + 6.0) * 3.0;
        let gpu_pct = state.sys.telemetry.gpu_pct;
        let gpu_lit = ((gpu_pct as f32 / 100.0) * 20.0).round() as usize;
        self.draw_matrix_reading(
            pixmap,
            cx3,
            y,
            read_w,
            &format!("{}%", gpu_pct),
            "Graphics",
            gpu_lit,
            pal.gpu,
            state.hovered == HoverId::ReadingGpu,
            HoverId::ReadingGpu,
            open_s,
            pal,
            scale,
            alpha,
        );

        y += 72.0;

        // --- 5. FOOTER: Devices row ---
        let dev_rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 40.0 };
        if state.hovered == HoverId::DevicesRow {
            self.fill_round_rect(pixmap, dev_rect.x, dev_rect.y, dev_rect.w, dev_rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        draw_icon(pixmap, Icon::Gamepad, x0 * scale, (y + 9.0) * scale, 22.0 * scale, with_alpha(pal.ink, 0.90 * alpha));
        self.draw_text(pixmap, "Devices", x0 + 34.0, y + 12.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
        draw_icon(pixmap, Icon::ChevronRight, (x0 + inner_w - 16.0) * scale, (y + 11.0) * scale, 18.0 * scale, with_alpha(pal.dim, alpha));
        self.hits.push(HitTarget { rect: dev_rect, id: HoverId::DevicesRow });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_radio_row(
        &mut self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        icon: Icon,
        title: &str,
        subtitle: &str,
        sub_color: Color,
        toggle_t: f32,
        row_hovered: bool,
        sw_hovered: bool,
        row_id: HoverId,
        sw_id: HoverId,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let row_rect = RectF { x: x - 4.0, y: y - 2.0, w: w - SWITCH_W - 6.0, h: 44.0 };
        if row_hovered {
            self.fill_round_rect(pixmap, row_rect.x, row_rect.y, row_rect.w, row_rect.h, 8.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        let ic_color = with_alpha(pal.ink, lerp(0.55, 0.95, toggle_t) * alpha);
        draw_icon(pixmap, icon, x * scale, (y + 9.0) * scale, 22.0 * scale, ic_color);
        self.draw_text(pixmap, title, x + 32.0, y + 4.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, subtitle, x + 32.0, y + 22.0, 12.0, false, with_alpha(sub_color, alpha), scale);
        self.hits.push(HitTarget { rect: row_rect, id: row_id });

        let sw_x = x + w - SWITCH_W;
        let sw_y = y + 12.0;
        self.draw_switch(pixmap, sw_x, sw_y, toggle_t, sw_hovered, pal, scale, alpha);
        self.hits.push(HitTarget {
            rect: RectF { x: sw_x - 4.0, y: sw_y - 6.0, w: SWITCH_W + 8.0, h: SWITCH_H + 12.0 },
            id: sw_id,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_switch(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        t: f32,
        hovered: bool,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let track_color = lerp_color(pal.track, pal.switch_on, t);
        self.fill_round_rect(pixmap, x, y, SWITCH_W, SWITCH_H, SWITCH_H * 0.5, with_alpha(track_color, alpha), scale);
        if hovered {
            self.stroke_round_rect(
                pixmap,
                x - 1.5,
                y - 1.5,
                SWITCH_W + 3.0,
                SWITCH_H + 3.0,
                (SWITCH_H + 3.0) * 0.5,
                1.5,
                rgba(255, 255, 255, 0.30 * alpha),
                scale,
            );
        }
        let knob_x = x + 2.0 + t * (SWITCH_W - SWITCH_KNOB - 4.0);
        let knob_y = y + 2.0;
        let knob_color = lerp_color(rgba(255, 255, 255, 0.96), pal.switch_knob, t);
        self.fill_round_rect(pixmap, knob_x, knob_y, SWITCH_KNOB, SWITCH_KNOB, SWITCH_KNOB * 0.5, with_alpha(knob_color, alpha), scale);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_meter(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        ticks: usize,
        value: f32,
        muted: bool,
        hover_t: f32,
        base_tick_h: f32,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let lit_count = (value.clamp(0.0, 1.0) * ticks as f32).round() as usize;
        let step = w / ticks as f32;
        let tick_w = (if ticks > 40 { 2.0_f32 } else { 3.0_f32 }).min(step * 0.55);
        let tick_h = base_tick_h * lerp(1.0, 1.22, hover_t);
        let cy = y + h * 0.5;

        for i in 0..ticks {
            let tx = x + i as f32 * step + (step - tick_w) * 0.5;
            let ty = cy - tick_h * 0.5;
            let is_lit = i < lit_count;
            let op = if is_lit {
                if muted { 0.38 } else { 0.94 }
            } else {
                0.24
            };
            self.fill_round_rect(
                pixmap,
                tx,
                ty,
                tick_w,
                tick_h,
                tick_w * 0.5,
                with_alpha(pal.ink, op * alpha),
                scale,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_matrix_reading(
        &mut self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        value_str: &str,
        label: &str,
        lit_count: usize,
        lit_color: Color,
        hovered: bool,
        id: HoverId,
        open_s: f32,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let rect = RectF { x: x - 2.0, y: y - 4.0, w: w + 4.0, h: 66.0 };
        if hovered {
            self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 10.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        self.draw_text_center(pixmap, value_str, x + w * 0.5, y + 1.0, 13.0, true, with_alpha(pal.ink, alpha), scale);

        // 2 rows x 10 cols dot matrix (`4x4px`, `2px` gap, staggered 18ms reveal)
        let dot = 4.0;
        let gap = 2.0;
        let mat_w = 10.0 * dot + 9.0 * gap;
        let mx = x + (w - mat_w) * 0.5;
        let my = y + 22.0;
        for row in 0..2 {
            for col in 0..10 {
                let idx = row * 10 + col;
                let dx = mx + col as f32 * (dot + gap);
                let dy = my + row as f32 * (dot + gap);
                let is_lit = idx < lit_count;
                let c = if is_lit {
                    let delay = idx as f32 * 0.018;
                    let t = ((open_s - delay) / 0.20).clamp(0.0, 1.0);
                    lerp_color(pal.dot_off, lit_color, t)
                } else {
                    pal.dot_off
                };
                self.fill_round_rect(pixmap, dx, dy, dot, dot, 1.0, with_alpha(c, alpha), scale);
            }
        }

        self.draw_text_center(pixmap, label, x + w * 0.5, y + 43.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
        self.hits.push(HitTarget { rect, id });
    }

    // --- SUB-VIEWS ---

    fn draw_sub_header(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        y: f32,
        title: &str,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) -> f32 {
        let x0 = ox + BODY_PAD_X;
        let back_rect = RectF { x: x0 - 6.0, y: y + 4.0, w: 30.0, h: 30.0 };
        if state.hovered == HoverId::BackBtn {
            self.fill_round_rect(pixmap, back_rect.x, back_rect.y, back_rect.w, back_rect.h, 8.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        draw_icon(pixmap, Icon::ChevronLeft, x0 * scale, (y + 10.0) * scale, 18.0 * scale, with_alpha(pal.ink, alpha));
        self.hits.push(HitTarget { rect: back_rect, id: HoverId::BackBtn });
        self.draw_text(pixmap, title, x0 + 28.0, y + 10.0, 16.5, true, with_alpha(pal.ink, alpha), scale);
        y + 44.0
    }

    fn draw_wifi_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Wi-Fi", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        self.draw_text(pixmap, if state.wifi_on { &state.wifi_name } else { "Wi-Fi is Off" }, x0, y + 2.0, 15.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, if state.wifi_on { "Connected, secured" } else { "Turn on to connect" }, x0, y + 22.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        let sw_x = x0 + inner_w - SWITCH_W;
        self.draw_switch(pixmap, sw_x, y + 10.0, state.anim_wifi.current, state.hovered == HoverId::WifiSwitch, pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: sw_x - 4.0, y: y + 4.0, w: SWITCH_W + 8.0, h: 30.0 }, id: HoverId::WifiSwitch });

        y += 52.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text(pixmap, "Other networks", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        draw_icon(pixmap, Icon::Refresh, (x0 + inner_w - 16.0) * scale, (y - 2.0) * scale, 16.0 * scale, with_alpha(pal.dim, alpha));
        y += 28.0;

        for (i, (name, sub)) in [("Studio", "Saved, secured"), ("Guest", "Saved, secured"), ("Office-5G", "Secured")].iter().enumerate() {
            let rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 48.0 };
            if state.hovered == HoverId::SubItem(i) {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
            }
            draw_icon(pixmap, Icon::Wifi, (x0 + 4.0) * scale, (y + 13.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.85 * alpha));
            self.draw_text(pixmap, name, x0 + 34.0, y + 6.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, sub, x0 + 34.0, y + 25.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
            draw_icon(pixmap, Icon::Lock, (x0 + inner_w - 18.0) * scale, (y + 15.0) * scale, 15.0 * scale, with_alpha(pal.dim, alpha));
            self.hits.push(HitTarget { rect, id: HoverId::SubItem(i) });
            y += 54.0;
        }
    }

    fn draw_bluetooth_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Bluetooth", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        let status = if state.bt_on { "On, 1 device connected" } else { "Off" };
        self.draw_text(pixmap, status, x0, y + 8.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
        let sw_x = x0 + inner_w - SWITCH_W;
        self.draw_switch(pixmap, sw_x, y + 6.0, state.anim_bt.current, state.hovered == HoverId::BtSwitch, pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: sw_x - 4.0, y, w: SWITCH_W + 8.0, h: 30.0 }, id: HoverId::BtSwitch });

        y += 46.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text(pixmap, "My devices", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 28.0;

        self.fill_round_rect(pixmap, x0 - 2.0, y, inner_w + 4.0, 56.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, Icon::Bluetooth, (x0 + 10.0) * scale, (y + 17.0) * scale, 22.0 * scale, with_alpha(pal.active, alpha));
        self.draw_text(pixmap, "Headphones", x0 + 42.0, y + 10.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, "Connected · WH-1000XM5", x0 + 42.0, y + 30.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
        self.draw_text_right(pixmap, "72%", x0 + inner_w - 10.0, y + 20.0, 13.0, true, with_alpha(pal.healthy, alpha), scale);
    }

    fn draw_display_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Display", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 26.0;

        // 160x160 rotary Brightness dial with 51 radial ticks in a 270° arc
        let cx = ox + PANEL_W * 0.5;
        let cy = y + 86.0;
        let r = 74.0;
        self.dial_center = (cx, cy, r);
        let tf = Transform::from_scale(scale, scale);

        let ticks = 51;
        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;
        let lit_ticks = ((state.brightness / 100.0) * ticks as f32).round() as usize;

        for i in 0..ticks {
            let deg = start_deg + sweep_deg * (i as f32 / (ticks - 1) as f32);
            let a = deg.to_radians();
            let r_in = r - 12.0;
            let r_out = if i % 5 == 0 { r } else { r - 3.0 };
            let mut pb = PathBuilder::new();
            pb.move_to(cx + a.cos() * r_in, cy + a.sin() * r_in);
            pb.line_to(cx + a.cos() * r_out, cy + a.sin() * r_out);
            if let Some(path) = pb.finish() {
                let mut p = Paint::default();
                let op = if i < lit_ticks { 0.92 } else { 0.22 };
                p.set_color(with_alpha(pal.ink, op * alpha));
                p.anti_alias = true;
                let st = Stroke { width: 2.2, line_cap: LineCap::Round, ..Stroke::default() };
                pixmap.stroke_path(&path, &p, &st, tf, None);
            }
        }

        // Inner circular glass knob
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, 46.0);
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(with_alpha(pal.card_bg, alpha));
            p.anti_alias = true;
            pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            let mut sp = Paint::default();
            sp.set_color(with_alpha(pal.glass_inner_border, alpha));
            sp.anti_alias = true;
            pixmap.stroke_path(&path, &sp, &Stroke { width: 1.5, ..Stroke::default() }, tf, None);
        }

        let b_str = format!("{}%", state.brightness.round() as u32);
        self.draw_text_center(pixmap, &b_str, cx, cy - 12.0, 26.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text_center(pixmap, "Brightness", cx, cy + 16.0, 11.5, false, with_alpha(pal.dim, alpha), scale);

        // Indicator dot riding cleanly along the knob rim
        let indicator_a = (start_deg + sweep_deg * (state.brightness / 100.0)).to_radians();
        let mut pb = PathBuilder::new();
        pb.push_circle(cx + indicator_a.cos() * 46.0, cy + indicator_a.sin() * 46.0, 4.0);
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(with_alpha(pal.active, alpha));
            p.anti_alias = true;
            pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
        }

        y += 196.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 18.0;

        // Night light toggle row
        draw_icon(pixmap, Icon::NightLight, x0 * scale, (y + 3.0) * scale, 22.0 * scale, with_alpha(if state.night_light { pal.active } else { pal.ink }, alpha));
        self.draw_text(pixmap, "Night light", x0 + 34.0, y + 6.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
        let sw_x = x0 + inner_w - SWITCH_W;
        self.draw_switch(pixmap, sw_x, y + 5.0, if state.night_light { 1.0 } else { 0.0 }, state.hovered == HoverId::Quick(5), pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: x0, y, w: inner_w, h: 34.0 }, id: HoverId::Quick(5) });
    }

    fn draw_sound_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Sound", state, pal, scale, alpha);

        // Master 61-tick meter
        let pct_str = if state.muted { "Muted".into() } else { format!("{}%", state.volume.round() as u32) };
        self.draw_text(pixmap, &pct_str, x0, y + 4.0, 28.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text_right(pixmap, "Speakers", x0 + inner_w, y + 14.0, 13.0, false, with_alpha(pal.dim, alpha), scale);
        y += 42.0;

        self.volume_slider_rect = RectF { x: x0, y, w: inner_w, h: 34.0 };
        self.draw_meter(pixmap, x0, y, inner_w, 34.0, METER_TICKS_SOUND, state.volume / 100.0, state.muted, state.anim_meter_v_hover.current, 12.0, pal, scale, alpha);
        self.hits.push(HitTarget { rect: self.volume_slider_rect, id: HoverId::VolumeSlider });
        y += 46.0;

        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 12.0;
        self.draw_text(pixmap, "Output", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;

        let outputs = [("Speakers", "High Definition Audio Device"), ("WH-1000XM5", "Bluetooth headphones")];
        for (i, (name, desc)) in outputs.iter().enumerate() {
            let rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 46.0 };
            if state.output_idx == i {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 9.0, with_alpha(pal.card_active_bg, alpha), scale);
            } else if state.hovered == HoverId::SubItem(i) {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
            }
            self.draw_text(pixmap, name, x0 + 8.0, y + 6.0, 13.5, state.output_idx == i, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, desc, x0 + 8.0, y + 24.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
            if state.output_idx == i {
                draw_icon(pixmap, Icon::Check, (x0 + inner_w - 22.0) * scale, (y + 13.0) * scale, 18.0 * scale, with_alpha(pal.active, alpha));
            }
            self.hits.push(HitTarget { rect, id: HoverId::SubItem(i) });
            y += 50.0;
        }

        y += 6.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        // Microphone slider
        draw_icon(pixmap, Icon::Mic, x0 * scale, (y + 4.0) * scale, 18.0 * scale, with_alpha(pal.ink, alpha));
        self.draw_text(pixmap, "Microphone", x0 + 26.0, y + 5.0, 13.0, false, with_alpha(pal.ink, alpha), scale);
        self.mic_slider_rect = RectF { x: x0 + 124.0, y, w: inner_w - 170.0, h: 26.0 };
        self.draw_meter(pixmap, self.mic_slider_rect.x, y, self.mic_slider_rect.w, 26.0, 25, state.mic_volume / 100.0, false, 0.0, 8.0, pal, scale, alpha);
        self.draw_text_right(pixmap, &format!("{}%", state.mic_volume.round() as u32), x0 + inner_w, y + 6.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        y += 38.0;

        self.draw_text(pixmap, "Apps", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 22.0;

        self.draw_text(pixmap, "Media Player", x0, y + 5.0, 12.5, false, with_alpha(pal.ink, alpha), scale);
        self.app1_slider_rect = RectF { x: x0 + 124.0, y, w: inner_w - 170.0, h: 24.0 };
        self.draw_meter(pixmap, self.app1_slider_rect.x, y, self.app1_slider_rect.w, 24.0, 25, state.app_vol_media / 100.0, false, 0.0, 7.0, pal, scale, alpha);
        self.draw_text_right(pixmap, &format!("{}%", state.app_vol_media.round() as u32), x0 + inner_w, y + 5.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        y += 32.0;

        self.draw_text(pixmap, "System Sounds", x0, y + 5.0, 12.5, false, with_alpha(pal.ink, alpha), scale);
        self.app2_slider_rect = RectF { x: x0 + 124.0, y, w: inner_w - 170.0, h: 24.0 };
        self.draw_meter(pixmap, self.app2_slider_rect.x, y, self.app2_slider_rect.w, 24.0, 25, state.app_vol_sys / 100.0, false, 0.0, 7.0, pal, scale, alpha);
        self.draw_text_right(pixmap, &format!("{}%", state.app_vol_sys.round() as u32), x0 + inner_w, y + 5.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
    }

    fn draw_battery_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32, now: Instant) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Battery", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 22.0;

        let t = ease_horizon((now.duration_since(state.view_changed_at).as_secs_f32() / 0.75).clamp(0.0, 1.0));
        let bat = state.sys.telemetry.battery_pct;
        let health = state.sys.telemetry.battery_health;

        // Dual 70x162 battery cells
        let c1x = ox + PANEL_W * 0.28 - 35.0;
        let c2x = ox + PANEL_W * 0.72 - 35.0;
        draw_battery_cell(
            pixmap, c1x * scale, y * scale, 70.0 * scale, 152.0 * scale,
            (bat as f32 / 100.0) * t,
            with_alpha(pal.ink, 0.85 * alpha),
            with_alpha(pal.healthy_fill_top, alpha),
            with_alpha(pal.healthy_fill_bot, alpha),
            12.0 * scale,
        );
        self.draw_text_center(pixmap, &format!("{}%", bat), c1x + 35.0, y + 166.0, 24.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text_center(pixmap, if state.sys.telemetry.battery_charging { "Charge · Charging" } else { "Charge" }, c1x + 35.0, y + 196.0, 12.0, false, with_alpha(pal.dim, alpha), scale);

        draw_battery_cell(
            pixmap, c2x * scale, y * scale, 70.0 * scale, 152.0 * scale,
            (health as f32 / 100.0) * t,
            with_alpha(pal.ink, 0.85 * alpha),
            with_alpha(pal.active, 0.78 * alpha),
            with_alpha(pal.active, 0.92 * alpha),
            12.0 * scale,
        );
        self.draw_text_center(pixmap, &format!("{}%", health), c2x + 35.0, y + 166.0, 24.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_text_center(pixmap, "Health", c2x + 35.0, y + 196.0, 12.0, false, with_alpha(pal.dim, alpha), scale);

        y += 232.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;
        self.draw_text(pixmap, "Power mode", x0, y, 12.5, true, with_alpha(pal.dim, alpha), scale);
        y += 26.0;

        let modes = [("Efficiency", PowerMode::Efficiency), ("Balanced", PowerMode::Balanced), ("Performance", PowerMode::Performance)];
        let seg_w = (inner_w - 8.0) / 3.0;
        for (i, (label, mode)) in modes.iter().enumerate() {
            let sx = x0 + i as f32 * (seg_w + 4.0);
            let rect = RectF { x: sx, y, w: seg_w, h: 34.0 };
            let active = state.power_mode == *mode;
            let bg = if active { pal.switch_on } else { pal.card_bg };
            let tc = if active { pal.switch_knob } else { pal.ink };
            self.fill_round_rect(pixmap, sx, y, seg_w, 34.0, 9.0, with_alpha(bg, alpha), scale);
            self.draw_text_center(pixmap, label, sx + seg_w * 0.5, y + 9.0, 12.5, active, with_alpha(tc, alpha), scale);
            self.hits.push(HitTarget { rect, id: HoverId::SubItem(i) });
        }
    }

    fn draw_hardware_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Hardware", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;

        self.draw_text(pixmap, "Last minute", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 22.0;

        // Multi-series line chart
        let ch = 150.0;
        self.fill_round_rect(pixmap, x0, y, inner_w, ch, 12.0, with_alpha(pal.card_bg, alpha), scale);
        let tf = Transform::from_scale(scale, scale);

        // Horizontal gridlines
        for g in 1..4 {
            let gy = y + ch * (g as f32 / 4.0);
            let mut pb = PathBuilder::new();
            pb.move_to(x0 + 8.0, gy);
            pb.line_to(x0 + inner_w - 8.0, gy);
            if let Some(path) = pb.finish() {
                let mut p = Paint::default();
                p.set_color(with_alpha(pal.hair, alpha));
                pixmap.stroke_path(&path, &p, &Stroke { width: 1.0, ..Stroke::default() }, tf, None);
            }
        }

        self.draw_series(pixmap, x0 + 8.0, y + 8.0, inner_w - 16.0, ch - 16.0, &state.mem_hist, pal.mem, alpha, tf);
        self.draw_series(pixmap, x0 + 8.0, y + 8.0, inner_w - 16.0, ch - 16.0, &state.cpu_hist, pal.cpu, alpha, tf);
        self.draw_series(pixmap, x0 + 8.0, y + 8.0, inner_w - 16.0, ch - 16.0, &state.gpu_hist, pal.gpu, alpha, tf);

        y += ch + 22.0;
        let t = &state.sys.telemetry;
        let rows = [
            (pal.cpu, &t.cpu_name, format!("{}% · {} cores", t.cpu_pct, t.cpu_cores)),
            (pal.mem, &String::from("Memory"), format!("{:.1} / {:.1} GB ({}%)", t.mem_used_gb, t.mem_total_gb, t.mem_pct)),
            (pal.gpu, &t.gpu_name, format!("{}% usage", t.gpu_pct)),
        ];
        for (dot_c, title, val) in rows {
            self.fill_round_rect(pixmap, x0, y + 6.0, 10.0, 10.0, 5.0, with_alpha(dot_c, alpha), scale);
            self.draw_text(pixmap, title, x0 + 20.0, y + 3.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, &val, x0 + 20.0, y + 22.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
            y += 48.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_series(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        data: &std::collections::VecDeque<f32>,
        color: Color,
        alpha: f32,
        tf: Transform,
    ) {
        if data.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::new();
        for (i, v) in data.iter().enumerate() {
            let px = x + (i as f32 / (data.len() - 1) as f32) * w;
            let py = y + h - (v.clamp(0.0, 100.0) / 100.0) * h;
            if i == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(with_alpha(color, alpha));
            p.anti_alias = true;
            let st = Stroke { width: 2.0, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Stroke::default() };
            pixmap.stroke_path(&path, &p, &st, tf, None);
        }
    }

    fn draw_devices_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Devices", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 18.0;

        self.draw_text(pixmap, "Awake · 1 device", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;
        self.fill_round_rect(pixmap, x0, y, inner_w, 58.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, Icon::Bluetooth, (x0 + 12.0) * scale, (y + 18.0) * scale, 22.0 * scale, with_alpha(pal.active, alpha));
        self.draw_text(pixmap, "Headphones", x0 + 44.0, y + 11.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, "Connected", x0 + 44.0, y + 31.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
        self.draw_text_right(pixmap, "72%", x0 + inner_w - 14.0, y + 21.0, 13.0, true, with_alpha(pal.healthy, alpha), scale);

        y += 78.0;
        self.draw_text(pixmap, "Drives", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;
        self.fill_round_rect(pixmap, x0, y, inner_w, 58.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, Icon::Drives, (x0 + 12.0) * scale, (y + 18.0) * scale, 22.0 * scale, with_alpha(pal.ink, alpha));
        self.draw_text(pixmap, "System Drive", x0 + 44.0, y + 11.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, "Healthy · SSD", x0 + 44.0, y + 31.0, 11.5, false, with_alpha(pal.healthy, alpha), scale);
    }

    fn draw_today_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, _state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = body_y + 14.0;

        self.draw_text(pixmap, "WEDNESDAY", x0, y, 11.5, true, with_alpha(pal.active, alpha), scale);
        self.draw_text(pixmap, "December 23, 2026", x0, y + 18.0, 22.0, true, with_alpha(pal.ink, alpha), scale);
        y += 56.0;

        // World clocks
        let half = (inner_w - 12.0) * 0.5;
        for (i, (city, tz, time)) in [("New York", "-5:00", "02:53"), ("Tokyo", "+9:00", "16:53")].iter().enumerate() {
            let cx = x0 + i as f32 * (half + 12.0);
            self.fill_round_rect(pixmap, cx, y, half, 58.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
            self.draw_text(pixmap, city, cx + 12.0, y + 10.0, 12.5, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, tz, cx + 12.0, y + 30.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
            self.draw_text_right(pixmap, time, cx + half - 12.0, y + 20.0, 18.0, false, with_alpha(pal.ink, alpha), scale);
        }
        y += 74.0;

        // Mini calendar grid
        let days = ["M", "T", "W", "T", "F", "S", "S"];
        let cw = inner_w / 7.0;
        for (i, d) in days.iter().enumerate() {
            self.draw_text_center(pixmap, d, x0 + i as f32 * cw + cw * 0.5, y, 11.0, true, with_alpha(pal.dim, alpha), scale);
        }
        y += 22.0;
        // Dec 2026 starts on Tuesday (index 1)
        for day in 1..=31 {
            let slot = day as usize;
            let col = slot % 7;
            let row = slot / 7;
            let dx = x0 + col as f32 * cw + cw * 0.5;
            let dy = y + row as f32 * 28.0;
            let is_today = day == 23;
            if is_today {
                self.fill_round_rect(pixmap, dx - 12.0, dy - 4.0, 24.0, 24.0, 12.0, with_alpha(pal.switch_on, alpha), scale);
            }
            let tc = if is_today { pal.switch_knob } else { pal.ink };
            self.draw_text_center(pixmap, &day.to_string(), dx, dy + 2.0, 12.0, is_today, with_alpha(tc, alpha), scale);
        }
        y += 154.0;

        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text(pixmap, "Agenda", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 22.0;
        for (t, ev) in [("10:00", "Design review"), ("14:30", "Rust control panel build")] {
            self.fill_round_rect(pixmap, x0, y, 3.5, 28.0, 2.0, with_alpha(pal.active, alpha), scale);
            self.draw_text(pixmap, ev, x0 + 12.0, y + 2.0, 13.0, false, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, t, x0 + 12.0, y + 17.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
            y += 38.0;
        }
    }

    fn draw_glasslive_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = body_y + 14.0;

        self.fill_round_rect(pixmap, x0, y, inner_w, 150.0, 16.0, with_alpha(pal.card_bg, alpha), scale);
        self.draw_text(pixmap, "Daylight", x0 + 18.0, y + 104.0, 17.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, "Live wallpaper · Glass adapts automatically", x0 + 18.0, y + 126.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
        y += 170.0;

        self.draw_text(pixmap, "Playback", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 28.0;
        self.draw_text(pixmap, "Play on battery", x0, y + 4.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_switch(pixmap, x0 + inner_w - SWITCH_W, y + 2.0, if state.play_on_battery { 1.0 } else { 0.0 }, false, pal, scale, alpha);
        y += 48.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;
        self.draw_text(pixmap, "Theme mode", x0, y + 4.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
        self.draw_switch(pixmap, x0 + inner_w - SWITCH_W, y + 2.0, state.anim_dark.current, state.hovered == HoverId::Quick(1), pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: x0, y, w: inner_w, h: 30.0 }, id: HoverId::Quick(1) });
    }

    fn draw_notifications_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Notifications", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;

        if state.notifications.is_empty() {
            self.draw_text_center(pixmap, "No new notifications", ox + PANEL_W * 0.5, y + 60.0, 13.5, false, with_alpha(pal.dim, alpha), scale);
            return;
        }

        for (app, body) in &state.notifications {
            self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
            self.draw_text(pixmap, app, x0 + 14.0, y + 10.0, 13.0, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, body, x0 + 14.0, y + 30.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
            y += 66.0;
        }

        let clear_rect = RectF { x: x0 + inner_w - 86.0, y: y + 4.0, w: 86.0, h: 30.0 };
        self.fill_round_rect(pixmap, clear_rect.x, clear_rect.y, clear_rect.w, clear_rect.h, 8.0, with_alpha(pal.card_bg, alpha), scale);
        self.draw_text_center(pixmap, "Clear All", clear_rect.x + 43.0, clear_rect.y + 8.0, 12.0, true, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: clear_rect, id: HoverId::SubItem(99) });
    }

    // --- DRAWING PRIMITIVES ---

    fn draw_divider(&self, pixmap: &mut Pixmap, x: f32, y: f32, w: f32, pal: &Palette, scale: f32, alpha: f32) {
        self.fill_round_rect(pixmap, x, y, w, 1.0, 0.0, with_alpha(pal.hair, alpha), scale);
    }

    fn fill_round_rect(&self, pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color, scale: f32) {
        let mut pb = PathBuilder::new();
        rounded_rect_path(&mut pb, x, y, w, h, r);
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(color);
            p.anti_alias = true;
            pixmap.fill_path(&path, &p, FillRule::Winding, Transform::from_scale(scale, scale), None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_round_rect(&self, pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, stroke_w: f32, color: Color, scale: f32) {
        let mut pb = PathBuilder::new();
        rounded_rect_path(&mut pb, x, y, w, h, r);
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(color);
            p.anti_alias = true;
            pixmap.stroke_path(&path, &p, &Stroke { width: stroke_w, ..Stroke::default() }, Transform::from_scale(scale, scale), None);
        }
    }

    fn measure_text(&mut self, text: &str, px_size: f32, bold: bool, scale: f32) -> f32 {
        let size_key = (px_size * scale).round().max(1.0) as u16;
        let mut total = 0.0_f32;
        for ch in text.chars() {
            let entry = self.get_glyph(ch, size_key, bold);
            total += entry.0.advance_width;
        }
        total / scale
    }

    fn get_glyph(&mut self, ch: char, size_px: u16, bold: bool) -> &(Metrics, Vec<u8>) {
        let key = (ch, size_px, bold);
        if !self.glyph_cache.contains_key(&key) {
            let font = if bold { &self.font_bold } else { &self.font_regular };
            let (m, b) = font.rasterize(ch, size_px as f32);
            self.glyph_cache.insert(key, (m, b));
        }
        self.glyph_cache.get(&key).unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        pixmap: &mut Pixmap,
        text: &str,
        x: f32,
        y: f32,
        px_size: f32,
        bold: bool,
        color: Color,
        scale: f32,
    ) -> f32 {
        let size_key = (px_size * scale).round().max(1.0) as u16;
        let baseline = (y * scale) + (px_size * scale * 0.82);
        let mut pen_x = x * scale;
        let cr = color.red();
        let cg = color.green();
        let cb = color.blue();
        let ca = color.alpha();

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;

        for ch in text.chars() {
            let (metrics, bitmap) = {
                let g = self.get_glyph(ch, size_key, bold);
                (g.0, g.1.clone())
            };
            let gx = (pen_x + metrics.xmin as f32).round() as i32;
            let gy = (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;
            let data = pixmap.data_mut();

            for row in 0..metrics.height {
                let dy = gy + row as i32;
                if dy < 0 || dy >= ph {
                    continue;
                }
                for col in 0..metrics.width {
                    let dx = gx + col as i32;
                    if dx < 0 || dx >= pw {
                        continue;
                    }
                    let cov = bitmap[row * metrics.width + col] as f32 / 255.0;
                    if cov <= 0.004 {
                        continue;
                    }
                    let sa = ca * cov;
                    let idx = ((dy * pw + dx) * 4) as usize;
                    // Premultiplied alpha source-over blend into tiny-skia Pixmap
                    let dr = data[idx] as f32 / 255.0;
                    let dg = data[idx + 1] as f32 / 255.0;
                    let db = data[idx + 2] as f32 / 255.0;
                    let da = data[idx + 3] as f32 / 255.0;
                    let inv = 1.0 - sa;
                    data[idx] = ((cr * sa + dr * inv).clamp(0.0, 1.0) * 255.0) as u8;
                    data[idx + 1] = ((cg * sa + dg * inv).clamp(0.0, 1.0) * 255.0) as u8;
                    data[idx + 2] = ((cb * sa + db * inv).clamp(0.0, 1.0) * 255.0) as u8;
                    data[idx + 3] = ((sa + da * inv).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
            pen_x += metrics.advance_width;
        }
        (pen_x / scale) - x
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_right(&mut self, pixmap: &mut Pixmap, text: &str, right_x: f32, y: f32, px_size: f32, bold: bool, color: Color, scale: f32) {
        let w = self.measure_text(text, px_size, bold, scale);
        self.draw_text(pixmap, text, right_x - w, y, px_size, bold, color, scale);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_center(&mut self, pixmap: &mut Pixmap, text: &str, center_x: f32, y: f32, px_size: f32, bold: bool, color: Color, scale: f32) {
        let w = self.measure_text(text, px_size, bold, scale);
        self.draw_text(pixmap, text, center_x - w * 0.5, y, px_size, bold, color, scale);
    }

    pub fn hit_test(&self, px: f32, py: f32) -> HoverId {
        for h in self.hits.iter().rev() {
            if h.rect.contains(px, py) {
                return h.id;
            }
        }
        HoverId::None
    }
}

fn load_first_font(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

fn blend_palette(a: &Palette, b: &Palette, t: f32) -> Palette {
    if t <= 0.001 {
        return *a;
    }
    if t >= 0.999 {
        return *b;
    }
    Palette {
        ink: lerp_color(a.ink, b.ink, t),
        dim: lerp_color(a.dim, b.dim, t),
        hair: lerp_color(a.hair, b.hair, t),
        active: lerp_color(a.active, b.active, t),
        switch_on: lerp_color(a.switch_on, b.switch_on, t),
        switch_knob: lerp_color(a.switch_knob, b.switch_knob, t),
        track: lerp_color(a.track, b.track, t),
        hover_bg: lerp_color(a.hover_bg, b.hover_bg, t),
        glass_tint: lerp_color(a.glass_tint, b.glass_tint, t),
        glass_inner_border: lerp_color(a.glass_inner_border, b.glass_inner_border, t),
        outer_shadow: lerp_color(a.outer_shadow, b.outer_shadow, t),
        cpu: lerp_color(a.cpu, b.cpu, t),
        mem: lerp_color(a.mem, b.mem, t),
        gpu: lerp_color(a.gpu, b.gpu, t),
        healthy: lerp_color(a.healthy, b.healthy, t),
        healthy_fill_top: lerp_color(a.healthy_fill_top, b.healthy_fill_top, t),
        healthy_fill_bot: lerp_color(a.healthy_fill_bot, b.healthy_fill_bot, t),
        charge: lerp_color(a.charge, b.charge, t),
        dot_off: lerp_color(a.dot_off, b.dot_off, t),
        card_bg: lerp_color(a.card_bg, b.card_bg, t),
        card_active_bg: lerp_color(a.card_active_bg, b.card_active_bg, t),
        danger: lerp_color(a.danger, b.danger, t),
    }
}

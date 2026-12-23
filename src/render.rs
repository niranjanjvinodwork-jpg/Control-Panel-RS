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
    ease_horizon, lerp, lerp_color, rgba, with_alpha, GlassTheme, Palette, Skin, BODY_PAD_X,
    COL_GAP, METER_TICKS, METER_TICKS_SOUND, PANEL_H_CONTROLS, PANEL_RADIUS, PANEL_W, SWITCH_H,
    SWITCH_KNOB, SWITCH_W, TAB_BAR_H,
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

        let pal = state.theme.palette();

        // Fill window edge-to-edge with zero rectangular outer box margin
        let px = 0.0_f32;
        let py = 0.0_f32;
        let panel_w = w;
        let panel_h = h;
        self.panel_rect = RectF { x: px, y: py, w: panel_w, h: panel_h };

        pixmap.fill(Color::TRANSPARENT);
        self.draw_desktop_backdrop(pixmap, w, h, state, scale);

        // Panel unfold animation (`0.26s`, cubic-bezier(0.2, 0.78, 0.22, 1))
        let open_elapsed = now.duration_since(state.open_at).as_secs_f32();
        let open_t = ease_horizon((open_elapsed / 0.26).clamp(0.0, 1.0));
        let alpha_mult = open_t;
        let panel_dy = (1.0 - open_t) * -6.0;

        // Draw frosted glass panel surface flush to window bounds
        self.draw_glass_panel(pixmap, px, py + panel_dy, panel_w, panel_h, PANEL_RADIUS, &pal, state, scale, alpha_mult);

        let ox = px;
        let oy = py + panel_dy;

        // Header tabs (`.h-tabs`)
        self.draw_tab_bar(pixmap, ox, oy, panel_w, state, &pal, scale, alpha_mult);

        // Sub-view roll transition (`0.22s`, translateY 6px -> 0)
        let view_elapsed = now.duration_since(state.view_changed_at).as_secs_f32();
        let view_t = ease_horizon((view_elapsed / 0.22).clamp(0.0, 1.0));
        let body_y = oy + TAB_BAR_H + (1.0 - view_t) * 6.0;
        let body_alpha = alpha_mult * lerp(0.25, 1.0, view_t);

        match state.view {
            View::Controls => match state.skin {
                Skin::Horizon => self.draw_controls_view(pixmap, ox, body_y, state, &pal, scale, body_alpha, now),
                Skin::Classic => self.draw_classic_controls(pixmap, ox, body_y, state, &pal, scale, body_alpha),
                Skin::Aurora => self.draw_aurora_controls(pixmap, ox, body_y, state, &pal, scale, body_alpha),
                Skin::Deck => self.draw_deck_controls(pixmap, ox, body_y, state, &pal, scale, body_alpha),
            },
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
            rounded_rect_path(&mut pb, ox, oy, panel_w, panel_h, PANEL_RADIUS);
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
        scale: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);
        let (top, mid, bot, glow_color, glow2) = state.theme.backdrop_colors();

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

        let dim = 1.0 - (1.0 - state.brightness / 100.0) * 0.32;
        let mut pb = PathBuilder::new();
        pb.push_circle(w * 0.72, h * 0.68, w * 0.56);
        if let Some(path) = pb.finish() {
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(w * 0.72, h * 0.68),
                Point::from_xy(w * 0.72, h * 0.68),
                w * 0.56,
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

        let mut pb = PathBuilder::new();
        pb.push_circle(w * 0.25, h * 0.22, w * 0.48);
        if let Some(path) = pb.finish() {
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(w * 0.25, h * 0.22),
                Point::from_xy(w * 0.25, h * 0.22),
                w * 0.48,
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
                p.set_color(rgba(0, 0, 0, (1.0 - dim).clamp(0.0, 0.45)));
                pixmap.fill_path(&path, &p, FillRule::Winding, tf, None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_glass_panel(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        pal: &Palette,
        state: &AppState,
        scale: f32,
        alpha_mult: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);

        let mut pb = PathBuilder::new();
        rounded_rect_path(&mut pb, x, y, w, h, r);
        if let Some(path) = pb.finish() {
            let top_tint = with_alpha(pal.glass_tint, alpha_mult * 1.10);
            let bot_tint = with_alpha(
                if state.theme.is_dark() {
                    rgba(12, 20, 34, 0.80)
                } else {
                    rgba(218, 232, 238, 0.62)
                },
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

            let mut stroke_paint = Paint::default();
            stroke_paint.set_color(with_alpha(pal.glass_inner_border, alpha_mult));
            stroke_paint.anti_alias = true;
            let st = Stroke { width: 1.5, ..Stroke::default() };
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

        let bt_sub_str = state.bt_subtitle();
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

        // 8th slot right beside Live Captions: Accessibility (opens Windows Accessibility)
        {
            let rx = x1;
            let ry = y + 3.0 * 39.0;
            let hovered = state.hovered == HoverId::AccessibilityBtn;
            let rect = RectF { x: rx - 4.0, y: ry, w: col_w + 8.0, h: 35.0 };
            if hovered {
                self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 7.0, with_alpha(pal.hover_bg, alpha), scale);
            }
            draw_icon(pixmap, Icon::Accessibility, rx * scale, (ry + 7.5) * scale, 20.0 * scale, with_alpha(pal.ink, 0.90 * alpha));
            self.draw_text(pixmap, "Accessibility", rx + 30.0, ry + 10.5, 13.0, false, with_alpha(pal.ink, alpha), scale);
            draw_icon(pixmap, Icon::ChevronRight, (rx + col_w - 14.0) * scale, (ry + 9.5) * scale, 16.0 * scale, with_alpha(pal.dim, alpha));
            self.hits.push(HitTarget { rect, id: HoverId::AccessibilityBtn });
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

        // --- 5. FOOTER: Devices + Project + Media Controls (Prev / Play-Pause / Next) ---
        let dev_rect = RectF { x: x0 - 4.0, y, w: 122.0, h: 40.0 };
        if state.hovered == HoverId::DevicesRow {
            self.fill_round_rect(pixmap, dev_rect.x, dev_rect.y, dev_rect.w, dev_rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        draw_icon(pixmap, Icon::Gamepad, x0 * scale, (y + 9.0) * scale, 22.0 * scale, with_alpha(pal.ink, 0.90 * alpha));
        self.draw_text(pixmap, "Devices", x0 + 32.0, y + 12.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        draw_icon(pixmap, Icon::ChevronRight, (x0 + 96.0) * scale, (y + 11.0) * scale, 16.0 * scale, with_alpha(pal.dim, alpha));
        self.hits.push(HitTarget { rect: dev_rect, id: HoverId::DevicesRow });

        let proj_rect = RectF { x: x0 + 128.0, y, w: 112.0, h: 40.0 };
        if state.hovered == HoverId::ProjectBtn {
            self.fill_round_rect(pixmap, proj_rect.x, proj_rect.y, proj_rect.w, proj_rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
        }
        draw_icon(pixmap, Icon::Project, (x0 + 136.0) * scale, (y + 10.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.90 * alpha));
        self.draw_text(pixmap, "Project", x0 + 164.0, y + 12.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: proj_rect, id: HoverId::ProjectBtn });

        // Compact real Media transport buttons (Prev / Play-Pause / Next)
        let media_x = x0 + inner_w - 114.0;
        self.fill_round_rect(pixmap, media_x - 4.0, y + 4.0, 118.0, 32.0, 10.0, with_alpha(pal.card_bg, alpha), scale);
        for (i, (icon, id)) in [
            (Icon::MediaPrev, HoverId::MediaPrev),
            (Icon::MediaPlayPause, HoverId::MediaPlayPause),
            (Icon::MediaNext, HoverId::MediaNext),
        ].iter().enumerate() {
            let bx = media_x + i as f32 * 38.0;
            let brect = RectF { x: bx, y: y + 4.0, w: 34.0, h: 32.0 };
            if state.hovered == *id {
                self.fill_round_rect(pixmap, brect.x, brect.y, brect.w, brect.h, 8.0, with_alpha(pal.hover_bg, alpha), scale);
            }
            draw_icon(pixmap, *icon, (bx + 8.0) * scale, (y + 11.0) * scale, 18.0 * scale, with_alpha(pal.ink, 0.92 * alpha));
            self.hits.push(HitTarget { rect: brect, id: *id });
        }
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

    // --- ADDITIONAL GLASSLINE SKINS: CLASSIC, AURORA, DECK ---

    #[allow(clippy::too_many_arguments)]
    fn draw_pill_slider(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        value: f32,
        muted: bool,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let r = h * 0.5;
        self.fill_round_rect(pixmap, x, y, w, h, r, with_alpha(pal.track, alpha * 0.85), scale);
        let fill_w = (w * value.clamp(0.0, 1.0)).max(h);
        let fill_c = if muted { with_alpha(pal.dim, 0.55) } else { pal.switch_on };
        self.fill_round_rect(pixmap, x, y, fill_w.min(w), h, r, with_alpha(fill_c, alpha), scale);
        // Inner thumb dot
        let kx = (x + fill_w - h + 4.0).clamp(x + 4.0, x + w - h + 4.0);
        self.fill_round_rect(pixmap, kx, y + 4.0, h - 8.0, h - 8.0, (h - 8.0) * 0.5, with_alpha(pal.switch_knob, alpha), scale);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ring_gauge(
        &mut self,
        pixmap: &mut Pixmap,
        cx: f32,
        cy: f32,
        r: f32,
        pct: f32,
        color: Color,
        val_str: &str,
        label: &str,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let tf = Transform::from_scale(scale, scale);
        // Track circle
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, r);
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(with_alpha(pal.track, alpha));
            p.anti_alias = true;
            pixmap.stroke_path(&path, &p, &Stroke { width: 5.5, ..Stroke::default() }, tf, None);
        }
        // Progress arc
        let sweep = (pct.clamp(0.0, 100.0) / 100.0) * 359.0;
        let mut pb = PathBuilder::new();
        let start = -90.0_f32.to_radians();
        let end = (-90.0 + sweep).to_radians();
        for i in 0..=36 {
            let a = start + (end - start) * (i as f32 / 36.0);
            let px = cx + a.cos() * r;
            let py = cy + a.sin() * r;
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
            pixmap.stroke_path(&path, &p, &Stroke { width: 5.5, line_cap: LineCap::Round, ..Stroke::default() }, tf, None);
        }
        self.draw_text_center(pixmap, val_str, cx, cy - 8.0, 13.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text_center(pixmap, label, cx, cy + r + 10.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
    }

    fn draw_classic_controls(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        body_y: f32,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let half = (inner_w - 14.0) * 0.5;
        let mut y = body_y + 14.0;

        // 2x radio cards with blue circle icons
        for (i, (icon, title, sub, on, sw_id, row_id)) in [
            (Icon::Wifi, "Wi-Fi", if state.wifi_on { state.wifi_name.as_str() } else { "Off" }, state.wifi_on, HoverId::WifiSwitch, HoverId::WifiRow),
            (Icon::Bluetooth, "Bluetooth", if state.bt_on { if state.bt_devices.is_empty() { "Not connected" } else { "Connected" } } else { "Off" }, state.bt_on, HoverId::BtSwitch, HoverId::BtRow),
        ].iter().enumerate() {
            let cx = x0 + i as f32 * (half + 14.0);
            self.fill_round_rect(pixmap, cx, y, half, 66.0, 18.0, with_alpha(pal.card_bg, alpha), scale);
            let circ_c = if *on { pal.classic_blue } else { pal.track };
            self.fill_round_rect(pixmap, cx + 14.0, y + 14.0, 38.0, 38.0, 19.0, with_alpha(circ_c, alpha), scale);
            draw_icon(pixmap, *icon, (cx + 23.0) * scale, (y + 23.0) * scale, 20.0 * scale, rgba(255, 255, 255, if *on { 1.0 } else { 0.65 } * alpha));
            self.draw_text(pixmap, title, cx + 62.0, y + 16.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, sub, cx + 62.0, y + 36.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
            self.hits.push(HitTarget { rect: RectF { x: cx + 10.0, y: y + 10.0, w: 46.0, h: 46.0 }, id: *sw_id });
            self.hits.push(HitTarget { rect: RectF { x: cx + 56.0, y, w: half - 56.0, h: 66.0 }, id: *row_id });
        }

        y += 82.0;

        // Brightness & Sound pill slider cards
        self.fill_round_rect(pixmap, x0, y, inner_w, 64.0, 18.0, with_alpha(pal.card_bg, alpha), scale);
        self.draw_text(pixmap, "Brightness", x0 + 16.0, y + 10.0, 12.5, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text_right(pixmap, &format!("{}%", state.brightness.round() as u32), x0 + inner_w - 16.0, y + 10.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        self.brightness_slider_rect = RectF { x: x0 + 16.0, y: y + 32.0, w: inner_w - 32.0, h: 20.0 };
        self.draw_pill_slider(pixmap, x0 + 16.0, y + 32.0, inner_w - 32.0, 20.0, state.brightness / 100.0, false, pal, scale, alpha);
        self.hits.push(HitTarget { rect: self.brightness_slider_rect, id: HoverId::BrightnessSlider });
        y += 76.0;

        self.fill_round_rect(pixmap, x0, y, inner_w, 64.0, 18.0, with_alpha(pal.card_bg, alpha), scale);
        self.draw_text(pixmap, if state.muted { "Sound · Muted" } else { "Sound · Speakers" }, x0 + 16.0, y + 10.0, 12.5, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text_right(pixmap, &format!("{}%", state.volume.round() as u32), x0 + inner_w - 16.0, y + 10.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        self.volume_slider_rect = RectF { x: x0 + 16.0, y: y + 32.0, w: inner_w - 32.0, h: 20.0 };
        self.draw_pill_slider(pixmap, x0 + 16.0, y + 32.0, inner_w - 32.0, 20.0, state.volume / 100.0, state.muted, pal, scale, alpha);
        self.hits.push(HitTarget { rect: self.volume_slider_rect, id: HoverId::VolumeSlider });
        y += 80.0;

        // 6 circular quick-switch buttons (3x2 grid)
        let q_items: [(Icon, &str, usize); 6] = [
            (Icon::DoNotDisturb, "DND", 0),
            (Icon::DarkMode, "Dark", 1),
            (Icon::KeepAwake, "Awake", 2),
            (Icon::Airplane, "Plane", 3),
            (Icon::Hotspot, "Hotspot", 4),
            (Icon::NightLight, "Night", 5),
        ];
        let cw = inner_w / 3.0;
        for (i, (icon, label, idx)) in q_items.iter().enumerate() {
            let col = i % 3;
            let row = i / 3;
            let cx = x0 + col as f32 * cw + cw * 0.5;
            let cy = y + row as f32 * 70.0;
            let on = state.quick_state(*idx);
            let bg = if on { pal.classic_blue } else { pal.card_bg };
            let ic = if on { rgba(255, 255, 255, 1.0) } else { pal.ink };
            self.fill_round_rect(pixmap, cx - 22.0, cy, 44.0, 44.0, 22.0, with_alpha(bg, alpha), scale);
            draw_icon(pixmap, *icon, (cx - 10.0) * scale, (cy + 12.0) * scale, 20.0 * scale, with_alpha(ic, alpha));
            self.draw_text_center(pixmap, label, cx, cy + 48.0, 11.0, on, with_alpha(pal.dim, alpha), scale);
            self.hits.push(HitTarget { rect: RectF { x: cx - 26.0, y: cy - 2.0, w: 52.0, h: 64.0 }, id: HoverId::Quick(*idx) });
        }
        y += 146.0;

        // Hardware summary bar
        self.fill_round_rect(pixmap, x0, y, inner_w, 42.0, 14.0, with_alpha(pal.card_bg, alpha), scale);
        let summary = format!(
            "CPU {}%   ·   RAM {:.1} GB   ·   GPU {}%   ·   BAT {}%",
            state.sys.telemetry.cpu_pct,
            state.sys.telemetry.mem_used_gb,
            state.sys.telemetry.gpu_pct,
            state.sys.telemetry.battery_pct
        );
        self.draw_text_center(pixmap, &summary, ox + PANEL_W * 0.5, y + 14.0, 11.5, true, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: RectF { x: x0, y, w: inner_w, h: 42.0 }, id: HoverId::ReadingCpu });
        y += 52.0;

        // Devices row
        let dev_rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 36.0 };
        draw_icon(pixmap, Icon::Gamepad, x0 * scale, (y + 8.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.9 * alpha));
        self.draw_text(pixmap, "Devices", x0 + 30.0, y + 10.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        draw_icon(pixmap, Icon::ChevronRight, (x0 + inner_w - 16.0) * scale, (y + 9.0) * scale, 18.0 * scale, with_alpha(pal.dim, alpha));
        self.hits.push(HitTarget { rect: dev_rect, id: HoverId::DevicesRow });
    }

    fn draw_aurora_controls(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        body_y: f32,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let half = (inner_w - 14.0) * 0.5;
        let mut y = body_y + 14.0;

        // Pill cards for Wi-Fi & Bluetooth
        for (i, (icon, title, sub, on, sw_id, row_id)) in [
            (Icon::Wifi, "Wi-Fi", if state.wifi_on { state.wifi_name.as_str() } else { "Off" }, state.wifi_on, HoverId::WifiSwitch, HoverId::WifiRow),
            (Icon::Bluetooth, "Bluetooth", if state.bt_on { if state.bt_devices.is_empty() { "Not connected" } else { "Connected" } } else { "Off" }, state.bt_on, HoverId::BtSwitch, HoverId::BtRow),
        ].iter().enumerate() {
            let cx = x0 + i as f32 * (half + 14.0);
            let bg = if *on { pal.card_active_bg } else { pal.card_bg };
            self.fill_round_rect(pixmap, cx, y, half, 60.0, 30.0, with_alpha(bg, alpha), scale);
            self.stroke_round_rect(pixmap, cx, y, half, 60.0, 30.0, 1.2, with_alpha(if *on { pal.active } else { pal.glass_inner_border }, alpha * 0.65), scale);
            draw_icon(pixmap, *icon, (cx + 18.0) * scale, (y + 19.0) * scale, 22.0 * scale, with_alpha(if *on { pal.active } else { pal.ink }, alpha));
            self.draw_text(pixmap, title, cx + 48.0, y + 14.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, sub, cx + 48.0, y + 32.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
            self.hits.push(HitTarget { rect: RectF { x: cx, y, w: 46.0, h: 60.0 }, id: *sw_id });
            self.hits.push(HitTarget { rect: RectF { x: cx + 46.0, y, w: half - 46.0, h: 60.0 }, id: *row_id });
        }
        y += 76.0;

        // Pill sliders
        self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 28.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, Icon::Brightness, (x0 + 18.0) * scale, (y + 18.0) * scale, 20.0 * scale, with_alpha(pal.ink, alpha));
        self.brightness_slider_rect = RectF { x: x0 + 48.0, y: y + 19.0, w: inner_w - 108.0, h: 18.0 };
        self.draw_pill_slider(pixmap, x0 + 48.0, y + 19.0, inner_w - 108.0, 18.0, state.brightness / 100.0, false, pal, scale, alpha);
        self.draw_text_right(pixmap, &format!("{}%", state.brightness.round() as u32), x0 + inner_w - 18.0, y + 21.0, 12.0, true, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: self.brightness_slider_rect, id: HoverId::BrightnessSlider });
        y += 66.0;

        self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 28.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, if state.muted { Icon::VolumeMuted } else { Icon::Volume }, (x0 + 18.0) * scale, (y + 18.0) * scale, 20.0 * scale, with_alpha(pal.ink, alpha));
        self.hits.push(HitTarget { rect: RectF { x: x0 + 8.0, y: y + 8.0, w: 36.0, h: 40.0 }, id: HoverId::VolumeMute });
        self.volume_slider_rect = RectF { x: x0 + 48.0, y: y + 19.0, w: inner_w - 108.0, h: 18.0 };
        self.draw_pill_slider(pixmap, x0 + 48.0, y + 19.0, inner_w - 108.0, 18.0, state.volume / 100.0, state.muted, pal, scale, alpha);
        let v_lbl = if state.muted { "Mute".to_string() } else { format!("{}%", state.volume.round() as u32) };
        self.draw_text_right(pixmap, &v_lbl, x0 + inner_w - 18.0, y + 21.0, 12.0, true, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: self.volume_slider_rect, id: HoverId::VolumeSlider });
        y += 74.0;

        // 6 circular quick switches in 1 row
        let q_items: [(Icon, usize); 6] = [
            (Icon::DoNotDisturb, 0),
            (Icon::DarkMode, 1),
            (Icon::KeepAwake, 2),
            (Icon::Airplane, 3),
            (Icon::Hotspot, 4),
            (Icon::NightLight, 5),
        ];
        let step = inner_w / 6.0;
        for (i, (icon, idx)) in q_items.iter().enumerate() {
            let cx = x0 + i as f32 * step + step * 0.5;
            let on = state.quick_state(*idx);
            let bg = if on { pal.active } else { pal.card_bg };
            let ic = if on { pal.switch_knob } else { pal.ink };
            self.fill_round_rect(pixmap, cx - 22.0, y, 44.0, 44.0, 22.0, with_alpha(bg, alpha), scale);
            draw_icon(pixmap, *icon, (cx - 10.0) * scale, (y + 12.0) * scale, 20.0 * scale, with_alpha(ic, alpha));
            self.hits.push(HitTarget { rect: RectF { x: cx - 24.0, y: y - 2.0, w: 48.0, h: 48.0 }, id: HoverId::Quick(*idx) });
        }
        y += 66.0;

        // 3 Circular Gauge Rings (Processor, Memory, Graphics)
        let gstep = inner_w / 3.0;
        let t = &state.sys.telemetry;
        self.draw_ring_gauge(pixmap, x0 + gstep * 0.5, y + 48.0, 34.0, t.cpu_pct as f32, pal.cpu, &format!("{}%", t.cpu_pct), "Processor", pal, scale, alpha);
        self.draw_ring_gauge(pixmap, x0 + gstep * 1.5, y + 48.0, 34.0, t.mem_pct as f32, pal.mem, &format!("{}%", t.mem_pct), "Memory", pal, scale, alpha);
        self.draw_ring_gauge(pixmap, x0 + gstep * 2.5, y + 48.0, 34.0, t.gpu_pct as f32, pal.gpu, &format!("{}%", t.gpu_pct), "Graphics", pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: x0, y: y + 8.0, w: inner_w, h: 106.0 }, id: HoverId::ReadingCpu });
        y += 126.0;

        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        let dev_rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 36.0 };
        draw_icon(pixmap, Icon::Gamepad, x0 * scale, (y + 8.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.9 * alpha));
        self.draw_text(pixmap, "Devices", x0 + 30.0, y + 10.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        draw_icon(pixmap, Icon::ChevronRight, (x0 + inner_w - 16.0) * scale, (y + 9.0) * scale, 18.0 * scale, with_alpha(pal.dim, alpha));
        self.hits.push(HitTarget { rect: dev_rect, id: HoverId::DevicesRow });
    }

    fn draw_deck_controls(
        &mut self,
        pixmap: &mut Pixmap,
        ox: f32,
        body_y: f32,
        state: &AppState,
        pal: &Palette,
        scale: f32,
        alpha: f32,
    ) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let left_w = inner_w * 0.68;
        let right_w = inner_w - left_w - 14.0;
        let rx = x0 + left_w + 14.0;
        let mut y = body_y + 14.0;

        // Stacked Wi-Fi & Bluetooth cards on the left
        for (i, (icon, title, sub, on, sw_id, row_id)) in [
            (Icon::Wifi, "Wi-Fi", if state.wifi_on { state.wifi_name.as_str() } else { "Off" }, state.wifi_on, HoverId::WifiSwitch, HoverId::WifiRow),
            (Icon::Bluetooth, "Bluetooth", if state.bt_on { if state.bt_devices.is_empty() { "Not connected" } else { "Connected" } } else { "Off" }, state.bt_on, HoverId::BtSwitch, HoverId::BtRow),
        ].iter().enumerate() {
            let cy = y + i as f32 * 82.0;
            let bg = if *on { pal.card_active_bg } else { pal.card_bg };
            self.fill_round_rect(pixmap, x0, cy, left_w, 70.0, 18.0, with_alpha(bg, alpha), scale);
            draw_icon(pixmap, *icon, (x0 + 18.0) * scale, (cy + 24.0) * scale, 22.0 * scale, with_alpha(if *on { pal.active } else { pal.ink }, alpha));
            self.draw_text(pixmap, title, x0 + 50.0, cy + 16.0, 14.5, true, with_alpha(pal.ink, alpha), scale);
            self.draw_text(pixmap, sub, x0 + 50.0, cy + 36.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
            self.draw_switch(pixmap, x0 + left_w - SWITCH_W - 14.0, cy + 26.0, if *on { 1.0 } else { 0.0 }, false, pal, scale, alpha);
            self.hits.push(HitTarget { rect: RectF { x: x0 + left_w - 58.0, y: cy + 14.0, w: 50.0, h: 42.0 }, id: *sw_id });
            self.hits.push(HitTarget { rect: RectF { x: x0, y: cy, w: left_w - 60.0, h: 70.0 }, id: *row_id });
        }

        // Tall vertical volume bar on the right
        let vh = 152.0;
        self.fill_round_rect(pixmap, rx, y, right_w, vh, 22.0, with_alpha(pal.track, alpha * 0.72), scale);
        let fill_h = (vh * (state.volume / 100.0)).max(24.0);
        let fill_c = if state.muted { with_alpha(pal.dim, 0.5) } else { pal.switch_on };
        self.fill_round_rect(pixmap, rx, y + vh - fill_h, right_w, fill_h, 22.0, with_alpha(fill_c, alpha), scale);
        let v_lbl = if state.muted { "Mute".to_string() } else { format!("{}%", state.volume.round() as u32) };
        self.draw_text_center(
            pixmap,
            &v_lbl,
            rx + right_w * 0.5,
            y + 20.0,
            15.0,
            true,
            with_alpha(pal.ink, alpha),
            scale,
        );
        draw_icon(
            pixmap,
            if state.muted { Icon::VolumeMuted } else { Icon::Volume },
            (rx + right_w * 0.5 - 11.0) * scale,
            (y + vh - 38.0) * scale,
            22.0 * scale,
            with_alpha(pal.switch_knob, alpha),
        );
        self.volume_slider_rect = RectF { x: rx, y, w: right_w, h: vh };
        self.hits.push(HitTarget { rect: self.volume_slider_rect, id: HoverId::VolumeSlider });

        y += 168.0;

        // Horizontal brightness pill
        self.fill_round_rect(pixmap, x0, y, inner_w, 54.0, 18.0, with_alpha(pal.card_bg, alpha), scale);
        draw_icon(pixmap, Icon::Brightness, (x0 + 16.0) * scale, (y + 17.0) * scale, 20.0 * scale, with_alpha(pal.ink, alpha));
        self.brightness_slider_rect = RectF { x: x0 + 46.0, y: y + 18.0, w: inner_w - 106.0, h: 18.0 };
        self.draw_pill_slider(pixmap, x0 + 46.0, y + 18.0, inner_w - 106.0, 18.0, state.brightness / 100.0, false, pal, scale, alpha);
        self.draw_text_right(pixmap, &format!("{}%", state.brightness.round() as u32), x0 + inner_w - 16.0, y + 20.0, 12.0, true, with_alpha(pal.ink, alpha), scale);
        self.hits.push(HitTarget { rect: self.brightness_slider_rect, id: HoverId::BrightnessSlider });
        y += 70.0;

        // 6 circular quick switches
        let q_items: [(Icon, &str, usize); 6] = [
            (Icon::DoNotDisturb, "DND", 0),
            (Icon::DarkMode, "Dark", 1),
            (Icon::KeepAwake, "Awake", 2),
            (Icon::Airplane, "Plane", 3),
            (Icon::Hotspot, "Hotspot", 4),
            (Icon::NightLight, "Night", 5),
        ];
        let step = inner_w / 6.0;
        for (i, (icon, label, idx)) in q_items.iter().enumerate() {
            let cx = x0 + i as f32 * step + step * 0.5;
            let on = state.quick_state(*idx);
            let bg = if on { pal.active } else { pal.card_bg };
            let ic = if on { pal.switch_knob } else { pal.ink };
            self.fill_round_rect(pixmap, cx - 22.0, y, 44.0, 44.0, 22.0, with_alpha(bg, alpha), scale);
            draw_icon(pixmap, *icon, (cx - 10.0) * scale, (y + 12.0) * scale, 20.0 * scale, with_alpha(ic, alpha));
            self.draw_text_center(pixmap, label, cx, y + 48.0, 10.5, on, with_alpha(pal.dim, alpha), scale);
            self.hits.push(HitTarget { rect: RectF { x: cx - 24.0, y: y - 2.0, w: 48.0, h: 64.0 }, id: HoverId::Quick(*idx) });
        }
        y += 78.0;

        // 3 metric pills
        let pw = (inner_w - 16.0) / 3.0;
        let t = &state.sys.telemetry;
        for (i, (c, lbl, val)) in [
            (pal.cpu, "CPU", format!("{}%", t.cpu_pct)),
            (pal.mem, "RAM", format!("{:.1}G", t.mem_used_gb)),
            (pal.gpu, "GPU", format!("{}%", t.gpu_pct)),
        ].iter().enumerate() {
            let px = x0 + i as f32 * (pw + 8.0);
            self.fill_round_rect(pixmap, px, y, pw, 48.0, 14.0, with_alpha(pal.card_bg, alpha), scale);
            self.fill_round_rect(pixmap, px + 14.0, y + 19.0, 10.0, 10.0, 5.0, with_alpha(*c, alpha), scale);
            self.draw_text(pixmap, lbl, px + 30.0, y + 17.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
            self.draw_text_right(pixmap, val, px + pw - 14.0, y + 16.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
            self.hits.push(HitTarget { rect: RectF { x: px, y, w: pw, h: 48.0 }, id: HoverId::ReadingCpu });
        }
        y += 66.0;

        let dev_rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 36.0 };
        draw_icon(pixmap, Icon::Gamepad, x0 * scale, (y + 8.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.9 * alpha));
        self.draw_text(pixmap, "Devices", x0 + 30.0, y + 10.0, 13.5, false, with_alpha(pal.ink, alpha), scale);
        draw_icon(pixmap, Icon::ChevronRight, (x0 + inner_w - 16.0) * scale, (y + 9.0) * scale, 18.0 * scale, with_alpha(pal.dim, alpha));
        self.hits.push(HitTarget { rect: dev_rect, id: HoverId::DevicesRow });
    }

    fn draw_wifi_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Wi-Fi", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        let wifi_title = if state.wifi_on { state.wifi_name.as_str() } else { "Wi-Fi is Off" };
        let wifi_sub = if state.wifi_on {
            if state.wifi_name == "Not connected" || state.wifi_name == "Checking..." {
                "No network connected"
            } else {
                "Connected, secured"
            }
        } else {
            "Turn on to connect"
        };
        self.draw_text(pixmap, wifi_title, x0, y + 2.0, 15.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, wifi_sub, x0, y + 22.0, 12.0, false, with_alpha(pal.dim, alpha), scale);
        let sw_x = x0 + inner_w - SWITCH_W;
        self.draw_switch(pixmap, sw_x, y + 10.0, state.anim_wifi.current, state.hovered == HoverId::WifiSwitch, pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: sw_x - 4.0, y: y + 4.0, w: SWITCH_W + 8.0, h: 30.0 }, id: HoverId::WifiSwitch });

        y += 52.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text(pixmap, "Other networks", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        draw_icon(pixmap, Icon::Refresh, (x0 + inner_w - 16.0) * scale, (y - 2.0) * scale, 16.0 * scale, with_alpha(pal.dim, alpha));
        y += 28.0;

        if state.wifi_networks.is_empty() {
            let msg = if state.sync_ready {
                "No other networks detected"
            } else {
                "Scanning networks..."
            };
            self.draw_text_center(pixmap, msg, ox + PANEL_W * 0.5, y + 40.0, 13.0, false, with_alpha(pal.dim, alpha), scale);
        } else {
            for (i, name) in state.wifi_networks.iter().take(5).enumerate() {
                let rect = RectF { x: x0 - 4.0, y, w: inner_w + 8.0, h: 48.0 };
                if state.hovered == HoverId::SubItem(i) {
                    self.fill_round_rect(pixmap, rect.x, rect.y, rect.w, rect.h, 9.0, with_alpha(pal.hover_bg, alpha), scale);
                }
                draw_icon(pixmap, Icon::Wifi, (x0 + 4.0) * scale, (y + 13.0) * scale, 20.0 * scale, with_alpha(pal.ink, 0.85 * alpha));
                self.draw_text(pixmap, name, x0 + 34.0, y + 10.0, 14.0, false, with_alpha(pal.ink, alpha), scale);
                self.draw_text(pixmap, "Available", x0 + 34.0, y + 28.0, 11.0, false, with_alpha(pal.dim, alpha), scale);
                draw_icon(pixmap, Icon::Lock, (x0 + inner_w - 18.0) * scale, (y + 15.0) * scale, 15.0 * scale, with_alpha(pal.dim, alpha));
                self.hits.push(HitTarget { rect, id: HoverId::SubItem(i) });
                y += 52.0;
            }
        }
    }

    fn draw_bluetooth_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = self.draw_sub_header(pixmap, ox, body_y, "Bluetooth", state, pal, scale, alpha);
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;

        let status = if state.bt_on {
            match state.bt_devices.len() {
                0 => "On · No devices connected".to_string(),
                1 => "On · 1 device connected".to_string(),
                n => format!("On · {} devices connected", n),
            }
        } else {
            "Off".to_string()
        };
        self.draw_text(pixmap, &status, x0, y + 8.0, 14.0, true, with_alpha(pal.ink, alpha), scale);
        let sw_x = x0 + inner_w - SWITCH_W;
        self.draw_switch(pixmap, sw_x, y + 6.0, state.anim_bt.current, state.hovered == HoverId::BtSwitch, pal, scale, alpha);
        self.hits.push(HitTarget { rect: RectF { x: sw_x - 4.0, y, w: SWITCH_W + 8.0, h: 30.0 }, id: HoverId::BtSwitch });

        y += 46.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text(pixmap, "Connected devices", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 28.0;

        if state.bt_devices.is_empty() {
            self.fill_round_rect(pixmap, x0 - 2.0, y, inner_w + 4.0, 62.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
            self.draw_text_center(
                pixmap,
                if state.sync_ready { "No Bluetooth devices connected" } else { "Checking Bluetooth devices..." },
                ox + PANEL_W * 0.5,
                y + 23.0,
                13.0,
                false,
                with_alpha(pal.dim, alpha),
                scale,
            );
        } else {
            for dev in state.bt_devices.iter().take(4) {
                self.fill_round_rect(pixmap, x0 - 2.0, y, inner_w + 4.0, 54.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
                draw_icon(pixmap, Icon::Bluetooth, (x0 + 10.0) * scale, (y + 16.0) * scale, 22.0 * scale, with_alpha(pal.active, alpha));
                self.draw_text(pixmap, dev, x0 + 42.0, y + 10.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
                self.draw_text(pixmap, "Connected", x0 + 42.0, y + 29.0, 11.5, false, with_alpha(pal.healthy, alpha), scale);
                y += 62.0;
            }
        }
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

        let dev_hdr = match state.bt_devices.len() {
            0 => "Connected · 0 devices".to_string(),
            1 => "Connected · 1 device".to_string(),
            n => format!("Connected · {} devices", n),
        };
        self.draw_text(pixmap, &dev_hdr, x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;

        if state.bt_devices.is_empty() {
            self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
            self.draw_text_center(
                pixmap,
                if state.sync_ready { "No devices connected" } else { "Checking connected devices..." },
                ox + PANEL_W * 0.5,
                y + 21.0,
                13.0,
                false,
                with_alpha(pal.dim, alpha),
                scale,
            );
            y += 72.0;
        } else {
            for dev in state.bt_devices.iter().take(3) {
                self.fill_round_rect(pixmap, x0, y, inner_w, 54.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
                draw_icon(pixmap, Icon::Bluetooth, (x0 + 12.0) * scale, (y + 16.0) * scale, 22.0 * scale, with_alpha(pal.active, alpha));
                self.draw_text(pixmap, dev, x0 + 44.0, y + 10.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
                self.draw_text(pixmap, "Connected", x0 + 44.0, y + 29.0, 11.5, false, with_alpha(pal.healthy, alpha), scale);
                y += 62.0;
            }
            y += 10.0;
        }

        self.draw_text(pixmap, "Drives", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;
        if state.drives.is_empty() {
            self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
            self.draw_text_center(
                pixmap,
                if state.sync_ready { "No drives reported" } else { "Reading drives..." },
                ox + PANEL_W * 0.5,
                y + 21.0,
                13.0,
                false,
                with_alpha(pal.dim, alpha),
                scale,
            );
        } else {
            for (name, desc) in state.drives.iter().take(3) {
                self.fill_round_rect(pixmap, x0, y, inner_w, 54.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
                draw_icon(pixmap, Icon::Drives, (x0 + 12.0) * scale, (y + 16.0) * scale, 22.0 * scale, with_alpha(pal.ink, alpha));
                self.draw_text(pixmap, name, x0 + 44.0, y + 10.0, 13.5, true, with_alpha(pal.ink, alpha), scale);
                self.draw_text(pixmap, desc, x0 + 44.0, y + 29.0, 11.5, false, with_alpha(pal.healthy, alpha), scale);
                y += 62.0;
            }
        }
    }

    fn draw_today_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = body_y + 14.0;

        let lt = state.local_time;
        let weekdays = ["MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY", "SUNDAY"];
        let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let wname = weekdays.get(lt.weekday as usize).copied().unwrap_or("TODAY");
        let mname = months.get(lt.month.saturating_sub(1) as usize).copied().unwrap_or("December");

        self.draw_text(pixmap, wname, x0, y, 11.5, true, with_alpha(pal.active, alpha), scale);
        self.draw_text(pixmap, &format!("{} {}, {}", mname, lt.day, lt.year), x0, y + 18.0, 22.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text_right(pixmap, &format!("{:02}:{:02}", lt.hour, lt.minute), x0 + inner_w, y + 16.0, 26.0, false, with_alpha(pal.ink, alpha), scale);
        y += 60.0;

        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 18.0;

        // Live calendar grid for current month
        let days = ["M", "T", "W", "T", "F", "S", "S"];
        let cw = inner_w / 7.0;
        for (i, d) in days.iter().enumerate() {
            self.draw_text_center(pixmap, d, x0 + i as f32 * cw + cw * 0.5, y, 11.0, true, with_alpha(pal.dim, alpha), scale);
        }
        y += 24.0;
        let days_in_month = match lt.month {
            2 => if (lt.year % 4 == 0 && lt.year % 100 != 0) || lt.year % 400 == 0 { 29 } else { 28 },
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        // Compute weekday of day 1 from today's weekday
        let first_wd = ((lt.weekday as i32) - ((lt.day as i32 - 1) % 7) + 7) % 7;
        for day in 1..=days_in_month {
            let slot = (first_wd + day as i32 - 1) as usize;
            let col = slot % 7;
            let row = slot / 7;
            let dx = x0 + col as f32 * cw + cw * 0.5;
            let dy = y + row as f32 * 32.0;
            let is_today = day == lt.day;
            if is_today {
                self.fill_round_rect(pixmap, dx - 13.0, dy - 5.0, 26.0, 26.0, 13.0, with_alpha(pal.switch_on, alpha), scale);
            }
            let tc = if is_today { pal.switch_knob } else { pal.ink };
            self.draw_text_center(pixmap, &day.to_string(), dx, dy + 2.0, 12.5, is_today, with_alpha(tc, alpha), scale);
        }
        y += 186.0;

        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;
        self.draw_text(pixmap, "System Status", x0, y, 12.0, true, with_alpha(pal.dim, alpha), scale);
        y += 26.0;
        let t = &state.sys.telemetry;
        self.fill_round_rect(pixmap, x0, y, inner_w, 56.0, 12.0, with_alpha(pal.card_bg, alpha), scale);
        self.draw_text(pixmap, &format!("Battery {}% · {}", t.battery_pct, if t.battery_charging { "Charging" } else { "On battery" }), x0 + 14.0, y + 10.0, 13.0, true, with_alpha(pal.ink, alpha), scale);
        self.draw_text(pixmap, &format!("CPU {}% · RAM {:.1}/{:.1} GB", t.cpu_pct, t.mem_used_gb, t.mem_total_gb), x0 + 14.0, y + 30.0, 11.5, false, with_alpha(pal.dim, alpha), scale);
    }

    fn draw_glasslive_view(&mut self, pixmap: &mut Pixmap, ox: f32, body_y: f32, state: &AppState, pal: &Palette, scale: f32, alpha: f32) {
        let x0 = ox + BODY_PAD_X;
        let inner_w = PANEL_W - BODY_PAD_X * 2.0;
        let mut y = body_y + 12.0;

        self.draw_text(pixmap, "Control Center Skin", x0, y, 12.5, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;

        // 4 Skin segmented buttons
        let gap = 8.0;
        let sw = (inner_w - gap * 3.0) / 4.0;
        for (i, skin) in Skin::ALL.iter().enumerate() {
            let sx = x0 + i as f32 * (sw + gap);
            let rect = RectF { x: sx, y, w: sw, h: 42.0 };
            let active = state.skin == *skin;
            let hovered = state.hovered == HoverId::SkinChoice(i);
            let bg = if active {
                pal.switch_on
            } else if hovered {
                pal.hover_bg
            } else {
                pal.card_bg
            };
            let fg = if active { pal.switch_knob } else { pal.ink };
            self.fill_round_rect(pixmap, sx, y, sw, 42.0, 12.0, with_alpha(bg, alpha), scale);
            self.draw_text_center(pixmap, skin.name(), sx + sw * 0.5, y + 14.0, 13.0, active, with_alpha(fg, alpha), scale);
            self.hits.push(HitTarget { rect, id: HoverId::SkinChoice(i) });
        }

        y += 58.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 16.0;

        self.draw_text(pixmap, "Glass Theme", x0, y, 12.5, true, with_alpha(pal.dim, alpha), scale);
        y += 24.0;

        // 6 Theme swatches (2 columns x 3 rows)
        let t_gap = 12.0;
        let tw = (inner_w - t_gap) * 0.5;
        let th = 72.0;
        for (i, theme) in GlassTheme::ALL.iter().enumerate() {
            let col = i % 2;
            let row = i / 2;
            let tx = x0 + col as f32 * (tw + t_gap);
            let ty = y + row as f32 * (th + t_gap);
            let rect = RectF { x: tx, y: ty, w: tw, h: th };
            let active = state.theme == *theme;
            let (top, mid, bot, bloom, _) = theme.backdrop_colors();

            // Swatch gradient card
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, tx, ty, tw, th, 14.0);
            if let Some(path) = pb.finish() {
                if let Some(shader) = LinearGradient::new(
                    Point::from_xy(tx, ty),
                    Point::from_xy(tx + tw, ty + th),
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
                    p.anti_alias = true;
                    pixmap.fill_path(&path, &p, FillRule::Winding, Transform::from_scale(scale, scale), None);
                }
                // Accent bloom dot
                self.fill_round_rect(pixmap, tx + tw - 42.0, ty + 14.0, 28.0, 28.0, 14.0, with_alpha(bloom, 0.9), scale);
                let border_c = if active { pal.active } else { pal.glass_inner_border };
                let bw = if active { 2.5 } else { 1.0 };
                self.stroke_round_rect(pixmap, tx, ty, tw, th, 14.0, bw, with_alpha(border_c, alpha), scale);
            }

            let label_c = if theme.is_dark() { rgba(255, 255, 255, 0.96) } else { rgba(6, 17, 29, 0.94) };
            let mode_lbl = if theme.is_dark() { "Dark glass" } else { "Light glass" };
            let sub_c = with_alpha(label_c, 0.72);
            self.draw_text(pixmap, theme.name(), tx + 14.0, ty + 20.0, 13.5, true, with_alpha(label_c, alpha), scale);
            self.draw_text(pixmap, mode_lbl, tx + 14.0, ty + 40.0, 11.0, false, with_alpha(sub_c, alpha), scale);
            if active {
                draw_icon(pixmap, Icon::Check, (tx + tw - 26.0) * scale, (ty + th - 26.0) * scale, 16.0 * scale, with_alpha(label_c, alpha));
            }
            self.hits.push(HitTarget { rect, id: HoverId::ThemeChoice(i) });
        }

        y += 3.0 * (th + t_gap) + 8.0;
        self.draw_divider(pixmap, x0, y, inner_w, pal, scale, alpha);
        y += 14.0;
        self.draw_text_center(
            pixmap,
            "Shortcuts: T cycle skin · 1-4 skin · D dark/light · Esc close",
            ox + PANEL_W * 0.5,
            y,
            11.0,
            false,
            with_alpha(pal.dim, alpha),
            scale,
        );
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



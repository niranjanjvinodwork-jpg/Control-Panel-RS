use tiny_skia::Color;

/// Exact panel dimensions from Glassline Horizon CSS.
pub const PANEL_W: f32 = 460.0;
pub const PANEL_H_CONTROLS: f32 = 542.0;
pub const PANEL_RADIUS: f32 = 26.0;
pub const TAB_BAR_H: f32 = 46.0;
pub const BODY_PAD_X: f32 = 22.0;
pub const COL_GAP: f32 = 18.0;

pub const SWITCH_W: f32 = 34.0;
pub const SWITCH_H: f32 = 17.0;
pub const SWITCH_KNOB: f32 = 13.0;

pub const METER_TICKS: usize = 33;
pub const METER_TICKS_SOUND: usize = 61;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub ink: Color,
    pub dim: Color,
    pub hair: Color,
    pub active: Color,
    pub switch_on: Color,
    pub switch_knob: Color,
    pub track: Color,
    pub hover_bg: Color,
    pub glass_tint: Color,
    pub glass_inner_border: Color,
    pub outer_shadow: Color,
    pub cpu: Color,
    pub mem: Color,
    pub gpu: Color,
    pub healthy: Color,
    pub healthy_fill_top: Color,
    pub healthy_fill_bot: Color,
    pub charge: Color,
    pub dot_off: Color,
    pub card_bg: Color,
    pub card_active_bg: Color,
    pub danger: Color,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            ink: rgba(0x06, 0x11, 0x1d, 1.0),
            dim: rgba(0x07, 0x13, 0x22, 0.72),
            hair: rgba(0x0b, 0x1f, 0x36, 0.16),
            active: rgba(0x00, 0x5c, 0x9f, 1.0),
            switch_on: rgba(0x16, 0x57, 0x89, 1.0),
            switch_knob: rgba(0xff, 0xff, 0xff, 1.0),
            track: rgba(0x07, 0x13, 0x22, 0.22),
            hover_bg: rgba(0xff, 0xff, 0xff, 0.22),
            glass_tint: rgba(233, 246, 255, 0.56),
            glass_inner_border: rgba(0xff, 0xff, 0xff, 0.52),
            outer_shadow: rgba(0x10, 0x18, 0x29, 0.26),
            cpu: rgba(0x00, 0x4d, 0x70, 1.0),
            mem: rgba(0x10, 0x1b, 0x2b, 1.0),
            gpu: rgba(0x93, 0x49, 0x00, 1.0),
            healthy: rgba(0x17, 0x63, 0x29, 1.0),
            healthy_fill_top: rgba(0x52, 0xd4, 0x7d, 0.92),
            healthy_fill_bot: rgba(0x28, 0xa8, 0x52, 0.95),
            charge: rgba(0x77, 0x46, 0x00, 1.0),
            dot_off: rgba(0x07, 0x13, 0x22, 0.18),
            card_bg: rgba(0xff, 0xff, 0xff, 0.26),
            card_active_bg: rgba(0x16, 0x57, 0x89, 0.16),
            danger: rgba(0xb4, 0x23, 0x18, 1.0),
        }
    }

    pub fn dark() -> Self {
        Self {
            ink: rgba(0xff, 0xff, 0xff, 1.0),
            dim: rgba(0xff, 0xff, 0xff, 0.72),
            hair: rgba(0xff, 0xff, 0xff, 0.19),
            active: rgba(0x9e, 0xda, 0xff, 1.0),
            switch_on: rgba(0xff, 0xff, 0xff, 0.94),
            switch_knob: rgba(0x25, 0x35, 0x4b, 1.0),
            track: rgba(0xff, 0xff, 0xff, 0.25),
            hover_bg: rgba(0xff, 0xff, 0xff, 0.09),
            glass_tint: rgba(20, 33, 51, 0.72),
            glass_inner_border: rgba(0xff, 0xff, 0xff, 0.22),
            outer_shadow: rgba(0x05, 0x0a, 0x18, 0.42),
            cpu: rgba(0x64, 0xd2, 0xff, 1.0),
            mem: rgba(0xd8, 0xe4, 0xf2, 1.0),
            gpu: rgba(0xff, 0xaa, 0x64, 1.0),
            healthy: rgba(0x99, 0xeb, 0xbd, 1.0),
            healthy_fill_top: rgba(0x73, 0xe6, 0x9b, 0.92),
            healthy_fill_bot: rgba(0x2f, 0xb8, 0x63, 0.95),
            charge: rgba(0xfe, 0xd3, 0x83, 1.0),
            dot_off: rgba(0xff, 0xff, 0xff, 0.20),
            card_bg: rgba(0xff, 0xff, 0xff, 0.08),
            card_active_bg: rgba(0x9e, 0xda, 0xff, 0.18),
            danger: rgba(0xff, 0x8a, 0x80, 1.0),
        }
    }
}

#[inline]
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[inline]
pub fn with_alpha(c: Color, alpha_mult: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), (c.alpha() * alpha_mult).clamp(0.0, 1.0))
        .unwrap_or(c)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(
        lerp(a.red(), b.red(), t),
        lerp(a.green(), b.green(), t),
        lerp(a.blue(), b.blue(), t),
        lerp(a.alpha(), b.alpha(), t),
    )
    .unwrap_or(a)
}

/// Exact Glassline Horizon easing curve: `cubic-bezier(0.2, 0.78, 0.22, 1.0)`.
#[inline]
pub fn ease_horizon(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x == 0.0 || x == 1.0 {
        return x;
    }
    // Newton-Raphson solve for t such that Bx(t) = x with P1=(0.2, 0.78), P2=(0.22, 1.0)
    let x1 = 0.2_f32;
    let y1 = 0.78_f32;
    let x2 = 0.22_f32;
    let y2 = 1.0_f32;

    let mut t = x;
    for _ in 0..6 {
        let u = 1.0 - t;
        let bx = 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t;
        let dbx = 3.0 * u * u * x1 + 6.0 * u * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2);
        if dbx.abs() < 1e-6 {
            break;
        }
        t = (t - (bx - x) / dbx).clamp(0.0, 1.0);
    }
    let u = 1.0 - t;
    (3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t).clamp(0.0, 1.0)
}

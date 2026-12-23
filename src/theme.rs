use tiny_skia::Color;

/// Exact panel dimensions from Glassline CSS.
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

/// All 4 Control Center skins built into Glassline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Horizon,
    Classic,
    Aurora,
    Deck,
}

impl Skin {
    pub const ALL: [Skin; 4] = [Skin::Horizon, Skin::Classic, Skin::Aurora, Skin::Deck];

    pub fn name(self) -> &'static str {
        match self {
            Skin::Horizon => "Horizon",
            Skin::Classic => "Classic",
            Skin::Aurora => "Aurora",
            Skin::Deck => "Deck",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Skin::Horizon => Skin::Classic,
            Skin::Classic => Skin::Aurora,
            Skin::Aurora => Skin::Deck,
            Skin::Deck => Skin::Horizon,
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic" => Skin::Classic,
            "aurora" => Skin::Aurora,
            "deck" => Skin::Deck,
            _ => Skin::Horizon,
        }
    }
}

/// All 6 Glassline wallpaper/glass themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassTheme {
    Daylight,
    Laekjavik,
    AlaskanAurora,
    Midnight,
    RainPane,
    WhiskyFire,
}

impl GlassTheme {
    pub const ALL: [GlassTheme; 6] = [
        GlassTheme::Daylight,
        GlassTheme::Laekjavik,
        GlassTheme::AlaskanAurora,
        GlassTheme::Midnight,
        GlassTheme::RainPane,
        GlassTheme::WhiskyFire,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GlassTheme::Daylight => "Daylight",
            GlassTheme::Laekjavik => "Laekjavik",
            GlassTheme::AlaskanAurora => "Aurora",
            GlassTheme::Midnight => "Midnight",
            GlassTheme::RainPane => "Rain Pane",
            GlassTheme::WhiskyFire => "Whisky Fire",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(
            self,
            GlassTheme::AlaskanAurora
                | GlassTheme::Midnight
                | GlassTheme::RainPane
                | GlassTheme::WhiskyFire
        )
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "laekjavik" => GlassTheme::Laekjavik,
            "aurora" | "alaskanaurora" => GlassTheme::AlaskanAurora,
            "midnight" => GlassTheme::Midnight,
            "rainpane" | "rain" => GlassTheme::RainPane,
            "whiskyfire" | "whisky" => GlassTheme::WhiskyFire,
            _ => GlassTheme::Daylight,
        }
    }

    /// Backdrop gradient colors (top, mid, bottom, bloom_primary, bloom_secondary)
    pub fn backdrop_colors(self) -> (Color, Color, Color, Color, Color) {
        match self {
            GlassTheme::Daylight => (
                rgba(220, 236, 250, 1.0),
                rgba(190, 212, 232, 1.0),
                rgba(96, 134, 152, 1.0),
                rgba(128, 158, 92, 0.42),
                rgba(235, 246, 255, 0.55),
            ),
            GlassTheme::Laekjavik => (
                rgba(218, 226, 236, 1.0),
                rgba(176, 194, 212, 1.0),
                rgba(116, 140, 162, 1.0),
                rgba(148, 182, 210, 0.40),
                rgba(242, 246, 252, 0.50),
            ),
            GlassTheme::AlaskanAurora => (
                rgba(10, 20, 36, 1.0),
                rgba(18, 42, 62, 1.0),
                rgba(12, 26, 44, 1.0),
                rgba(56, 214, 158, 0.28),
                rgba(88, 130, 232, 0.24),
            ),
            GlassTheme::Midnight => (
                rgba(11, 13, 22, 1.0),
                rgba(18, 22, 36, 1.0),
                rgba(9, 11, 18, 1.0),
                rgba(120, 96, 255, 0.24),
                rgba(56, 138, 255, 0.18),
            ),
            GlassTheme::RainPane => (
                rgba(14, 26, 42, 1.0),
                rgba(24, 42, 64, 1.0),
                rgba(16, 30, 48, 1.0),
                rgba(82, 164, 224, 0.28),
                rgba(144, 196, 242, 0.20),
            ),
            GlassTheme::WhiskyFire => (
                rgba(28, 18, 14, 1.0),
                rgba(46, 26, 18, 1.0),
                rgba(22, 14, 10, 1.0),
                rgba(255, 146, 62, 0.28),
                rgba(218, 92, 54, 0.20),
            ),
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            GlassTheme::Daylight => Palette::light(),
            GlassTheme::Laekjavik => Palette {
                glass_tint: rgba(232, 238, 246, 0.62),
                active: rgba(0x1b, 0x5f, 0x99, 1.0),
                switch_on: rgba(0x1e, 0x62, 0x9e, 1.0),
                ..Palette::light()
            },
            GlassTheme::AlaskanAurora => Palette::dark(),
            GlassTheme::Midnight => Palette {
                glass_tint: rgba(18, 20, 32, 0.80),
                active: rgba(0xb4, 0xa8, 0xff, 1.0),
                card_active_bg: rgba(0x9a, 0x86, 0xff, 0.22),
                ..Palette::dark()
            },
            GlassTheme::RainPane => Palette {
                glass_tint: rgba(22, 36, 56, 0.74),
                active: rgba(0x88, 0xd4, 0xff, 1.0),
                ..Palette::dark()
            },
            GlassTheme::WhiskyFire => Palette {
                glass_tint: rgba(38, 24, 18, 0.78),
                active: rgba(0xff, 0xb8, 0x70, 1.0),
                switch_on: rgba(0xff, 0xb8, 0x70, 0.95),
                switch_knob: rgba(0x28, 0x18, 0x10, 1.0),
                card_active_bg: rgba(0xff, 0xa2, 0x48, 0.22),
                cpu: rgba(0xff, 0xc2, 0x7a, 1.0),
                ..Palette::dark()
            },
        }
    }
}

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
    pub dot_off: Color,
    pub card_bg: Color,
    pub card_active_bg: Color,
    pub classic_blue: Color,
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
            glass_tint: rgba(233, 246, 255, 0.58),
            glass_inner_border: rgba(0xff, 0xff, 0xff, 0.54),
            outer_shadow: rgba(0x10, 0x18, 0x29, 0.26),
            cpu: rgba(0x00, 0x4d, 0x70, 1.0),
            mem: rgba(0x10, 0x1b, 0x2b, 1.0),
            gpu: rgba(0x93, 0x49, 0x00, 1.0),
            healthy: rgba(0x17, 0x63, 0x29, 1.0),
            healthy_fill_top: rgba(0x52, 0xd4, 0x7d, 0.92),
            healthy_fill_bot: rgba(0x28, 0xa8, 0x52, 0.95),
            dot_off: rgba(0x07, 0x13, 0x22, 0.18),
            card_bg: rgba(0xff, 0xff, 0xff, 0.28),
            card_active_bg: rgba(0x16, 0x57, 0x89, 0.16),
            classic_blue: rgba(0x0a, 0x84, 0xff, 1.0),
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
            hover_bg: rgba(0xff, 0xff, 0xff, 0.10),
            glass_tint: rgba(20, 33, 51, 0.74),
            glass_inner_border: rgba(0xff, 0xff, 0xff, 0.22),
            outer_shadow: rgba(0x05, 0x0a, 0x18, 0.42),
            cpu: rgba(0x64, 0xd2, 0xff, 1.0),
            mem: rgba(0xd8, 0xe4, 0xf2, 1.0),
            gpu: rgba(0xff, 0xaa, 0x64, 1.0),
            healthy: rgba(0x99, 0xeb, 0xbd, 1.0),
            healthy_fill_top: rgba(0x73, 0xe6, 0x9b, 0.92),
            healthy_fill_bot: rgba(0x2f, 0xb8, 0x63, 0.95),
            dot_off: rgba(0xff, 0xff, 0xff, 0.20),
            card_bg: rgba(0xff, 0xff, 0xff, 0.09),
            card_active_bg: rgba(0x9e, 0xda, 0xff, 0.20),
            classic_blue: rgba(0x0a, 0x84, 0xff, 1.0),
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

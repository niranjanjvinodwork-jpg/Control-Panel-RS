#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod render;
mod state;
mod system;
mod theme;

use std::num::NonZeroU32;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId, WindowLevel};

use render::{RectF, Renderer};
use state::{AppState, HoverId, PowerMode, View};
use theme::{GlassTheme, Skin, PANEL_H_CONTROLS, PANEL_W};

const WIN_W: f32 = PANEL_W;
const WIN_H: f32 = PANEL_H_CONTROLS;

struct App {
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    pixmap: Option<Pixmap>,
    renderer: Renderer,
    state: AppState,
    scale: f32,
}

impl App {
    fn new(force_dark: Option<bool>) -> Self {
        Self {
            window: None,
            surface: None,
            pixmap: None,
            renderer: Renderer::new(),
            state: AppState::new(force_dark),
            scale: 1.0,
        }
    }

    fn slider_val_from_x(rect: RectF, px: f32) -> f32 {
        (((px - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0) * 100.0).round()
    }

    fn slider_val_from_y(rect: RectF, py: f32) -> f32 {
        ((1.0 - (py - rect.y) / rect.h.max(1.0)).clamp(0.0, 1.0) * 100.0).round()
    }

    fn update_drag(&mut self, px: f32, py: f32) {
        if self.state.dragging_brightness {
            let v = Self::slider_val_from_x(self.renderer.brightness_slider_rect, px);
            self.state.set_brightness(v);
        }
        if self.state.dragging_volume {
            let v = if self.state.view == View::Controls && self.state.skin == Skin::Deck {
                Self::slider_val_from_y(self.renderer.volume_slider_rect, py)
            } else {
                Self::slider_val_from_x(self.renderer.volume_slider_rect, px)
            };
            self.state.set_volume(v);
        }
        if self.state.dragging_mic {
            self.state.mic_volume = Self::slider_val_from_x(self.renderer.mic_slider_rect, px);
        }
        if self.state.dragging_app1 {
            self.state.app_vol_media = Self::slider_val_from_x(self.renderer.app1_slider_rect, px);
        }
        if self.state.dragging_app2 {
            self.state.app_vol_sys = Self::slider_val_from_x(self.renderer.app2_slider_rect, px);
        }
        if self.state.dragging_dial {
            let (cx, cy, _) = self.renderer.dial_center;
            let dx = px - cx;
            let dy = py - cy;
            let mut deg = dy.atan2(dx).to_degrees();
            if deg < 0.0 {
                deg += 360.0;
            }
            let rel = (deg - 135.0 + 360.0) % 360.0;
            let pct = if rel <= 270.0 {
                (rel / 270.0) * 100.0
            } else if rel > 315.0 {
                0.0
            } else {
                100.0
            };
            self.state.set_brightness(pct);
        }
    }

    fn handle_click(&mut self, px: f32, py: f32, _event_loop: &ActiveEventLoop) {
        let hit = self.renderer.hit_test(px, py);

        if self.state.view == View::Display {
            let (cx, cy, r) = self.renderer.dial_center;
            let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            if dist <= r + 10.0 && dist >= 10.0 {
                self.state.dragging_dial = true;
                self.update_drag(px, py);
                return;
            }
        }

        if self.state.view == View::Sound {
            if self.renderer.mic_slider_rect.contains(px, py) {
                self.state.dragging_mic = true;
                self.update_drag(px, py);
                return;
            }
            if self.renderer.app1_slider_rect.contains(px, py) {
                self.state.dragging_app1 = true;
                self.update_drag(px, py);
                return;
            }
            if self.renderer.app2_slider_rect.contains(px, py) {
                self.state.dragging_app2 = true;
                self.update_drag(px, py);
                return;
            }
        }

        match hit {
            HoverId::Tab(v) => self.state.set_view(v),
            HoverId::BackBtn => self.state.set_view(View::Controls),
            HoverId::WifiSwitch => self.state.toggle_wifi(),
            HoverId::BtSwitch => self.state.toggle_bt(),
            HoverId::WifiRow => self.state.set_view(View::Wifi),
            HoverId::BtRow => self.state.set_view(View::Bluetooth),
            HoverId::BrightnessRow => self.state.set_view(View::Display),
            HoverId::SoundRow => self.state.set_view(View::Sound),
            HoverId::VolumeMute => self.state.toggle_mute(),
            HoverId::BrightnessSlider => {
                self.state.dragging_brightness = true;
                self.update_drag(px, py);
            }
            HoverId::VolumeSlider => {
                self.state.dragging_volume = true;
                self.update_drag(px, py);
            }
            HoverId::Quick(idx) => self.state.toggle_quick(idx),
            HoverId::ReadingBattery => self.state.set_view(View::Battery),
            HoverId::ReadingCpu | HoverId::ReadingMem | HoverId::ReadingGpu => {
                self.state.set_view(View::Hardware);
            }
            HoverId::DevicesRow => self.state.set_view(View::Devices),
            HoverId::NotifBtn => self.state.set_view(View::Notifications),
            HoverId::SettingsBtn => system::SystemBackend::open_system_settings(),
            HoverId::MediaPrev => system::SystemBackend::media_prev(),
            HoverId::MediaPlayPause => system::SystemBackend::media_play_pause(),
            HoverId::MediaNext => system::SystemBackend::media_next(),
            HoverId::ProjectBtn => system::SystemBackend::open_project(),
            HoverId::AccessibilityBtn => system::SystemBackend::open_accessibility(),
            HoverId::PhoneBtn => {
                system::SystemBackend::open_phone_link();
                self.state
                    .notifications
                    .insert(0, ("Phone Link".into(), "Launched Phone Link".into()));
            }
            HoverId::SkinChoice(idx) => {
                if let Some(skin) = Skin::ALL.get(idx) {
                    self.state.set_skin(*skin);
                }
            }
            HoverId::ThemeChoice(idx) => {
                if let Some(theme) = GlassTheme::ALL.get(idx) {
                    self.state.set_theme(*theme);
                }
            }
            HoverId::SubItem(idx) => match self.state.view {
                View::Wifi => {
                    if let Some(n) = self.state.wifi_networks.get(idx).cloned() {
                        self.state.wifi_on = true;
                        self.state.wifi_name = n;
                        self.state.anim_wifi.set_target(1.0);
                    }
                }
                View::Sound => {
                    if idx < 2 {
                        self.state.output_idx = idx;
                    }
                }
                View::Battery => {
                    self.state.power_mode = match idx {
                        0 => PowerMode::Efficiency,
                        1 => PowerMode::Balanced,
                        _ => PowerMode::Performance,
                    };
                }
                View::Notifications if idx == 99 => {
                    self.state.notifications.clear();
                }
                _ => {}
            },
            HoverId::None => {}
        }
    }

    fn redraw(&mut self) -> bool {
        let Some(window) = self.window.as_ref() else {
            return false;
        };
        let phys = window.inner_size();
        if phys.width == 0 || phys.height == 0 {
            return false;
        }
        self.scale = window.scale_factor() as f32;

        let need_new = self
            .pixmap
            .as_ref()
            .map(|p| p.width() != phys.width || p.height() != phys.height)
            .unwrap_or(true);
        if need_new {
            self.pixmap = Pixmap::new(phys.width, phys.height);
        }

        let now = Instant::now();
        let animating = self.state.tick_animations(now);

        if let (Some(pixmap), Some(surface)) = (self.pixmap.as_mut(), self.surface.as_mut()) {
            self.renderer.render(pixmap, &self.state, self.scale, now);
            let _ = surface.resize(
                NonZeroU32::new(phys.width).unwrap(),
                NonZeroU32::new(phys.height).unwrap(),
            );
            if let Ok(mut buffer) = surface.buffer_mut() {
                let src = pixmap.data();
                for (dst_px, chunk) in buffer.iter_mut().zip(src.chunks_exact(4)) {
                    let r = chunk[0] as u32;
                    let g = chunk[1] as u32;
                    let b = chunk[2] as u32;
                    *dst_px = (r << 16) | (g << 8) | b;
                }
                let _ = buffer.present();
            }
        }
        animating
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Control Panel RS")
            .with_inner_size(LogicalSize::new(WIN_W, WIN_H))
            .with_resizable(false)
            .with_decorations(false)
            .with_window_level(WindowLevel::AlwaysOnTop);
        let window = Rc::new(event_loop.create_window(attrs).expect("Failed to create window"));

        #[cfg(target_os = "windows")]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = window.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    let phys = window.inner_size();
                    let radius = (theme::PANEL_RADIUS * window.scale_factor() as f32).round() as i32;
                    system::configure_windows_panel(
                        h.hwnd.get(),
                        phys.width as i32,
                        phys.height as i32,
                        radius,
                    );
                }
            }
        }

        let context = Context::new(window.clone()).expect("Failed to create softbuffer context");
        let surface = Surface::new(&context, window.clone()).expect("Failed to create surface");
        window.set_visible(true);
        window.focus_window();
        window.request_redraw();
        self.window = Some(window);
        self.surface = Some(surface);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::CursorMoved { position, .. } => {
                let lx = position.x as f32 / self.scale;
                let ly = position.y as f32 / self.scale;
                self.state.mouse_x = lx;
                self.state.mouse_y = ly;
                if self.state.dragging_brightness
                    || self.state.dragging_volume
                    || self.state.dragging_dial
                    || self.state.dragging_mic
                    || self.state.dragging_app1
                    || self.state.dragging_app2
                {
                    self.update_drag(lx, ly);
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                } else {
                    let next_hover = self.renderer.hit_test(lx, ly);
                    if next_hover != self.state.hovered {
                        self.state.hovered = next_hover;
                        if let Some(w) = &self.window {
                            w.request_redraw();
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state: btn_state, button: MouseButton::Left, .. } => {
                if btn_state == ElementState::Pressed {
                    let (lx, ly) = (self.state.mouse_x, self.state.mouse_y);
                    self.handle_click(lx, ly, event_loop);
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                } else {
                    if self.state.dragging_brightness || self.state.dragging_dial {
                        self.state.flush_brightness();
                    }
                    self.state.dragging_brightness = false;
                    self.state.dragging_volume = false;
                    self.state.dragging_dial = false;
                    self.state.dragging_mic = false;
                    self.state.dragging_app1 = false;
                    self.state.dragging_app2 = false;
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.logical_key.as_ref() {
                        Key::Named(NamedKey::Escape) => {
                            if self.state.view != View::Controls {
                                self.state.set_view(View::Controls);
                                if let Some(w) = &self.window {
                                    w.request_redraw();
                                }
                            } else {
                                event_loop.exit();
                            }
                        }
                        Key::Character("d") | Key::Character("D") => {
                            self.state.toggle_quick(1);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("t") | Key::Character("T") => {
                            let next = self.state.skin.next();
                            self.state.set_skin(next);
                            self.state.set_view(View::Controls);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("1") => {
                            self.state.set_skin(Skin::Horizon);
                            self.state.set_view(View::Controls);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("2") => {
                            self.state.set_skin(Skin::Classic);
                            self.state.set_view(View::Controls);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("3") => {
                            self.state.set_skin(Skin::Aurora);
                            self.state.set_view(View::Controls);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("4") => {
                            self.state.set_skin(Skin::Deck);
                            self.state.set_view(View::Controls);
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        Key::Character("s") | Key::Character("S") => {
                            system::SystemBackend::open_system_settings();
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let animating = self.redraw();
                if animating {
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                    event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + Duration::from_millis(16),
                    ));
                } else {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + Duration::from_millis(350),
                    ));
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let mut need_redraw = self.state.sync_audio_if_due(now);
        need_redraw |= self.state.poll_background_sync(now);
        if now.duration_since(self.state.last_telemetry) >= Duration::from_secs(2) {
            self.state.refresh_telemetry();
            need_redraw = true;
        }
        if need_redraw {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(250),
        ));
    }
}

fn export_snapshots(out_dir: &Path) {
    std::fs::create_dir_all(out_dir).expect("Failed to create snapshot dir");
    let scale = 2.0_f32;
    let pw = (WIN_W * scale) as u32;
    let ph = (WIN_H * scale) as u32;
    let mut pixmap = Pixmap::new(pw, ph).expect("Failed to allocate pixmap");
    let mut renderer = Renderer::new();
    let now = Instant::now();

    let shots: [(&str, View, Skin, GlassTheme); 6] = [
        ("controls_light.png", View::Controls, Skin::Horizon, GlassTheme::Daylight),
        ("controls_dark.png", View::Controls, Skin::Horizon, GlassTheme::AlaskanAurora),
        ("skin_classic.png", View::Controls, Skin::Classic, GlassTheme::Daylight),
        ("skin_aurora.png", View::Controls, Skin::Aurora, GlassTheme::Midnight),
        ("skin_deck.png", View::Controls, Skin::Deck, GlassTheme::WhiskyFire),
        ("themes.png", View::GlassLive, Skin::Horizon, GlassTheme::RainPane),
    ];

    for (file, view, skin, theme) in shots {
        let mut state = AppState::new(Some(theme.is_dark()));
        state.view = view;
        state.skin = skin;
        state.theme = theme;
        state.dark_mode = theme.is_dark();
        state.brightness = 75.0;
        state.volume = 66.0;
        state.settle_animations();
        renderer.render(&mut pixmap, &state, scale, now);
        pixmap.save_png(out_dir.join(file)).expect("Failed to save PNG");
        println!("Saved {}", out_dir.join(file).display());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--snapshot") {
        let dir = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("snapshots");
        export_snapshots(Path::new(dir));
        return;
    }

    let force_dark = if args.iter().any(|a| a == "--dark") {
        Some(true)
    } else if args.iter().any(|a| a == "--light") {
        Some(false)
    } else {
        None
    };
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let mut app = App::new(force_dark);
    let _ = event_loop.run_app(&mut app);
}

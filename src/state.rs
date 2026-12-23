use std::collections::VecDeque;
use std::time::Instant;

use crate::system::SystemBackend;
use crate::theme::ease_horizon;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Controls,
    Today,
    GlassLive,
    Wifi,
    Bluetooth,
    Display,
    Sound,
    Battery,
    Hardware,
    Devices,
    Notifications,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMode {
    Efficiency,
    Balanced,
    Performance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverId {
    None,
    Tab(View),
    WifiRow,
    WifiSwitch,
    BtRow,
    BtSwitch,
    BrightnessSlider,
    BrightnessRow,
    VolumeSlider,
    VolumeMute,
    SoundRow,
    Quick(usize),
    ReadingBattery,
    ReadingCpu,
    ReadingMem,
    ReadingGpu,
    DevicesRow,
    SettingsBtn,
    NotifBtn,
    PhoneBtn,
    BackBtn,
    SubItem(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct AnimVal {
    pub current: f32,
    pub target: f32,
    pub start: f32,
    pub started_at: Instant,
    pub duration_s: f32,
}

impl AnimVal {
    pub fn new(v: f32, duration_s: f32) -> Self {
        Self {
            current: v,
            target: v,
            start: v,
            started_at: Instant::now(),
            duration_s,
        }
    }

    pub fn set_target(&mut self, next: f32) {
        if (self.target - next).abs() > 0.0005 {
            self.start = self.current;
            self.target = next;
            self.started_at = Instant::now();
        }
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        if (self.current - self.target).abs() <= 0.0005 {
            self.current = self.target;
            return false;
        }
        let elapsed = now.duration_since(self.started_at).as_secs_f32();
        let t = (elapsed / self.duration_s.max(0.001)).clamp(0.0, 1.0);
        let e = ease_horizon(t);
        self.current = self.start + (self.target - self.start) * e;
        if t >= 1.0 {
            self.current = self.target;
            false
        } else {
            true
        }
    }
}

pub struct AppState {
    pub view: View,
    pub open_at: Instant,
    pub view_changed_at: Instant,
    pub hovered: HoverId,

    // Core radios & levels
    pub wifi_on: bool,
    pub wifi_name: String,
    pub bt_on: bool,
    pub bt_connected: usize,
    pub brightness: f32, // 0..100
    pub volume: f32,     // 0..100
    pub muted: bool,
    pub mic_volume: f32,
    pub app_vol_media: f32,
    pub app_vol_sys: f32,
    pub output_idx: usize,

    // 7 Quick switches matching Glassline Horizon
    pub dnd: bool,
    pub dark_mode: bool,
    pub keep_awake: bool,
    pub airplane: bool,
    pub hotspot: bool,
    pub night_light: bool,
    pub live_captions: bool,

    // Animated switch positions (0.0 = off, 1.0 = on)
    pub anim_wifi: AnimVal,
    pub anim_bt: AnimVal,
    pub anim_night_sub: AnimVal,
    pub anim_keep_sub: AnimVal,
    pub anim_dark: AnimVal,
    pub anim_meter_b_hover: AnimVal,
    pub anim_meter_v_hover: AnimVal,

    // Sub-view state
    pub power_mode: PowerMode,
    pub play_on_battery: bool,
    pub notifications: Vec<(String, String)>,

    // Dragging
    pub dragging_brightness: bool,
    pub dragging_volume: bool,
    pub dragging_dial: bool,
    pub dragging_mic: bool,
    pub dragging_app1: bool,
    pub dragging_app2: bool,

    // Telemetry + chart history
    pub sys: SystemBackend,
    pub cpu_hist: VecDeque<f32>,
    pub mem_hist: VecDeque<f32>,
    pub gpu_hist: VecDeque<f32>,
    pub last_telemetry: Instant,

    // Pointer position
    pub mouse_x: f32,
    pub mouse_y: f32,
}

impl AppState {
    pub fn new(dark_mode: bool) -> Self {
        let now = Instant::now();
        let sys = SystemBackend::new();
        let mut cpu_hist = VecDeque::with_capacity(60);
        let mut mem_hist = VecDeque::with_capacity(60);
        let mut gpu_hist = VecDeque::with_capacity(60);
        for i in 0..32 {
            let wave = ((i as f32) * 0.45).sin() * 3.0;
            cpu_hist.push_back((sys.telemetry.cpu_pct as f32 + wave).clamp(2.0, 98.0));
            mem_hist.push_back((sys.telemetry.mem_pct as f32 + wave * 0.25).clamp(5.0, 98.0));
            gpu_hist.push_back((sys.telemetry.gpu_pct as f32 + wave * 0.4).clamp(1.0, 98.0));
        }

        Self {
            view: View::Controls,
            open_at: now,
            view_changed_at: now,
            hovered: HoverId::None,
            wifi_on: true,
            wifi_name: "Home".into(),
            bt_on: true,
            bt_connected: 1,
            brightness: 75.0,
            volume: 66.0,
            muted: false,
            mic_volume: 100.0,
            app_vol_media: 80.0,
            app_vol_sys: 45.0,
            output_idx: 0,
            dnd: false,
            dark_mode,
            keep_awake: false,
            airplane: false,
            hotspot: false,
            night_light: false,
            live_captions: false,
            anim_wifi: AnimVal::new(1.0, 0.18),
            anim_bt: AnimVal::new(1.0, 0.18),
            anim_night_sub: AnimVal::new(0.0, 0.18),
            anim_keep_sub: AnimVal::new(0.0, 0.18),
            anim_dark: AnimVal::new(if dark_mode { 1.0 } else { 0.0 }, 0.22),
            anim_meter_b_hover: AnimVal::new(0.0, 0.18),
            anim_meter_v_hover: AnimVal::new(0.0, 0.18),
            power_mode: PowerMode::Balanced,
            play_on_battery: true,
            notifications: vec![
                ("System".into(), "All services running smoothly".into()),
                ("Battery".into(), "Charging — 78% remaining".into()),
                ("Network".into(), "Connected to Home (5 GHz)".into()),
            ],
            dragging_brightness: false,
            dragging_volume: false,
            dragging_dial: false,
            dragging_mic: false,
            dragging_app1: false,
            dragging_app2: false,
            sys,
            cpu_hist,
            mem_hist,
            gpu_hist,
            last_telemetry: now,
            mouse_x: -1.0,
            mouse_y: -1.0,
        }
    }

    /// Force animations to completed state (used for deterministic snapshot rendering).
    pub fn settle_animations(&mut self) {
        let past = Instant::now() - std::time::Duration::from_secs(5);
        self.open_at = past;
        self.view_changed_at = past;
        self.anim_wifi.current = self.anim_wifi.target;
        self.anim_bt.current = self.anim_bt.target;
        self.anim_night_sub.current = self.anim_night_sub.target;
        self.anim_keep_sub.current = self.anim_keep_sub.target;
        self.anim_dark.current = self.anim_dark.target;
        self.anim_meter_b_hover.current = self.anim_meter_b_hover.target;
        self.anim_meter_v_hover.current = self.anim_meter_v_hover.target;
    }

    pub fn set_view(&mut self, next: View) {
        if self.view != next {
            self.view = next;
            self.view_changed_at = Instant::now();
            self.hovered = HoverId::None;
        }
    }

    pub fn toggle_wifi(&mut self) {
        self.wifi_on = !self.wifi_on;
        self.anim_wifi.set_target(if self.wifi_on { 1.0 } else { 0.0 });
        if self.wifi_on && self.airplane {
            self.airplane = false;
        }
        SystemBackend::set_wifi(self.wifi_on);
    }

    pub fn toggle_bt(&mut self) {
        self.bt_on = !self.bt_on;
        self.anim_bt.set_target(if self.bt_on { 1.0 } else { 0.0 });
        if self.bt_on && self.airplane {
            self.airplane = false;
        }
        SystemBackend::set_bluetooth(self.bt_on);
    }

    pub fn toggle_quick(&mut self, idx: usize) {
        match idx {
            0 => self.dnd = !self.dnd,
            1 => {
                self.dark_mode = !self.dark_mode;
                self.anim_dark.set_target(if self.dark_mode { 1.0 } else { 0.0 });
            }
            2 => {
                self.keep_awake = !self.keep_awake;
                self.anim_keep_sub.set_target(if self.keep_awake { 1.0 } else { 0.0 });
            }
            3 => {
                self.airplane = !self.airplane;
                if self.airplane {
                    self.wifi_on = false;
                    self.bt_on = false;
                    self.anim_wifi.set_target(0.0);
                    self.anim_bt.set_target(0.0);
                    SystemBackend::set_wifi(false);
                    SystemBackend::set_bluetooth(false);
                }
            }
            4 => self.hotspot = !self.hotspot,
            5 => {
                self.night_light = !self.night_light;
                self.anim_night_sub.set_target(if self.night_light { 1.0 } else { 0.0 });
            }
            6 => self.live_captions = !self.live_captions,
            _ => {}
        }
    }

    pub fn quick_state(&self, idx: usize) -> bool {
        match idx {
            0 => self.dnd,
            1 => self.dark_mode,
            2 => self.keep_awake,
            3 => self.airplane,
            4 => self.hotspot,
            5 => self.night_light,
            6 => self.live_captions,
            _ => false,
        }
    }

    pub fn set_brightness(&mut self, val: f32) {
        let clamped = val.clamp(0.0, 100.0).round();
        if (self.brightness - clamped).abs() >= 1.0 {
            self.brightness = clamped;
            SystemBackend::set_brightness(clamped as u8);
        } else {
            self.brightness = clamped;
        }
    }

    pub fn set_volume(&mut self, val: f32) {
        let clamped = val.clamp(0.0, 100.0).round();
        self.volume = clamped;
        if clamped > 0.0 && self.muted {
            self.muted = false;
            SystemBackend::set_muted(false);
        }
        SystemBackend::set_volume(clamped as u8);
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        SystemBackend::set_muted(self.muted);
    }

    pub fn refresh_telemetry(&mut self) {
        self.sys.refresh();
        self.last_telemetry = Instant::now();
        self.cpu_hist.push_back(self.sys.telemetry.cpu_pct as f32);
        self.mem_hist.push_back(self.sys.telemetry.mem_pct as f32);
        self.gpu_hist.push_back(self.sys.telemetry.gpu_pct as f32);
        if self.cpu_hist.len() > 60 {
            self.cpu_hist.pop_front();
        }
        if self.mem_hist.len() > 60 {
            self.mem_hist.pop_front();
        }
        if self.gpu_hist.len() > 60 {
            self.gpu_hist.pop_front();
        }
    }

    /// Tick all active animations. Returns `true` if another frame should be scheduled immediately.
    pub fn tick_animations(&mut self, now: Instant) -> bool {
        self.anim_meter_b_hover
            .set_target(if self.hovered == HoverId::BrightnessSlider || self.dragging_brightness { 1.0 } else { 0.0 });
        self.anim_meter_v_hover
            .set_target(if self.hovered == HoverId::VolumeSlider || self.dragging_volume { 1.0 } else { 0.0 });

        let mut active = false;
        active |= self.anim_wifi.tick(now);
        active |= self.anim_bt.tick(now);
        active |= self.anim_night_sub.tick(now);
        active |= self.anim_keep_sub.tick(now);
        active |= self.anim_dark.tick(now);
        active |= self.anim_meter_b_hover.tick(now);
        active |= self.anim_meter_v_hover.tick(now);

        // Panel unfold (0.26s) + battery fill (0.75s) + dot matrix stagger (0.55s)
        if now.duration_since(self.open_at).as_secs_f32() < 0.80 {
            active = true;
        }
        // Sub-view roll transition (0.22s)
        if now.duration_since(self.view_changed_at).as_secs_f32() < 0.25 {
            active = true;
        }
        active
    }
}

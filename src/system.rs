#[cfg(target_os = "linux")]
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Telemetry {
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub battery_health: u8,
    pub cpu_pct: u8,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub mem_pct: u8,
    pub gpu_pct: u8,
    pub cpu_name: String,
    pub gpu_name: String,
    pub cpu_cores: usize,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            battery_pct: 100,
            battery_charging: false,
            battery_health: 100,
            cpu_pct: 0,
            mem_used_gb: 0.0,
            mem_total_gb: 0.0,
            mem_pct: 0,
            gpu_pct: 0,
            cpu_name: "Processor".into(),
            gpu_name: "Graphics".into(),
            cpu_cores: 4,
        }
    }
}

/// Background-fetched real system state (zero UI blocking).
#[derive(Clone, Debug, Default)]
pub struct LiveSnapshot {
    pub wifi_on: Option<bool>,
    pub wifi_ssid: Option<String>,
    pub wifi_networks: Vec<String>,
    pub bt_on: Option<bool>,
    pub bt_devices: Vec<String>,
    pub drives: Vec<(String, String)>,
    pub brightness: Option<u8>,
    pub audio: Option<(u8, bool)>,
    pub local_time: Option<LocalDateTime>,
}

#[derive(Clone, Copy, Debug)]
pub struct LocalDateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub weekday: u32, // 0 = Monday .. 6 = Sunday
    pub hour: u32,
    pub minute: u32,
}

impl Default for LocalDateTime {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 12,
            day: 23,
            weekday: 2,
            hour: 12,
            minute: 0,
        }
    }
}

pub struct SystemBackend {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    prev_cpu_idle: u64,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    prev_cpu_total: u64,
    pub telemetry: Telemetry,
}

impl SystemBackend {
    pub fn new() -> Self {
        let mut backend = Self {
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            prev_cpu_idle: 0,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            prev_cpu_total: 0,
            telemetry: Telemetry::default(),
        };
        backend.read_static_info();
        backend.refresh();
        backend
    }

    fn read_static_info(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Ok(info) = std::fs::read_to_string("/proc/cpuinfo") {
                let mut cores = 0usize;
                for line in info.lines() {
                    if line.starts_with("processor") {
                        cores += 1;
                    } else if line.starts_with("model name") && self.telemetry.cpu_name == "Processor" {
                        if let Some((_, val)) = line.split_once(':') {
                            self.telemetry.cpu_name = val.trim().to_string();
                        }
                    }
                }
                if cores > 0 {
                    self.telemetry.cpu_cores = cores;
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            unsafe {
                use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
                let mut si = SYSTEM_INFO::default();
                GetSystemInfo(&mut si);
                if si.dwNumberOfProcessors > 0 {
                    self.telemetry.cpu_cores = si.dwNumberOfProcessors as usize;
                }
            }
            if let Ok(name) = std::env::var("PROCESSOR_IDENTIFIER") {
                if !name.is_empty() {
                    self.telemetry.cpu_name = name;
                }
            }
        }
    }

    /// Fetch exact local system date & time (no chrono dependency needed).
    pub fn read_local_time() -> LocalDateTime {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::System::SystemInformation::GetLocalTime;
            let st = GetLocalTime();
            // Windows wDayOfWeek: 0=Sun..6=Sat -> convert to 0=Mon..6=Sun
            let wd = (st.wDayOfWeek as u32 + 6) % 7;
            return LocalDateTime {
                year: st.wYear as i32,
                month: st.wMonth as u32,
                day: st.wDay as u32,
                weekday: wd,
                hour: st.wHour as u32,
                minute: st.wMinute as u32,
            };
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(out) = Command::new("date").arg("+%Y %m %d %u %H %M").output() {
                let s = String::from_utf8_lossy(&out.stdout);
                let parts: Vec<u32> = s.split_whitespace().filter_map(|p| p.parse().ok()).collect();
                if parts.len() == 6 {
                    return LocalDateTime {
                        year: parts[0] as i32,
                        month: parts[1],
                        day: parts[2],
                        weekday: parts[3].saturating_sub(1),
                        hour: parts[4],
                        minute: parts[5],
                    };
                }
            }
        }
        LocalDateTime::default()
    }

    /// Refresh CPU, memory, battery, and GPU telemetry using fast native OS APIs.
    pub fn refresh(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
                if let Some(first) = stat.lines().next() {
                    let nums: Vec<u64> = first
                        .split_whitespace()
                        .skip(1)
                        .filter_map(|s| s.parse().ok())
                        .collect();
                    if nums.len() >= 4 {
                        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
                        let total: u64 = nums.iter().sum();
                        if self.prev_cpu_total > 0 && total > self.prev_cpu_total {
                            let d_total = total - self.prev_cpu_total;
                            let d_idle = idle.saturating_sub(self.prev_cpu_idle);
                            let busy = d_total.saturating_sub(d_idle) as f32 / d_total as f32;
                            self.telemetry.cpu_pct = (busy * 100.0).round().clamp(0.0, 100.0) as u8;
                        }
                        self.prev_cpu_idle = idle;
                        self.prev_cpu_total = total;
                    }
                }
            }

            if let Ok(mem) = std::fs::read_to_string("/proc/meminfo") {
                let mut total_kb = 0u64;
                let mut avail_kb = 0u64;
                for line in mem.lines() {
                    if let Some(rest) = line.strip_prefix("MemTotal:") {
                        total_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                    } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                        avail_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                    }
                }
                if total_kb > 0 {
                    let used_kb = total_kb.saturating_sub(avail_kb);
                    self.telemetry.mem_total_gb = total_kb as f32 / 1_048_576.0;
                    self.telemetry.mem_used_gb = used_kb as f32 / 1_048_576.0;
                    self.telemetry.mem_pct = ((used_kb as f32 / total_kb as f32) * 100.0)
                        .round()
                        .clamp(0.0, 100.0) as u8;
                }
            }

            if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("BAT") {
                        let base = entry.path();
                        if let Ok(cap) = std::fs::read_to_string(base.join("capacity")) {
                            if let Ok(v) = cap.trim().parse::<u8>() {
                                self.telemetry.battery_pct = v.min(100);
                            }
                        }
                        if let Ok(status) = std::fs::read_to_string(base.join("status")) {
                            self.telemetry.battery_charging = status.trim().eq_ignore_ascii_case("charging")
                                || status.trim().eq_ignore_ascii_case("full");
                        }
                        if let (Ok(full), Ok(design)) = (
                            std::fs::read_to_string(base.join("energy_full")),
                            std::fs::read_to_string(base.join("energy_full_design")),
                        ) {
                            if let (Ok(f), Ok(d)) = (full.trim().parse::<f32>(), design.trim().parse::<f32>()) {
                                if d > 0.0 {
                                    self.telemetry.battery_health = ((f / d) * 100.0).round().clamp(1.0, 100.0) as u8;
                                }
                            }
                        }
                        break;
                    }
                }
            }

            if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
                for entry in entries.flatten() {
                    let p = entry.path().join("device/gpu_busy_percent");
                    if let Ok(s) = std::fs::read_to_string(p) {
                        if let Ok(v) = s.trim().parse::<u8>() {
                            self.telemetry.gpu_pct = v.min(100);
                            break;
                        }
                    }
                }
            }
        }

        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::Foundation::FILETIME;
            use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
            use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
            use windows::Win32::System::Threading::GetSystemTimes;

            let mut sps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut sps).is_ok() {
                if sps.BatteryLifePercent <= 100 {
                    self.telemetry.battery_pct = sps.BatteryLifePercent;
                }
                self.telemetry.battery_charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
            }

            let mut ms = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
                let used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                self.telemetry.mem_total_gb = ms.ullTotalPhys as f32 / 1_073_741_824.0;
                self.telemetry.mem_used_gb = used as f32 / 1_073_741_824.0;
                self.telemetry.mem_pct = ms.dwMemoryLoad.min(100) as u8;
            }

            let ft_to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let i = ft_to_u64(idle);
                let t = ft_to_u64(kernel).saturating_add(ft_to_u64(user));
                if self.prev_cpu_total > 0 && t > self.prev_cpu_total {
                    let dt = t - self.prev_cpu_total;
                    let di = i.saturating_sub(self.prev_cpu_idle);
                    let busy = dt.saturating_sub(di) as f32 / dt as f32;
                    self.telemetry.cpu_pct = (busy * 100.0).round().clamp(0.0, 100.0) as u8;
                }
                self.prev_cpu_idle = i;
                self.prev_cpu_total = t;
            }
        }
    }

    /// Collect all live Wi-Fi, Bluetooth, Drives, Brightness, Audio, and Time data on a background thread.
    pub fn collect_live_snapshot() -> LiveSnapshot {
        let mut snap = LiveSnapshot::default();
        snap.local_time = Some(Self::read_local_time());
        snap.audio = Self::read_audio();
        snap.brightness = Self::read_brightness();

        #[cfg(target_os = "linux")]
        {
            // Wi-Fi SSID & state
            if let Ok(out) = Command::new("nmcli").args(["radio", "wifi"]).output() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase();
                if s == "enabled" || s == "disabled" {
                    snap.wifi_on = Some(s == "enabled");
                }
            }
            if let Ok(out) = Command::new("nmcli")
                .args(["-t", "-f", "active,ssid", "dev", "wifi"])
                .output()
            {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut nets = Vec::new();
                for line in text.lines() {
                    if let Some((active, ssid)) = line.split_once(':') {
                        let ssid = ssid.trim();
                        if ssid.is_empty() {
                            continue;
                        }
                        if active == "yes" {
                            snap.wifi_ssid = Some(ssid.to_string());
                        } else if !nets.contains(&ssid.to_string()) && nets.len() < 6 {
                            nets.push(ssid.to_string());
                        }
                    }
                }
                snap.wifi_networks = nets;
            }

            // Bluetooth connected devices (EMPTY when none connected!)
            if let Ok(out) = Command::new("bluetoothctl").args(["show"]).output() {
                let s = String::from_utf8_lossy(&out.stdout);
                if s.contains("Powered: yes") {
                    snap.bt_on = Some(true);
                } else if s.contains("Powered: no") {
                    snap.bt_on = Some(false);
                }
            }
            if let Ok(out) = Command::new("bluetoothctl").args(["devices", "Connected"]).output() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    // Format: "Device AA:BB:CC:DD:EE:FF Device Name"
                    if let Some(rest) = line.strip_prefix("Device ") {
                        if let Some((_, name)) = rest.split_once(' ') {
                            let n = name.trim();
                            if !n.is_empty() {
                                snap.bt_devices.push(n.to_string());
                            }
                        }
                    }
                }
            }

            // Drives via df
            if let Ok(out) = Command::new("df").args(["-h", "/"]).output() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = text.lines().nth(1) {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 4 {
                        snap.drives.push(("Root (/)".into(), format!("{} free of {}", cols[3], cols[1])));
                    }
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            let (wifi_on, ssid, nets) = win_queries::read_wifi();
            snap.wifi_on = wifi_on;
            snap.wifi_ssid = ssid;
            snap.wifi_networks = nets;

            let (bt_on, bt_devs) = win_queries::read_bluetooth();
            snap.bt_on = bt_on;
            snap.bt_devices = bt_devs;

            snap.drives = win_queries::read_drives();
        }

        snap
    }

    pub fn read_audio() -> Option<(u8, bool)> {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| unsafe { win_audio::get_volume_and_mute() })
                .join()
                .ok()
                .flatten()
        }
        #[cfg(target_os = "linux")]
        {
            let out = Command::new("wpctl")
                .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
                .output()
                .ok()?;
            let text = String::from_utf8_lossy(&out.stdout);
            let muted = text.contains("MUTED");
            let val = text.split_whitespace().nth(1)?.parse::<f32>().ok()?;
            Some(((val * 100.0).round().clamp(0.0, 100.0) as u8, muted))
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        None
    }

    pub fn read_brightness() -> Option<u8> {
        #[cfg(target_os = "linux")]
        {
            let out = Command::new("brightnessctl").args(["-m"]).output().ok()?;
            let text = String::from_utf8_lossy(&out.stdout);
            let pct_field = text.split(',').nth(3)?;
            pct_field.trim_end_matches('%').parse::<u8>().ok()
        }
        #[cfg(target_os = "windows")]
        {
            win_queries::get_brightness()
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        None
    }

    pub fn set_volume(pct: u8) {
        #[cfg(target_os = "windows")]
        {
            let v = pct.min(100);
            std::thread::spawn(move || unsafe {
                let _ = win_audio::set_volume(v);
            });
        }
        #[cfg(target_os = "linux")]
        {
            let pct_str = format!("{}%", pct.min(100));
            std::thread::spawn(move || {
                let _ = Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", pct as f32 / 100.0)])
                    .output();
                let _ = Command::new("pactl")
                    .args(["set-sink-volume", "@DEFAULT_SINK@", &pct_str])
                    .output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = pct;
    }

    pub fn set_muted(muted: bool) {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(move || unsafe {
                let _ = win_audio::set_mute(muted);
            });
        }
        #[cfg(target_os = "linux")]
        {
            let wp = if muted { "1" } else { "0" };
            let pa = if muted { "1" } else { "0" };
            std::thread::spawn(move || {
                let _ = Command::new("wpctl")
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", wp])
                    .output();
                let _ = Command::new("pactl")
                    .args(["set-sink-mute", "@DEFAULT_SINK@", pa])
                    .output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = muted;
    }

    pub fn set_brightness(pct: u8) {
        #[cfg(target_os = "windows")]
        {
            let val = pct.clamp(5, 100);
            std::thread::spawn(move || {
                win_queries::set_brightness(val);
            });
        }
        #[cfg(target_os = "linux")]
        {
            let pct_str = format!("{}%", pct.clamp(5, 100));
            std::thread::spawn(move || {
                let _ = Command::new("brightnessctl").args(["set", &pct_str]).output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = pct;
    }

    pub fn set_keep_awake(on: bool) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::System::Power::{
                SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
            };
            let flags = if on {
                ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            let _ = SetThreadExecutionState(flags);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = on;
    }

    pub fn set_wifi(enabled: bool) {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(move || win_queries::set_wifi(enabled));
        }
        #[cfg(target_os = "linux")]
        {
            let mode = if enabled { "on" } else { "off" };
            std::thread::spawn(move || {
                let _ = Command::new("nmcli").args(["radio", "wifi", mode]).output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = enabled;
    }

    pub fn set_bluetooth(enabled: bool) {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(move || win_queries::set_bluetooth(enabled));
        }
        #[cfg(target_os = "linux")]
        {
            let mode = if enabled { "on" } else { "off" };
            std::thread::spawn(move || {
                let _ = Command::new("bluetoothctl").args(["power", mode]).output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = enabled;
    }

    pub fn open_live_captions() {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("LiveCaptions.exe")
                    .creation_flags(0x0800_0000)
                    .spawn();
            });
        }
    }

    pub fn open_phone_link() {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .creation_flags(0x0800_0000)
                    .args(["/C", "start", "", "ms-phone:"])
                    .spawn();
            });
        }
    }

    pub fn open_system_settings() {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .creation_flags(0x0800_0000)
                    .args(["/C", "start", "", "ms-settings:"])
                    .spawn();
            });
        }
    }

    pub fn open_accessibility() {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .creation_flags(0x0800_0000)
                    .args(["/C", "start", "", "ms-settings:easeofaccess"])
                    .spawn();
            });
        }
    }

    pub fn open_project() {
        #[cfg(target_os = "windows")]
        {
            std::thread::spawn(|| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("DisplaySwitch.exe")
                    .creation_flags(0x0800_0000)
                    .spawn();
            });
        }
    }

    pub fn media_key(vk: u8) {
        #[cfg(target_os = "windows")]
        unsafe {
            extern "system" {
                fn keybd_event(b_vk: u8, b_scan: u8, dw_flags: u32, dw_extra_info: usize);
            }
            const KEYEVENTF_KEYUP: u32 = 0x0002;
            keybd_event(vk, 0, 0, 0);
            keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
        }
        #[cfg(target_os = "linux")]
        {
            let cmd = match vk {
                0xB1 => "previous",
                0xB0 => "next",
                _ => "play-pause",
            };
            std::thread::spawn(move || {
                let _ = Command::new("playerctl").arg(cmd).output();
            });
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let _ = vk;
    }

    pub fn media_prev() {
        Self::media_key(0xB1); // VK_MEDIA_PREV_TRACK
    }

    pub fn media_play_pause() {
        Self::media_key(0xB3); // VK_MEDIA_PLAY_PAUSE
    }

    pub fn media_next() {
        Self::media_key(0xB0); // VK_MEDIA_NEXT_TRACK
    }
}

#[cfg(target_os = "windows")]
mod win_audio {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe fn get_endpoint() -> windows::core::Result<IAudioEndpointVolume> {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }

    pub unsafe fn get_volume_and_mute() -> Option<(u8, bool)> {
        let ep = get_endpoint().ok()?;
        let scalar = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        Some(((scalar * 100.0).round().clamp(0.0, 100.0) as u8, muted))
    }

    pub unsafe fn set_volume(pct: u8) -> windows::core::Result<()> {
        let ep = get_endpoint()?;
        let scalar = (pct as f32 / 100.0).clamp(0.0, 1.0);
        ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
    }

    pub unsafe fn set_mute(muted: bool) -> windows::core::Result<()> {
        let ep = get_endpoint()?;
        ep.SetMute(muted, std::ptr::null())
    }
}

#[cfg(target_os = "windows")]
mod win_queries {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn run_ps(script: &str) -> Option<String> {
        let out = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn get_brightness() -> Option<u8> {
        let txt = run_ps("(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness")?;
        txt.trim().parse::<u8>().ok().map(|v| v.min(100))
    }

    pub fn set_brightness(pct: u8) {
        let cmd = format!(
            "$m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1; if ($m) {{ Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Brightness = [byte]{}; Timeout = [uint32]1 }} | Out-Null }}",
            pct.clamp(5, 100)
        );
        let _ = run_ps(&cmd);
    }

    pub fn read_wifi() -> (Option<bool>, Option<String>, Vec<String>) {
        let mut wifi_on = None;
        let mut ssid = None;
        let mut nets = Vec::new();

        if let Ok(out) = Command::new("netsh")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["wlan", "show", "interfaces"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("State") {
                    if let Some((_, val)) = rest.split_once(':') {
                        let v = val.trim().to_ascii_lowercase();
                        if v.contains("connected") && !v.contains("disconnected") {
                            wifi_on = Some(true);
                        }
                    }
                } else if l.starts_with("SSID") && !l.starts_with("BSSID") {
                    if let Some((_, val)) = l.split_once(':') {
                        let name = val.trim();
                        if !name.is_empty() {
                            ssid = Some(name.to_string());
                            wifi_on = Some(true);
                        }
                    }
                }
            }
        }

        if let Ok(out) = Command::new("netsh")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["wlan", "show", "networks"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let l = line.trim();
                if l.starts_with("SSID ") {
                    if let Some((_, val)) = l.split_once(':') {
                        let name = val.trim();
                        if !name.is_empty()
                            && Some(name) != ssid.as_deref()
                            && !nets.contains(&name.to_string())
                            && nets.len() < 5
                        {
                            nets.push(name.to_string());
                        }
                    }
                }
            }
        }

        (wifi_on, ssid, nets)
    }

    pub fn read_bluetooth() -> (Option<bool>, Vec<String>) {
        // Real query: only devices that are actively connected (empty when none connected!)
        let script = r#"
$devs = Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' -and $_.FriendlyName -notmatch 'Radio|Enumerator|Adapter|LE Enumerator|Transport|Service|Profile|RFCOMM' }
$radio = Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object { $_.FriendlyName -match 'Radio|Bluetooth Adapter' } | Select-Object -First 1
if ($radio) { Write-Output ("RADIO:" + $radio.Status) }
foreach ($d in $devs) { Write-Output ("DEV:" + $d.FriendlyName) }
"#;
        let mut bt_on = None;
        let mut devices = Vec::new();
        if let Some(txt) = run_ps(script) {
            for line in txt.lines() {
                let l = line.trim();
                if let Some(st) = l.strip_prefix("RADIO:") {
                    bt_on = Some(st.eq_ignore_ascii_case("OK"));
                } else if let Some(name) = l.strip_prefix("DEV:") {
                    let n = name.trim();
                    if !n.is_empty() && !devices.contains(&n.to_string()) {
                        devices.push(n.to_string());
                    }
                }
            }
        }
        (bt_on, devices)
    }

    pub fn read_drives() -> Vec<(String, String)> {
        let script = r#"
Get-PSDrive -PSProvider FileSystem -ErrorAction SilentlyContinue | Where-Object { $_.Used -ne $null -and $_.Free -ne $null } | ForEach-Object {
  $free = [math]::Round($_.Free / 1GB, 0)
  $tot = [math]::Round(($_.Used + $_.Free) / 1GB, 0)
  if ($tot -gt 0) { Write-Output ("{0}:|{1} GB free of {2} GB" -f $_.Name, $free, $tot) }
}
"#;
        let mut out = Vec::new();
        if let Some(txt) = run_ps(script) {
            for line in txt.lines() {
                if let Some((name, desc)) = line.trim().split_once('|') {
                    out.push((name.to_string(), desc.to_string()));
                }
            }
        }
        out
    }

    pub fn set_wifi(enabled: bool) {
        let action = if enabled { "enabled" } else { "disabled" };
        let _ = Command::new("netsh")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["interface", "set", "interface", "Wi-Fi", action])
            .output();
    }

    pub fn set_bluetooth(enabled: bool) {
        let verb = if enabled { "Enable-PnpDevice" } else { "Disable-PnpDevice" };
        let script = format!(
            "Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object {{ $_.FriendlyName -match 'Radio|Adapter' }} | {} -Confirm:$false -ErrorAction SilentlyContinue",
            verb
        );
        let _ = run_ps(&script);
    }
}

/// Anchor panel to bottom-right right above the Windows taskbar with exact rounded corners.
#[cfg(target_os = "windows")]
pub fn configure_windows_panel(hwnd_raw: isize, width_px: i32, height_px: i32, radius_px: i32) {
    if width_px <= 0 || height_px <= 0 {
        return;
    }
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, SetWindowPos, SystemParametersInfoW, HWND_TOPMOST, SPI_GETWORKAREA,
        SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    unsafe {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);

        let mut work = RECT::default();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            let margin = 12;
            let x = (work.right - width_px - margin).max(work.left);
            let y = (work.bottom - height_px - margin).max(work.top);
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, width_px, height_px, SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(hwnd);
        }

        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&pref) as u32,
        );
        if radius_px > 0 {
            // Exact width/height prevents the 1px white clipping strip on the right edge
            let rgn = CreateRoundRectRgn(0, 0, width_px, height_px, radius_px * 2, radius_px * 2);
            let _ = SetWindowRgn(hwnd, rgn, true);
        }
    }
}

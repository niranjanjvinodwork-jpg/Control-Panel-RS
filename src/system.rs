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
            battery_pct: 78,
            battery_charging: true,
            battery_health: 96,
            cpu_pct: 10,
            mem_used_gb: 3.3,
            mem_total_gb: 6.0,
            mem_pct: 55,
            gpu_pct: 4,
            cpu_name: "Processor".into(),
            gpu_name: "Graphics".into(),
            cpu_cores: 4,
        }
    }
}

pub struct SystemBackend {
    prev_cpu_idle: u64,
    prev_cpu_total: u64,
    pub telemetry: Telemetry,
}

impl SystemBackend {
    pub fn new() -> Self {
        let mut backend = Self {
            prev_cpu_idle: 0,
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
    }

    /// Refresh CPU, memory, battery, and GPU telemetry using zero-dependency procfs/sysfs reads.
    pub fn refresh(&mut self) {
        #[cfg(target_os = "linux")]
        {
            // 1. CPU from /proc/stat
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

            // 2. Memory from /proc/meminfo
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

            // 3. Battery from /sys/class/power_supply/BAT*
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

            // 4. GPU busy percent from sysfs (AMD/Intel if exposed)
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
    }

    pub fn set_volume(pct: u8) {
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
        #[cfg(not(target_os = "linux"))]
        let _ = pct;
    }

    pub fn set_muted(muted: bool) {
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
        #[cfg(not(target_os = "linux"))]
        let _ = muted;
    }

    pub fn set_brightness(pct: u8) {
        #[cfg(target_os = "linux")]
        {
            let pct_str = format!("{}%", pct.clamp(5, 100));
            std::thread::spawn(move || {
                let _ = Command::new("brightnessctl").args(["set", &pct_str]).output();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pct;
    }

    pub fn set_wifi(enabled: bool) {
        #[cfg(target_os = "linux")]
        {
            let mode = if enabled { "on" } else { "off" };
            std::thread::spawn(move || {
                let _ = Command::new("nmcli").args(["radio", "wifi", mode]).output();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = enabled;
    }

    pub fn set_bluetooth(enabled: bool) {
        #[cfg(target_os = "linux")]
        {
            let mode = if enabled { "on" } else { "off" };
            std::thread::spawn(move || {
                let _ = Command::new("bluetoothctl").args(["power", mode]).output();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = enabled;
    }
}

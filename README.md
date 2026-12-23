# Control Panel RS

Ultra-lightweight pure-Rust rebuild of the **Glassline Horizon Control Center** panel.

## Features

- **Glassline Horizon UI**: Light & Dark frosted glass themes, `26 px` rounded panel, inner specular border, soft layered shadow, and exact tab/section layout (`Controls`, `Today`, `GlassLive`, `Settings`, `Notifications`, `Phone Link`).
- **Vector Icons & Animations**: Crisp anti-aliased vector icons via `tiny-skia`, cached glyph rendering via `fontdue`, and exact `cubic-bezier(0.2, 0.78, 0.22, 1)` easing for panel unfold, sub-view roll transitions, toggle slides, hover tick scaling, staggered dot-matrix telemetry reveal, and battery liquid fill.
- **Interactive Controls & Sub-Views**:
  - **Wi-Fi** & **Bluetooth** radio toggles and sub-views
  - **Brightness** (33-tick slider & 51-tick `270°` rotary dial in `Display`)
  - **Sound** (33-tick & 61-tick meters, clickable mute, output selector, microphone & app mixer)
  - **7 Quick Switches**: `Do Not Disturb`, `Dark Mode`, `Keep Awake`, `Airplane Mode`, `Hotspot`, `Night Light`, `Live Captions`
  - **Telemetry & Sub-Views**: `Battery` (dual cells + power mode), `Hardware` (multi-series live chart), `Devices`, `Today` (world clocks, calendar, agenda), `Notifications`
- **Minimal RAM & CPU**: Pure event-driven `winit` + `softbuffer` + `tiny-skia` + `fontdue` (no Electron, WebView, or GPU context required). Sleeps when idle (`ControlFlow::WaitUntil`) and refreshes system telemetry every 2 seconds.
- **Real Linux System Backend**: Reads `/proc/stat`, `/proc/meminfo`, `/proc/cpuinfo`, `/sys/class/power_supply/BAT*`, and `/sys/class/drm/*/device/gpu_busy_percent`, with async `wpctl`/`pactl`, `brightnessctl`, `nmcli`, and `bluetoothctl` hooks.

## Snapshots

| Light Mode | Dark Mode | Display Dial | Sound Mixer |
| :---: | :---: | :---: | :---: |
| ![Light](snapshots/controls_light.png) | ![Dark](snapshots/controls_dark.png) | ![Display](snapshots/display.png) | ![Sound](snapshots/sound.png) |

## Download & Install

Pre-built binaries are built automatically by GitHub Actions for **Windows (`.exe`)** and **Linux**:

1. Open the [**Releases**](https://github.com/niranjanjvinodwork-jpg/Control-Panel-RS/releases) page (or the **Actions** tab → latest `Build & Release` run → **Artifacts**).
2. Download:
   - **Windows:** `control-panel-rs-windows-x86_64.exe` — double-click to run (no installer needed).
   - **Linux:** `control-panel-rs-linux-x86_64` — run `chmod +x control-panel-rs-linux-x86_64 && ./control-panel-rs-linux-x86_64`.

## Build from Source

```bash
cargo build --release
./target/release/glassline-control         # Light glass (default)
./target/release/glassline-control --dark  # Dark glass
./target/release/glassline-control --snapshot snapshots  # Export 2x PNG snapshots
```

### Keyboard Shortcuts

- **`D`** — Toggle Dark Mode
- **`Esc`** — Return to `Controls` or quit

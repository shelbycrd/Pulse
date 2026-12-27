# Using and building Pulse

## Run

On Windows 10 or 11 (64-bit), run `pulse.exe`. Pulse appears as a compact floating HUD. Left-click its tray icon or press Ctrl+Alt+P (default shortcut) to toggle visibility. Right-click the tray icon or interactive overlay to open its menu; choose **Settings...** for customization or **Exit Pulse** to quit. Drag the overlay by its surface when click-through is disabled. The overlay remains visible and clickable if neither the tray nor shortcut is available, so it cannot become inaccessible.

## Settings

The native settings window applies changes immediately. Choose a global display mode, orientation, theme, font, HUD scale, spacing and opacity. Select a metric to set its visibility, accent and indicator style, or move it up/down. The same renderer draws the live metric preview. Choose a graphics adapter, sampling interval (1, 2 or 5 seconds) and shortcut. Hardware and battery information are available in the tray menu; the settings window also opens battery details.

Preferences are saved locally to `%LOCALAPPDATA%\Pulse\overlay.conf`. **Reset** restores overlay defaults; **Import** and **Export** transfer a versioned `.conf` file containing display preferences only (not session position, hidden state or Windows startup registration). Exported files are plain text. Start with Windows is opt-in and registers the current executable for the current Windows user.

Live history holds up to 60 recent visible percentage samples on a fixed 0–100% scale; missing readings create gaps. Network throughput and uptime remain numeric. History is memory-only and resets when visibility/sampling interval changes, after sleep or restart. Switching graphics adapters clears GPU/VRAM history. Samples may be skipped while the UI is busy; the horizontal axis represents sample order, not exact elapsed time.

## Build and package

Requirements: stable Rust/Cargo, Windows x64 MSVC build tools with a Windows SDK (including `rc.exe`), Windows 10/11. No external Rust crates are needed. MSVC builds embed the original icon, a per-monitor DPI manifest and executable version metadata.

```powershell
git clone https://github.com/shelbycrd/Pulse.git
cd Pulse
cargo test --locked
cargo build --release --locked
.\target\release\pulse.exe
```

To prepare an unsigned portable ZIP and SHA-256 checksums without publishing a release:

```powershell
.\scripts\package-release.ps1
Get-FileHash .\target\release\pulse.exe -Algorithm SHA256
```

The package is placed in the ignored `dist/` directory. Windows CI builds, tests and packages the executable as workflow artifacts; it does not automatically publish a GitHub release.

## Reading the metrics

- **CPU/RAM:** Windows system APIs provide overall CPU and physical memory. PDH counters supply total/logical CPU readings and frequency where available; the power manager's reported average processor frequency is a fallback. Older/group-limited system API fallback is not an all-group measurement on systems with more than 64 logical CPUs. CPU package temperature is N/A without a verified source.
- **GPU:** DXGI enumerates graphics adapters and dedicated VRAM capacity. PDH groups per-process GPU engine instances and reports the busiest physical engine; it also supplies dedicated memory usage. Integrated adapters may not expose meaningful dedicated VRAM. Optional WDDM 2.4+ adapter queries expose driver-reported temperature, engine-0 and memory clocks, and power percentage. The latter is not power in watts; unsupported fields remain N/A. These optional queries run at a slower cadence and read physical adapter 0 for each logical adapter.
- **Disk/network:** Capacity refers to the Windows volume; PDH read/write rates aggregate physical disks. Network rates aggregate reported interfaces and can include virtual interfaces. PDH rates need two samples and may be unavailable on restricted systems or while counters warm up.
- **Battery:** Health is reported full-charge capacity divided by design capacity. Driver support determines voltage, charge/discharge power, cycle count and capacities. Multiple absolute-capacity system packs are combined for health. Relative-unit capacities are not shown as Wh. On systems without a battery, battery widgets are hidden.
- **Windowing:** Pulse is a native Win32 overlay, not a game injection tool. Exclusive-fullscreen game overlays are not supported. The worker slows to six seconds when hidden; the renderer uses GDI+ antialiasing and keeps histories in memory. Multi-monitor visual behavior and driver compatibility can vary; no privileged driver is installed.

## Troubleshooting

If a metric stays N/A, check the corresponding Windows counter/hardware provider. Pulse does not substitute invented measurements. If the shortcut is unavailable, use the tray icon or the overlay context menu. For a local hardware diagnostic without exporting personal data:

```powershell
cargo test --locked hardware_diagnostics -- --ignored --nocapture
```

The diagnostic prints hardware readings to the local console. Review them before sharing.

When reporting an issue, include your Windows version, Pulse build version, affected metric or control, and steps to reproduce it. Remove personal information from any screenshots or diagnostic output before sharing.

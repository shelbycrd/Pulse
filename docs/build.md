# Using and building Pulse

## Run

On Windows 10 or 11 (64-bit), run `pulse.exe` from a build. Pulse appears as a compact floating HUD. Left-click the tray icon or press Ctrl+Alt+P to toggle visibility (if that shortcut is available). Right-click the tray icon to change the display style, metrics, layout, graphics adapter, opacity and behavior; choose Exit Pulse to quit. Drag the overlay by its surface when click-through is disabled. Battery and hardware information are available from the tray menu.

The optional Start with Windows command registers only the current executable in your Windows user startup settings. It is off unless explicitly enabled by the user. Preferences are written to `%LOCALAPPDATA%\Pulse\overlay.conf`.

## Build

Requirements: stable Rust and Cargo, Windows MSVC C++ build tools, and Windows 10/11. No external Rust crates are needed.

```powershell
git clone https://github.com/shelbycrd/Pulse.git
cd Pulse
cargo test --locked
cargo build --release --locked
.\target\release\pulse.exe
```

A successful Windows GitHub Actions run also publishes the executable as a workflow artifact. This is a development build, not a signed installer.

## Reading the metrics

- CPU, memory and power status use Windows APIs. PDH performance counters provide CPU frequency/logical CPU readings, GPU, disk and network activity. Rate readings need two samples; N/A can appear while warming up.
- GPU usage uses the busiest reported physical engine for the selected adapter, grouping per-process engine instances. DXGI reports dedicated memory capacity; PDH reports dedicated usage. Integrated graphics may not have meaningful dedicated VRAM capacity.
- Disk capacity refers to the Windows drive; disk read/write rates aggregate physical disks. Network rates aggregate reported network interfaces and can include virtual interfaces.
- Battery health is reported full-charge capacity divided by design capacity. Voltage, power flow, cycle count and capacities depend on battery-driver support; multiple reported absolute-capacity packs are combined for health. Relative-unit capacity is not shown as Wh. A system with no battery hides battery widgets.
- CPU/GPU temperatures, GPU clock and power, and exclusive-fullscreen game overlays have no portable implementation in this build. The overlay uses regular Windows windowing, not injection or a kernel driver.

Telemetry is sampled in a worker thread; the update cadence slows when the overlay is hidden. The native renderer uses GDI+ antialiasing, not a browser runtime.

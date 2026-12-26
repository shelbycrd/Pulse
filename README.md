# Pulse

Your system's heartbeat, at a glance.

A lightweight, native Windows system monitor written in Rust. Pulse displays live hardware telemetry in a floating, tray-controlled HUD with circular gauges or segmented bars.

- CPU utilization, logical CPU readings, frequency and RAM
- GPU utilization and dedicated VRAM across detected graphics adapters
- Disk activity, Windows-volume capacity, network throughput and uptime
- Battery charge, design/full-charge capacity, health, voltage, power flow and cycle count when supported
- Draggable, DPI-aware overlay with optional click-through, topmost, opacity and fullscreen hiding
- Tray controls and Ctrl+Alt+P visibility shortcut

Unsupported measurements display N/A. Pulse does not require a network connection or external monitoring service. Temperature, GPU clock/power sensors and advanced settings are not yet implemented.

## Run and build

See [usage and build instructions](docs/build.md). Pulse is in active development; this is not a finalized public release.

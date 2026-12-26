# Pulse

Your system's heartbeat, at a glance.

Pulse is a lightweight, native Rust system monitor for Windows 10/11 x64. It displays real-time hardware readings in a floating, tray-controlled HUD. No browser runtime, external Rust dependencies, monitoring service, or network connection required.

- CPU, RAM, GPU/VRAM, disk, network, battery and uptime readings
- Circular gauges, segmented bars and rolling history graphs
- Native settings: live preview, themes, metrics, layout, scale, opacity, refresh rate and keyboard shortcut
- Multiple graphics adapters, optional startup, fullscreen hiding and click-through

Unsupported measurements display N/A. Sensor availability depends on Windows and hardware drivers.

## Getting started

See [usage and build instructions](docs/build.md) for controls, requirements, limitations and portable packaging. Pulse is in development toward v0.1.0; no formal release has been published.

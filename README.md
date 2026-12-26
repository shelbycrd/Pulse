# Pulse

Your system's heartbeat, at a glance.

Pulse is a lightweight, native Windows system-monitoring utility in development, written in Rust. Its goal is to display CPU, GPU, memory, and battery information in a customizable floating overlay controlled from the system tray.

## Status

The initial monitoring foundation includes native Windows CPU usage, physical memory usage, and battery charge readings. Battery health calculations are implemented; live capacity collection, GPU monitoring, the tray, and the overlay are not yet implemented.

Planned overlay styles include horizontal bars and circular gauges with centered values and labels.

## Build

See [build instructions](docs/build.md) to run the current diagnostic executable and tests.

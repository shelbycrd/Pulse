# Building Pulse

## Requirements

- Windows 10 or 11 (64-bit)
- Stable Rust and Cargo, with the MSVC build tools for the Windows MSVC target

No external Rust crates are required for the initial monitoring foundation.

## Build and test

```powershell
cargo test --locked
cargo run --locked
cargo build --release --locked
```

The current executable prints a diagnostic snapshot to the console. CPU utilization is calculated over a one-second sampling interval. The final application will provide a tray-controlled overlay instead.

The pure monitoring calculations can also be tested on non-Windows systems, where live Windows hardware readings are not available.

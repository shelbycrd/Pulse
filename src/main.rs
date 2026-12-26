#[cfg(windows)]
fn main() {
    use pulse::{cpu_usage, memory_usage, windows};
    use std::{thread, time::Duration};

    println!("Pulse — monitoring diagnostics");
    let cpu = windows::cpu_times().ok();
    thread::sleep(Duration::from_secs(1));
    let usage = cpu
        .zip(windows::cpu_times().ok())
        .and_then(|(before, after)| cpu_usage(before, after));
    print_percent("CPU", usage);
    let memory = windows::memory()
        .ok()
        .and_then(|m| memory_usage(m.total_bytes, m.available_bytes));
    print_percent("RAM", memory);
    match windows::battery() {
        Ok(Some(battery)) => print_percent("Battery charge", battery.charge_percent.map(f64::from)),
        Ok(None) => println!("Battery: not present"),
        Err(_) => println!("Battery: unavailable"),
    }
}

#[cfg(windows)]
fn print_percent(label: &str, value: Option<f64>) {
    match value {
        Some(value) => println!("{label}: {value:.1}%"),
        None => println!("{label}: N/A"),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Pulse's live monitoring backend requires Windows.");
}

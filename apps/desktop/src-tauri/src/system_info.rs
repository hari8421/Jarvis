use std::process::Command;

use crate::error::AppError;
use crate::models::SystemInfo;

pub fn get_system_info() -> Result<SystemInfo, AppError> {
    let hostname = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("HOST"))
        .unwrap_or_else(|_| "unknown".to_string());
    let memory_total_mb = memory_total_mb();
    Ok(SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        hostname,
        cpu_count: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        memory_total_mb,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

fn memory_total_mb() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("sysctl").arg("-n").arg("hw.memsize").output().ok()?;
        let bytes: u64 = String::from_utf8_lossy(&output.stdout).trim().parse().ok()?;
        return Some(bytes / (1024 * 1024));
    }
    #[cfg(target_os = "linux")]
    {
        let content = std::fs::read_to_string("/proc/meminfo").ok()?;
        for line in content.lines() {
            if let Some(value) = line.strip_prefix("MemTotal:") {
                let kb: u64 = value.split_whitespace().next()?.parse().ok()?;
                return Some(kb / 1024);
            }
        }
        return None;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = Command::new("systeminfo");
        None
    }
}

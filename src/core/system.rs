use super::parse::{find_bytes, invalid_data};
use std::{fs, io};

pub struct CpuTimes {
    pub total: u64,
    pub idle: u64,
}

pub struct Memory {
    pub total: u64,
    pub used: u64,
}

pub fn read_cpu() -> io::Result<CpuTimes> {
    let bytes = fs::read("/proc/stat")?;
    let text = String::from_utf8_lossy(&bytes);

    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("cpu "))
        .ok_or_else(|| invalid_data("missing cpu line in /proc/stat"))?;

    let values = line
        .split_whitespace()
        .take(8)
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| invalid_data("invalid number in /proc/stat"))
        })
        .collect::<io::Result<Vec<u64>>>()?;

    if values.len() < 5 {
        return Err(invalid_data("short cpu line in /proc/stat"));
    }

    Ok(CpuTimes {
        total: values.iter().sum(),
        idle: values[3] + values[4],
    })
}

pub fn read_memory() -> io::Result<Memory> {
    let bytes = fs::read("/proc/meminfo")?;
    let text = String::from_utf8_lossy(&bytes);

    let total = find_bytes(&text, "MemTotal")?.ok_or_else(|| invalid_data("missing MemTotal"))?;
    let available =
        find_bytes(&text, "MemAvailable")?.ok_or_else(|| invalid_data("missing MemAvailable"))?;

    Ok(Memory {
        total,
        used: total.saturating_sub(available),
    })
}

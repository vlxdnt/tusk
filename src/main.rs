mod monitor;
mod parse;
mod process;
mod system;

use crate::monitor::Monitor;
use std::{io, thread, time::Duration};

fn main() -> io::Result<()> {
    let mut monitor = Monitor::new()?;

    thread::sleep(Duration::from_secs(1));
    monitor.refresh()?;

    for process in &monitor.processes {
        println!(
            "pid: {}\nppid: {}\nname: {}\ncpu: {:.1}%\nram: {} bytes\npath: {}\nuser: {}\ncpu ticks: {}\nstart time: {}\n",
            process.pid,
            process.ppid,
            process.name,
            process.cpu_percent,
            process.ram,
            process.path,
            process.user,
            process.cpu_ticks,
            process.start_time
        );
    }

    println!(
        "total cpu: {:.1}%\nmemory: {} / {} bytes",
        monitor.total_cpu, monitor.memory.used, monitor.memory.total
    );

    Ok(())
}

use super::process::{Process, read_processes};
use super::system::{CpuTimes, Memory, read_cpu, read_memory};
use std::{collections::HashMap, io};

// remembers the previous sample, because CPU usage is the difference between two samples
pub struct Monitor {
    previous_cpu: CpuTimes,
    previous_ticks: HashMap<(u32, u64), u64>,
    pub processes: Vec<Process>,
    pub total_cpu: f32,
    pub memory: Memory,
}

impl Monitor {
    pub fn new() -> io::Result<Self> {
        let mut monitor = Self {
            previous_cpu: read_cpu()?,
            previous_ticks: HashMap::new(),
            processes: Vec::new(),
            total_cpu: 0.0,
            memory: read_memory()?,
        };
        monitor.refresh()?;
        Ok(monitor)
    }

    pub fn refresh(&mut self) -> io::Result<()> {
        let cpu = read_cpu()?;
        let mut processes = read_processes()?;
        let memory = read_memory()?;
        let elapsed_ticks = cpu.total.saturating_sub(self.previous_cpu.total);
        let idle_ticks = cpu.idle.saturating_sub(self.previous_cpu.idle);
        self.total_cpu = percent(elapsed_ticks.saturating_sub(idle_ticks), elapsed_ticks);

        for process in &mut processes {
            // a process that started since the last sample has nothing to compare with
            if let Some(&before) = self.previous_ticks.get(&(process.pid, process.start_time)) {
                let used = process.cpu_ticks.saturating_sub(before);
                process.cpu_percent = percent(used, elapsed_ticks);
            }
        }

        self.previous_ticks = processes
            .iter()
            .map(|process| ((process.pid, process.start_time), process.cpu_ticks))
            .collect();
        self.previous_cpu = cpu;
        self.processes = processes;
        self.memory = memory;
        Ok(())
    }
}

fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 * 100.0 / whole as f64).min(100.0) as f32
}

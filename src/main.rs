use std::{collections::HashMap, fs, io, thread, time::Duration};

struct Process {
    pid: u32,
    ppid: u32,
    name: String,
    ram: u64,
    path: String,
    user: String,
    cpu_ticks: u64,
    start_time: u64,
    cpu_percent: f32,
}

struct Memory {
    total: u64,
    used: u64,
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn read_processes() -> io::Result<Vec<Process>> {
    let mut processes = Vec::new();
    let users = read_users()?;

    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };

        let Some(process) = read_process(pid, &users)? else {
            continue;
        };

        processes.push(process);
    }

    Ok(processes)
}

fn read_process(pid: u32, users: &HashMap<u32, String>) -> io::Result<Option<Process>> {
    let bytes = match fs::read(format!("/proc/{pid}/status")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let text = String::from_utf8_lossy(&bytes);
    let name = find_value(&text, "Name").unwrap_or("?").to_string();
    let ram = find_bytes(&text, "VmRSS")?.unwrap_or(0); // kernel threads have no VmRSS
    let path = read_path(pid)?;
    let ppid = find_value(&text, "PPid")
        .and_then(|ppid| ppid.parse::<u32>().ok())
        .ok_or_else(|| invalid_data("missing ppid"))?;

    let uid = find_value(&text, "Uid")
        .and_then(|value| value.split_whitespace().nth(1))
        .and_then(|uid| uid.parse::<u32>().ok())
        .ok_or_else(|| invalid_data("invalid Uid"))?;

    let user = users.get(&uid).cloned().unwrap_or_else(|| uid.to_string());

    let Some((cpu_ticks, start_time)) = read_stat(pid)? else {
        return Ok(None);
    };

    Ok(Some(Process {
        pid,
        ppid,
        name,
        ram,
        path,
        user,
        cpu_ticks,
        start_time,
        cpu_percent: 0.0,
    }))
}

fn read_path(pid: u32) -> io::Result<String> {
    match fs::read_link(format!("/proc/{pid}/exe")) {
        Ok(path) => Ok(path.display().to_string()),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            Ok("(permission denied)".to_string())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok("-".to_string()),
        Err(error) => Err(error),
    }
}

fn read_users() -> io::Result<HashMap<u32, String>> {
    let bytes = fs::read("/etc/passwd")?;
    let text = String::from_utf8_lossy(&bytes);
    let mut users: HashMap<u32, String> = HashMap::new();

    for line in text.lines() {
        let mut field = line.split(':');
        let Some(name) = field.next() else {
            continue;
        };
        let Some(uid) = field.nth(1).and_then(|uid| uid.parse::<u32>().ok()) else {
            continue;
        };
        users.insert(uid, name.to_string());
    }
    Ok(users)
}

fn read_stat(pid: u32) -> io::Result<Option<(u64, u64)>> {
    let bytes = match fs::read(format!("/proc/{pid}/stat")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let stat = String::from_utf8_lossy(&bytes);

    let (_, rest) = stat
        .rsplit_once(')')
        .ok_or_else(|| invalid_data("missing ')' in stat"))?;

    let fields: Vec<&str> = rest.split_whitespace().collect();

    let number = |index: usize| {
        fields
            .get(index)
            .and_then(|field| field.parse::<u64>().ok())
            .ok_or_else(|| invalid_data("invalid number in stat"))
    };

    let utime = number(11)?;
    let stime = number(12)?;
    let starttime = number(19)?;

    Ok(Some((utime + stime, starttime)))
}

struct CpuTimes {
    total: u64,
    idle: u64,
}

fn read_cpu() -> io::Result<CpuTimes> {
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

fn read_memory() -> io::Result<Memory> {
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

fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 * 100.0 / whole as f64).min(100.0) as f32
}

// remembers the previous sample, because CPU usage is the difference between two samples
struct Monitor {
    previous_cpu: CpuTimes,
    previous_ticks: HashMap<(u32, u64), u64>,
    processes: Vec<Process>,
    total_cpu: f32,
    memory: Memory,
}

impl Monitor {
    fn new() -> io::Result<Self> {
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

    fn refresh(&mut self) -> io::Result<()> {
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

fn find_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(":"))
        .map(str::trim)
}

fn find_bytes(text: &str, key: &str) -> io::Result<Option<u64>> {
    match find_value(text, key) {
        Some(value) => {
            let number = value
                .split_whitespace()
                .next()
                .and_then(|number| number.parse::<u64>().ok())
                .ok_or_else(|| invalid_data(&format!("invalid {key}")))?;
            Ok(Some(number * 1024)) // convert to bytes
        }
        None => Ok(None),
    }
}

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

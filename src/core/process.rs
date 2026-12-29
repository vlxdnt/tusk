use super::parse::{find_bytes, find_value, invalid_data};
use std::{collections::HashMap, fs, io};

pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub ram: u64,
    pub path: String,
    pub user: String,
    pub cpu_ticks: u64,
    pub start_time: u64,
    pub cpu_percent: f32,
}

pub fn read_processes() -> io::Result<Vec<Process>> {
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
        Err(error) if has_exited(&error) => return Ok(None),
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

// a process that exits while we read it gives one of these two errors
fn has_exited(error: &io::Error) -> bool {
    const ESRCH: i32 = 3; // "No such process"
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(ESRCH)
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

// none if no process has this pid
pub fn read_start_time(pid: u32) -> io::Result<Option<u64>> {
    Ok(read_stat(pid)?.map(|(_, start_time)| start_time))
}

fn read_stat(pid: u32) -> io::Result<Option<(u64, u64)>> {
    let bytes = match fs::read(format!("/proc/{pid}/stat")) {
        Ok(bytes) => bytes,
        Err(error) if has_exited(&error) => return Ok(None),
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
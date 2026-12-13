use std::{collections::HashMap, fs, io};

struct Process {
    pid: u32,
    name: String,
    ram: u64,
    path: String,
    user: String,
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
    let name = find_status_value(&text, "Name").unwrap_or("?").to_string();
    let ram = match find_status_value(&text, "VmRSS") {
        Some(value) => {
            value
                .split_whitespace()
                .next()
                .and_then(|number| number.parse::<u64>().ok())
                .ok_or_else(|| invalid_data("invalid VmRSS"))?
                * 1024 // convert to bytes
        }
        None => 0, // kernel threads have no VmRSS
    };
    let path = read_path(pid)?;

    let uid = find_status_value(&text, "Uid")
        .and_then(|value| value.split_whitespace().nth(1))
        .and_then(|uid| uid.parse::<u32>().ok())
        .ok_or_else(|| invalid_data("invalid Uid"))?;

    let user = users.get(&uid).cloned().unwrap_or_else(|| uid.to_string());

    Ok(Some(Process {
        pid,
        name,
        ram,
        path,
        user,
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

fn find_status_value<'a>(status: &'a str, key: &str) -> Option<&'a str> {
    status
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(":"))
        .map(str::trim)
}

fn main() -> io::Result<()> {
    for process in read_processes()? {
        println!(
            "pid: {}\nname: {}\nram: {} bytes\npath: {}\nuser: {}\n",
            process.pid, process.name, process.ram, process.path, process.user
        );
    }

    Ok(())
}

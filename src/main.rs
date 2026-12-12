use std::{fs,io,};

struct Process {
    pid: u32,
    name: String,
}

fn read_processes() -> io::Result<Vec<Process>> {
    let mut processes = Vec::new();

    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };

        let Some(process) = read_process(pid)? else {
            continue;
        };

        processes.push(process);
    }

    Ok(processes)
}

fn read_process(pid: u32) -> io::Result<Option<Process>> {
    let bytes = match fs::read(format!("/proc/{pid}/status")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let text = String::from_utf8_lossy(&bytes);
    let name = find_status_value(&text, "Name").unwrap_or("?").to_string();

    Ok(Some(Process { pid, name }))
}

fn find_status_value<'a>(status: &'a str, key: &str) -> Option<&'a str> {
    status
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(":"))
        .map(str::trim)
}

fn main() -> io::Result<()> {
    for process in read_processes()? {
        println!("{:>7} {}", process.pid, process.name);
    }

    Ok(())
}

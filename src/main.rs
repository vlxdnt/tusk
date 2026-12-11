use std::{fs, io};

struct Process {
    pid: u32,
    name: String,
}

fn read_processes() -> io::Result<Vec<Process>> {
    let mut processes: Vec<Process> = Vec::new();

    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };

        let bytes = match fs::read(format!("/proc/{pid}/status")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let text = String::from_utf8_lossy(&bytes);

        let Some(name) = text
            .lines()
            .find_map(|line| line.strip_prefix("Name:").map(str::trim))
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "missing Name in status",
            ));
        };

        processes.push(Process {
            pid,
            name: name.to_string(),
        });
    }

    processes.sort_by_key(|process| process.pid);
    Ok(processes)
}

fn main() -> io::Result<()> {
    for process in read_processes()? {
        println!("{:>7} {}", process.pid, process.name);
    }

    Ok(())
}

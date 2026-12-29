use crate::core::{parse::invalid_data, process::read_start_time};
pub use nix::sys::signal::Signal;
use nix::{sys::signal::kill, unistd::Pid};
use std::io;

// start_time tells apart the process the user picked from a newer one with the same pid
pub fn send(pid: u32, start_time: u64, signal: Signal) -> io::Result<()> {
    // to kill(), 0 and negative numbers mean whole groups of processes
    let raw_pid = i32::try_from(pid)
        .ok()
        .filter(|&raw_pid| raw_pid > 0)
        .ok_or_else(|| invalid_data("invalid pid"))?;

    if read_start_time(pid)? != Some(start_time) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the process already exited",
        ));
    }

    kill(Pid::from_raw(raw_pid), signal)?;
    Ok(())
}

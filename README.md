# Tusk

A task manager for Linux, written in Rust with [egui](https://github.com/emilk/egui).

## Features

- Every running process with its name, PID, CPU usage, memory, user and executable path
- List view and tree view, with collapsible branches
- Sorting by any column
- Filtering by name, user or PID (the tree view keeps the parents of each match)
- Total CPU and memory usage, graphed over the last minute
- Light, dark and system themes
- Data refreshed every second
- Right-click menu to send signals to a process: End (`SIGTERM`), Force kill (`SIGKILL`), Pause (`SIGSTOP`) and Resume (`SIGCONT`), with a confirmation before the first two

## Requirements

- Linux with a graphical session (X11 or Wayland)
- Rust 1.95 or newer (edition 2024), to build from source

## Build and run

### From source

```sh
git clone https://github.com/vlxdnt/tusk.git
cd tusk
cargo run --release
```

The binary is written to `target/release/tusk`.

### From release

Download the archive from the [latest release](https://github.com/vlxdnt/tusk/releases/latest), then:

```sh
tar -xzf tusk-*-linux-x86_64.tar.gz
./tusk
```

## How the numbers are computed

| Value | Source | Meaning |
|---|---|---|
| Process CPU | `/proc/<pid>/stat` | Share of the whole machine since the previous sample. 100% means every core was busy. |
| Process memory | `VmRSS` in `/proc/<pid>/status` | Resident memory, including shared pages |
| Total CPU | `/proc/stat` | Time not spent idle or waiting for I/O |
| Total memory | `/proc/meminfo` | `MemTotal - MemAvailable` |

Adding up the memory of all processes does not give the total: shared pages are counted once per process, and kernel memory belongs to none of them.

## Project layout

```
src/
├── main.rs              window setup
├── core/
│   ├── monitor.rs       compares two samples to get CPU usage
│   ├── process.rs       per process data from /proc
│   ├── system.rs        total CPU and memory
│   └── parse.rs         helpers for "Key: value" files
└── ui/
    ├── app.rs           tabs, theme, refresh timer
    ├── process_tab.rs   process table, sorting, filtering
    ├── tree.rs          row order for the tree view
    └── performance_tab.rs  graphs
```

## Limitations

- Linux only.
- Process names are limited to 15 characters by the kernel, so long names appear cut off.
- The executable path of another user's process shows as `(permission denied)` unless Tusk runs as root. Kernel threads have no path and show `-`.

## License

[MIT](LICENSE)

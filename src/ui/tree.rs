//! Order of the rows in the tree view.

use crate::core::process::Process;
use std::collections::{HashMap, HashSet};

pub struct Row {
    /// Position in the slice of processes.
    pub index: usize,
    /// 0 for a root, 1 for its children and so on.
    pub depth: usize,
    pub has_children: bool,
}

/// Puts every parent right above its children.
/// `order` is the sorted list of indices, so siblings keep that order.
/// Only the indices in `keep` are shown, and nothing below a collapsed pid.
pub fn build(
    processes: &[Process],
    order: &[usize],
    keep: &HashSet<usize>,
    collapsed: &HashSet<u32>,
) -> Vec<Row> {
    let pids: HashSet<u32> = processes.iter().map(|process| process.pid).collect();
    let mut children: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();

    for &index in order.iter().filter(|index| keep.contains(index)) {
        let parent = processes[index].ppid;
        // ppid 0, or a parent that exited while we were reading
        if pids.contains(&parent) {
            children.entry(parent).or_default().push(index);
        } else {
            roots.push(index);
        }
    }

    let mut rows = Vec::new();
    for root in roots {
        push_subtree(processes, root, 0, &children, collapsed, &mut rows);
    }
    rows
}

fn push_subtree(
    processes: &[Process],
    index: usize,
    depth: usize,
    children: &HashMap<u32, Vec<usize>>,
    collapsed: &HashSet<u32>,
    rows: &mut Vec<Row>,
) {
    let pid = processes[index].pid;
    let below = children.get(&pid);
    rows.push(Row {
        index,
        depth,
        has_children: below.is_some(),
    });

    if collapsed.contains(&pid) {
        return;
    }
    for &child in below.into_iter().flatten() {
        push_subtree(processes, child, depth + 1, children, collapsed, rows);
    }
}

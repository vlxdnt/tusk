use crate::{
    core::process::Process,
    ui::actions::Actions,
    ui::app::format_bytes,
    ui::tree::{self, Row},
};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 16.0;

#[derive(Clone, Copy, PartialEq)]
enum View {
    List,
    Tree,
}

#[derive(Clone, Copy, PartialEq)]
enum SortKey {
    Name,
    Pid,
    Cpu,
    Memory,
    User,
    Path,
}

const HEADERS: [(SortKey, &str); 6] = [
    (SortKey::Name, "Name"),
    (SortKey::Pid, "PID"),
    (SortKey::Cpu, "CPU"),
    (SortKey::Memory, "Memory"),
    (SortKey::User, "User"),
    (SortKey::Path, "Path"),
];

pub struct ProcessTab {
    view: View,
    sort: SortKey,
    ascending: bool,
    filter: String,
    // pids whose children are hidden in the tree view
    collapsed: HashSet<u32>,
    // the selected process and the signals sent to it
    actions: Actions,
}

impl Default for ProcessTab {
    fn default() -> Self {
        Self {
            view: View::List,
            sort: SortKey::Cpu,
            ascending: false,
            filter: String::new(),
            collapsed: HashSet::new(),
            actions: Actions::default(),
        }
    }
}

impl ProcessTab {
    pub fn show(&mut self, ui: &mut egui::Ui, processes: &[Process]) {
        self.show_toolbar(ui, processes);
        self.actions.show(ui, processes);
        ui.add_space(4.0);
        self.show_table(ui, processes);
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui, processes: &[Process]) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.view, View::List, "List");
            ui.selectable_value(&mut self.view, View::Tree, "Tree");
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter by name, user or pid")
                    .desired_width(240.0),
            );
            ui.label(format!("{} processes", processes.len()));
        });
    }

    // the rows to draw, in order
    fn rows(&self, processes: &[Process]) -> Vec<Row> {
        let mut order: Vec<usize> = (0..processes.len()).collect();
        order.sort_by(|&a, &b| self.compare(&processes[a], &processes[b]));

        let filter = self.filter.to_lowercase();
        let matches = order.iter().copied().filter(|&index| {
            let process = &processes[index];
            filter.is_empty()
                || process.name.to_lowercase().contains(&filter)
                || process.user.to_lowercase().contains(&filter)
                || process.pid.to_string().contains(&filter)
        });

        match self.view {
            View::List => matches
                .map(|index| Row {
                    index,
                    depth: 0,
                    has_children: false,
                })
                .collect(),
            View::Tree => {
                let keep = with_ancestors(processes, matches);
                // while filtering, open everything so the matches are visible
                let none = HashSet::new();
                let collapsed = if filter.is_empty() {
                    &self.collapsed
                } else {
                    &none
                };
                tree::build(processes, &order, &keep, collapsed)
            }
        }
    }

    fn compare(&self, a: &Process, b: &Process) -> Ordering {
        let ordering = match self.sort {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Pid => a.pid.cmp(&b.pid),
            SortKey::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            SortKey::Memory => a.ram.cmp(&b.ram),
            SortKey::User => a.user.cmp(&b.user),
            SortKey::Path => a.path.cmp(&b.path),
        };
        let ordering = if self.ascending {
            ordering
        } else {
            ordering.reverse()
        };
        // equal values stay in pid order, so idle rows do not jump around
        ordering.then(a.pid.cmp(&b.pid))
    }

    fn header_clicked(&mut self, key: SortKey) {
        if self.sort == key {
            self.ascending = !self.ascending;
        } else {
            self.sort = key;
            // numbers are more useful biggest first, text from A to Z
            self.ascending = !matches!(key, SortKey::Cpu | SortKey::Memory);
        }
    }

    fn show_table(&mut self, ui: &mut egui::Ui, processes: &[Process]) {
        let rows = self.rows(processes);
        // the table only reads `self` while drawing, so clicks are applied after
        let mut clicked_header = None;
        let mut toggled = None;

        // otherwise clicking on text starts selecting it instead of the row
        ui.style_mut().interaction.selectable_labels = false;

        TableBuilder::new(ui)
            .striped(true)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(260.0).at_least(120.0).clip(true))
            .column(Column::exact(70.0))
            .column(Column::exact(70.0))
            .column(Column::exact(100.0))
            .column(Column::initial(110.0).clip(true))
            .column(Column::remainder().clip(true))
            .header(ROW_HEIGHT + 4.0, |mut header| {
                for (key, title) in HEADERS {
                    header.col(|ui| {
                        let active = self.sort == key;
                        if ui.selectable_label(active, title).clicked() {
                            clicked_header = Some(key);
                        }
                        if active {
                            sort_arrow(ui, self.ascending);
                        }
                    });
                }
            })
            .body(|body| {
                // `rows` only draws the rows that are on screen
                body.rows(ROW_HEIGHT, rows.len(), |mut table_row| {
                    let row = &rows[table_row.index()];
                    let process = &processes[row.index];
                    table_row.set_selected(self.actions.is_selected(process));

                    table_row.col(|ui| {
                        if self.view == View::Tree {
                            ui.add_space(row.depth as f32 * INDENT);
                            if row.has_children {
                                // a filtered tree is always fully open
                                let filtering = !self.filter.is_empty();
                                let open = filtering || !self.collapsed.contains(&process.pid);
                                let size = egui::vec2(INDENT, INDENT);
                                let (_, response) =
                                    ui.allocate_exact_size(size, egui::Sense::click());
                                // the same triangle egui uses for its collapsing sections
                                egui::collapsing_header::paint_default_icon(
                                    ui,
                                    if open { 1.0 } else { 0.0 },
                                    &response,
                                );
                                if response.clicked() && !filtering {
                                    toggled = Some(process.pid);
                                }
                            } else {
                                // keeps names aligned with their siblings
                                ui.add_space(INDENT + ui.spacing().item_spacing.x);
                            }
                        }
                        ui.label(&process.name);
                    });
                    table_row.col(|ui| number(ui, process.pid.to_string()));
                    table_row.col(|ui| number(ui, format!("{:.1}%", process.cpu_percent)));
                    table_row.col(|ui| number(ui, format_bytes(process.ram)));
                    table_row.col(|ui| {
                        ui.label(&process.user);
                    });
                    table_row.col(|ui| {
                        // a long path is cut off, hovering shows all of it
                        ui.label(&process.path).on_hover_text(&process.path);
                    });

                    self.actions
                        .handle_row(&table_row.response(), process, processes);
                });
            });

        if let Some(key) = clicked_header {
            self.header_clicked(key);
            ui.ctx().request_repaint();
        }
        // `remove` returns false if the pid was not collapsed yet
        if let Some(pid) = toggled {
            if !self.collapsed.remove(&pid) {
                self.collapsed.insert(pid);
            }
            ui.ctx().request_repaint();
        }
    }
}

// a smol triangle
fn sort_arrow(ui: &mut egui::Ui, ascending: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 6.0), egui::Sense::hover());
    let points = if ascending {
        vec![rect.left_bottom(), rect.center_top(), rect.right_bottom()]
    } else {
        vec![rect.left_top(), rect.right_top(), rect.center_bottom()]
    };
    let color = ui.visuals().text_color();
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
}

// right aligned, so that digits line up
fn number(ui: &mut egui::Ui, text: String) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.monospace(text);
    });
}

// the matching processes plus their parents up to the root,
// otherwise a match in the tree would have nothing to hang from
fn with_ancestors(processes: &[Process], matches: impl Iterator<Item = usize>) -> HashSet<usize> {
    let by_pid: HashMap<u32, usize> = processes
        .iter()
        .enumerate()
        .map(|(index, process)| (process.pid, index))
        .collect();
    let mut keep = HashSet::new();

    for index in matches {
        let mut current = Some(index);
        // `insert` returns false once we reach a branch that is already kept
        while let Some(index) = current
            && keep.insert(index)
        {
            current = by_pid.get(&processes[index].ppid).copied();
        }
    }
    keep
}
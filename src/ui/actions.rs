use crate::core::{
    process::Process,
    signal::{self, Signal},
};
use eframe::egui;

// the pid alone is not enough, because pids get reused
#[derive(Clone, Copy, PartialEq)]
struct Target {
    pid: u32,
    start_time: u64,
}

impl Target {
    fn of(process: &Process) -> Self {
        Self {
            pid: process.pid,
            start_time: process.start_time,
        }
    }
}

// a destructive signal waiting for the user to confirm it
struct Pending {
    target: Target,
    name: String,
    signal: Signal,
}

#[derive(Default)]
pub struct Actions {
    selected: Option<Target>,
    pending: Option<Pending>,
    // what happened to the last signal
    outcome: Option<Result<String, String>>,
}

impl Actions {
    pub fn is_selected(&self, process: &Process) -> bool {
        self.selected == Some(Target::of(process))
    }

    // left click selects, right click selects and opens the menu
    pub fn handle_row(
        &mut self,
        response: &egui::Response,
        process: &Process,
        processes: &[Process],
    ) {
        if response.clicked() || response.secondary_clicked() {
            self.selected = Some(Target::of(process));
            self.outcome = None;
        }
        response.context_menu(|ui| self.show_menu(ui, processes));
    }

    // the status line above the table, and the dialog if one is open
    pub fn show(&mut self, ui: &mut egui::Ui, processes: &[Process]) {
        if !processes.iter().any(|process| self.is_selected(process)) {
            // it exited
            self.selected = None;
        }
        match &self.outcome {
            Some(Ok(message)) => ui.label(message),
            Some(Err(message)) => ui.colored_label(ui.visuals().error_fg_color, message),
            None => ui.weak("Right-click a process to end, pause or resume it"),
        };
        self.show_confirmation(ui);
    }

    // acts on the selected process, not on the row under the menu:
    // the table re-sorts while the menu is open
    fn show_menu(&mut self, ui: &mut egui::Ui, processes: &[Process]) {
        let Some(process) = processes.iter().find(|process| self.is_selected(process)) else {
            ui.close();
            return;
        };
        let mut clicked = None;

        ui.strong(format!("{} ({})", process.name, process.pid));
        ui.separator();
        if ui
            .button("End")
            .on_hover_text("SIGTERM: asks it to quit")
            .clicked()
        {
            clicked = Some(Signal::SIGTERM);
        }
        let force = ui
            .button("Force kill")
            .on_hover_text("SIGKILL: stops it at once");
        if force.clicked() {
            clicked = Some(Signal::SIGKILL);
        }
        ui.separator();
        // Tusk could not resume itself after pausing itself
        let is_tusk = process.pid == std::process::id();
        let pause = ui
            .add_enabled(!is_tusk, egui::Button::new("Pause"))
            .on_hover_text("SIGSTOP: freezes it until resumed");
        if pause.clicked() {
            clicked = Some(Signal::SIGSTOP);
        }
        if ui.button("Resume").on_hover_text("SIGCONT").clicked() {
            clicked = Some(Signal::SIGCONT);
        }

        if let Some(signal) = clicked {
            self.request(signal, process);
        }
    }

    // asks for confirmation first if the signal ends the process
    fn request(&mut self, signal: Signal, process: &Process) {
        let target = Target::of(process);
        if matches!(signal, Signal::SIGTERM | Signal::SIGKILL) {
            self.pending = Some(Pending {
                target,
                name: process.name.clone(),
                signal,
            });
        } else {
            self.send(target, &process.name, signal);
        }
    }

    fn show_confirmation(&mut self, ui: &egui::Ui) {
        let Some(pending) = &self.pending else {
            return;
        };
        let (title, warning) = if pending.signal == Signal::SIGKILL {
            ("Force kill", "It gets no chance to save its work.")
        } else {
            ("End", "Unsaved work may be lost.")
        };
        let mut confirmed = false;
        let mut cancelled = false;

        let modal = egui::Modal::new(egui::Id::unique("confirm_signal")).show(ui.ctx(), |ui| {
            ui.set_max_width(320.0);
            ui.heading(format!("{title} {}?", pending.name));
            ui.label(format!("PID {}. {warning}", pending.target.pid));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                confirmed = ui.button(title).clicked();
                cancelled = ui.button("Cancel").clicked();
            });
        });

        if confirmed {
            if let Some(pending) = self.pending.take() {
                self.send(pending.target, &pending.name, pending.signal);
            }
        } else if cancelled || modal.should_close() {
            // should_close: Escape or a click outside the dialog
            self.pending = None;
        }
    }

    fn send(&mut self, target: Target, name: &str, signal: Signal) {
        let who = format!("{name} ({})", target.pid);
        self.outcome = Some(match signal::send(target.pid, target.start_time, signal) {
            Ok(()) => Ok(format!("Sent {signal} to {who}")),
            Err(error) => Err(format!("Could not signal {who}: {error}")),
        });
    }
}
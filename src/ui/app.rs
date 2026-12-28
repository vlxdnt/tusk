use crate::{
    core::monitor::Monitor,
    ui::performance_tab::{self, History},
    ui::process_tab::ProcessTab,
};
use eframe::egui;
use std::time::{Duration, Instant};

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(79, 110, 247);

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Processes,
    Performance,
}

pub struct App {
    monitor: Monitor,
    history: History,
    process_tab: ProcessTab,
    tab: Tab,
    last_refresh: Instant,
    error: Option<String>,
}

impl App {
    pub fn new(ctx: &egui::Context, monitor: Monitor) -> Self {
        apply_style(ctx);
        Self {
            monitor,
            history: History::default(),
            process_tab: ProcessTab::default(),
            tab: Tab::Processes,
            last_refresh: Instant::now(),
            error: None,
        }
    }

    fn refresh(&mut self) {
        // there is no caller to return an error to while the window is open,
        // so show it and keep the last good sample on screen
        match self.monitor.refresh() {
            Ok(()) => {
                self.history.push(&self.monitor);
                self.error = None;
            }
            Err(error) => self.error = Some(format!("Refresh failed: {error}")),
        }
        self.last_refresh = Instant::now();
    }

    fn show_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Processes, "Processes");
            ui.selectable_value(&mut self.tab, Tab::Performance, "Performance");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // right to left, so the first one added is the rightmost
                let mut theme = ui.ctx().options(|options| options.theme_preference);
                ui.selectable_value(&mut theme, egui::ThemePreference::System, "System");
                ui.selectable_value(&mut theme, egui::ThemePreference::Dark, "Dark");
                ui.selectable_value(&mut theme, egui::ThemePreference::Light, "Light");
                ui.ctx().set_theme(theme);
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
        // wake up for the next sample even if the user does not touch the window
        ctx.request_repaint_after(REFRESH_INTERVAL.saturating_sub(self.last_refresh.elapsed()));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(4.0);
            self.show_header(ui);
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(error) = &self.error {
                ui.colored_label(egui::Color32::RED, error);
            }
            match self.tab {
                Tab::Processes => self.process_tab.show(ui, &self.monitor.processes),
                Tab::Performance => performance_tab::show(ui, &self.monitor, &self.history),
            }
        });
    }
}

fn apply_style(ctx: &egui::Context) {
    ctx.set_zoom_factor(1.1);
    // applies to both the light and the dark theme
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke.color = egui::Color32::WHITE;
        for widget in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = egui::CornerRadius::same(6);
        }
    });
}

pub fn format_bytes(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    let mib = bytes as f64 / MIB;
    if mib >= 1024.0 {
        format!("{:.1} GiB", mib / 1024.0)
    } else {
        format!("{mib:.1} MiB")
    }
}

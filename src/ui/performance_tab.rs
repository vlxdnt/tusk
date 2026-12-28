use crate::{
    core::monitor::Monitor,
    ui::app::{ACCENT, format_bytes},
};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use std::collections::VecDeque;

// one sample per second, so the graphs cover the last minute
const SAMPLES: usize = 60;
const MEMORY_COLOR: egui::Color32 = egui::Color32::from_rgb(34, 170, 130);

// past values in percent, oldest first
#[derive(Default)]
pub struct History {
    cpu: VecDeque<f64>,
    memory: VecDeque<f64>,
}

impl History {
    pub fn push(&mut self, monitor: &Monitor) {
        let memory = &monitor.memory;
        let memory_percent = memory.used as f64 * 100.0 / memory.total.max(1) as f64;

        push_sample(&mut self.cpu, f64::from(monitor.total_cpu));
        push_sample(&mut self.memory, memory_percent);
    }
}

fn push_sample(samples: &mut VecDeque<f64>, value: f64) {
    if samples.len() == SAMPLES {
        samples.pop_front();
    }
    samples.push_back(value);
}

pub fn show(ui: &mut egui::Ui, monitor: &Monitor, history: &History) {
    // two graphs share the height, minus their titles
    let height = (ui.available_height() / 2.0 - 40.0).max(100.0);

    let cpu = format!("{:.1}%", monitor.total_cpu);
    graph(ui, "CPU", &cpu, &history.cpu, ACCENT, height);

    ui.add_space(8.0);

    let memory = format!(
        "{} of {}",
        format_bytes(monitor.memory.used),
        format_bytes(monitor.memory.total)
    );
    graph(ui, "Memory", &memory, &history.memory, MEMORY_COLOR, height);
}

fn graph(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    samples: &VecDeque<f64>,
    color: egui::Color32,
    height: f32,
) {
    ui.horizontal(|ui| {
        ui.heading(title);
        ui.label(value);
    });

    // x is the age in seconds: the newest sample is at 0, older ones are negative
    let points: PlotPoints = samples
        .iter()
        .rev()
        .enumerate()
        .map(|(age, &percent)| [-(age as f64), percent])
        .collect();

    Plot::new(title)
        .height(height)
        .include_x(-((SAMPLES - 1) as f64))
        .include_x(0.0)
        .include_y(0.0)
        .include_y(100.0)
        .y_axis_formatter(|mark, _| format!("{:.0}%", mark.value))
        .x_axis_formatter(|mark, _| format!("{:.0}s", mark.value.abs()))
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .show_x(false)
        .show(ui, |plot| {
            plot.line(
                Line::new(title, points)
                    .color(color)
                    .width(2.0)
                    .fill(0.0)
                    .fill_alpha(0.2),
            );
        });
}

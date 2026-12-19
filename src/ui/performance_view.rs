use nannou::prelude::egui::{self, RichText};
use nannou::prelude::*;

const HISTORY_SECS: f32 = 1.0;

pub struct PerfStats {
    frame_history: egui::util::History<f32>,
    bevy_fps: f64,
}

impl Default for PerfStats {
    fn default() -> Self {
        Self::new()
    }
}

impl PerfStats {
    pub fn new() -> Self {
        Self {
            frame_history: egui::util::History::new(0..usize::MAX, HISTORY_SECS),
            bevy_fps: 0.0,
        }
    }

    pub fn on_new_frame(&mut self, app: &App, now_secs: f64, delta_secs: f32) {
        self.frame_history.add(now_secs, delta_secs);
        self.bevy_fps = app.fps();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let fps = if self.bevy_fps > 0.1 {
            self.bevy_fps as f32
        } else {
            self.current_fps()
        };
        let frame_ms = match self.frame_history.average() {
            Some(dt) => dt * 1000.0,
            None if fps > 0.0 => 1000.0 / fps,
            _ => 0.0,
        };

        ui.label(RichText::new(format!("FPS {:.0} Frametime {:.0}ms", fps, frame_ms)).monospace());
    }

    fn current_fps(&self) -> f32 {
        match self.frame_history.mean_time_interval() {
            Some(dt) if dt > 0.0 => 1.0 / dt,
            _ => 0.0,
        }
    }
}

use nannou::prelude::egui::{self, RichText};
use nannou::prelude::*;

const HISTORY_SECS: f32 = 1.0;

pub struct PerfStats {
    frame_history: egui::util::History<f32>,
    bevy_fps: f64,
    elapsed_frames: u64,
    msaa_samples: u32,
    scale_factor: f32,
    physical_size: UVec2,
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
            elapsed_frames: 0,
            msaa_samples: 4,
            scale_factor: 1.0,
            physical_size: UVec2::ZERO,
        }
    }

    pub fn on_new_frame(&mut self, app: &App, window: Entity, now_secs: f64, delta_secs: f32) {
        self.frame_history.add(now_secs, delta_secs);
        self.bevy_fps = app.fps();
        self.elapsed_frames = app.elapsed_frames();
        let win = app.window(window);
        self.msaa_samples = win.msaa_samples();
        self.scale_factor = win.scale_factor();
        self.physical_size = win.size_pixels();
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

        let label = ui.label(
            RichText::new(format!(
                "FPS {:.1} ({:.2}ms) | {}x MSAA",
                fps, frame_ms, self.msaa_samples
            ))
            .monospace(),
        );
        label.on_hover_text(format!(
            "Bevy Diagnostics FPS: {:.1}\nElapsed Frames: {}\nPhysical Resolution: {}×{} ({:.1}x HiDPI)",
            self.bevy_fps,
            self.elapsed_frames,
            self.physical_size.x,
            self.physical_size.y,
            self.scale_factor
        ));
    }

    fn current_fps(&self) -> f32 {
        match self.frame_history.mean_time_interval() {
            Some(dt) if dt > 0.0 => 1.0 / dt,
            _ => 0.0,
        }
    }
}

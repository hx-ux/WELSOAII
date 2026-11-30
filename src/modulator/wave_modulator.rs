use egui_plot::{Line, Plot, PlotPoints, Points};
use nannou::prelude::egui;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

use crate::modulator::Modulator;
use crate::modulator::polarity::Polarity;
use crate::parameters::ConstantParam;
use crate::ui::icons::lfo_wave_icon;
use crate::ui::style_definitions::custom_colors;

const BEAT_RATES: &[(&str, f32)] = &[
    ("1/8", 0.125),
    ("1/4", 0.25),
    ("1/2", 0.5),
    ("1", 1.0),
    ("2", 2.0),
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, Display, EnumIter)]
pub enum LfoWave {
    #[default]
    Sine,
    /// Pyramid is like triangle
    #[strum(to_string = "Pyramid")]
    Pyramid,
    #[strum(to_string = "Square")]
    Square,
    #[strum(to_string = "Ramp Up")]
    RampUp,
    #[strum(to_string = "Ramp Down")]
    RampDown,
}

#[derive(Serialize, Deserialize)]
pub struct WaveModulator {
    /// ±1.0 equals ±100% around the base value.
    pub amount: ConstantParam<f32>,
    pub amount_type: Polarity,
    pub wave: LfoWave,
    pub freq_mul: f32,
    pub skew: ConstantParam<f32>,
    pub enabled: bool,
    // must be unique, used as an identifier
    pub index: usize,
}

impl WaveModulator {
    pub fn new(index: usize) -> Self {
        Self {
            amount: ConstantParam::new(0.25, 0.0, 1.0, "amount.", "amount"),
            amount_type: Polarity::Plus,
            wave: LfoWave::default(),
            freq_mul: 1.0,
            skew: ConstantParam::new(0.0, -2.0, 2.0, "Skew", "skew"),
            enabled: true,
            index,
        }
    }

    #[allow(dead_code)]
    pub fn set_speed_hz(&mut self, hz: f32, bpm: f32) {
        self.freq_mul = hz * 60.0 / bpm;
    }

    #[allow(dead_code)]
    pub fn speed_hz(&self, bpm: f32) -> f32 {
        self.freq_mul * bpm / 60.0
    }

    /// Bipolar -1..=1 waveform value at a (continuous) cycle position.
    fn shaped(&self, cycles: f32) -> f32 {
        let p = cycles.rem_euclid(1.0);

        // Skew = phase distortion: warps 0..1 progress before shaping.
        // skew > 0 stretches the rising side, < 0 the falling side.
        let e = (2.0f32).powf(self.skew.value.clamp(-2.0, 2.0));
        let ps = p.powf(e);

        match self.wave {
            LfoWave::Sine => (std::f32::consts::TAU * ps).sin(),
            LfoWave::Pyramid => 1.0 - (2.0 * ps - 1.0).abs(),
            // skew acts as PWM width for square
            LfoWave::Square => {
                if ps < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWave::RampUp => 2.0 * ps - 1.0,
            LfoWave::RampDown => 1.0 - 2.0 * ps,
        }
    }

    fn shaped_mapped(&self, cycles: f32) -> f32 {
        let v = self.shaped(cycles);
        match self.amount_type {
            Polarity::Plus => (v + 1.0) * 0.5,
            Polarity::Minus => (v - 1.0) * 0.5,
            Polarity::PlusMinus => v,
        }
    }

    /// Normalize value for preview
    fn preview(&self, cycles: f32) -> f32 {
        1.0 + self.amount.value * self.shaped_mapped(cycles)
    }
}

impl Modulator for WaveModulator {
    fn ui(&mut self, ui: &mut egui::Ui, current_beat: f32) {
        let base_cycles = current_beat * self.freq_mul;

        ui.vertical(|ui| {
            egui::ComboBox::from_id_salt(format!("Wave {}", self.index))
                .selected_text(format!("{} {}", lfo_wave_icon(self.wave), self.wave))
                .show_ui(ui, |ui| {
                    for w in LfoWave::iter() {
                        ui.selectable_value(
                            &mut self.wave,
                            w,
                            format!("{} {}", lfo_wave_icon(w), w),
                        );
                    }
                });

            const N: usize = 128;

            let accent = custom_colors::ACCENT;

            let samples: Vec<[f64; 2]> = (0..=N)
                .map(|i| {
                    let t = i as f32 / N as f32;
                    [t as f64, self.preview(base_cycles + t) as f64]
                })
                .collect();

            // Floating line
            let line = Line::new("wave", PlotPoints::from(samples))
                .width(1.5_f32)
                .color(accent);

            // Point
            let handle = {
                let peak_t = 0.5f32.powf(1.0 / (2.0f32).powf(self.skew.value));
                Points::new(
                    "peak",
                    PlotPoints::from(vec![[
                        peak_t as f64,
                        self.preview(base_cycles + peak_t) as f64,
                    ]]),
                )
                .radius(4.0_f32)
                .color(accent)
            };

            Plot::new(ui.id().with(format!("preview {}", self.index)))
                .view_aspect(6.0)
                .height(20.0)
                .width(200.0)
                .show_background(false)
                .show_grid([false; 2])
                .show_axes([false; 2])
                .allow_drag(false)
                .allow_zoom(false)
                .allow_boxed_zoom(false)
                .allow_scroll(false)
                .allow_double_click_reset(false)
                .include_x(0.0)
                .include_x(1.0)
                .include_y(0.0)
                .include_y(2.0)
                .show(ui, |plot_ui| {
                    plot_ui.line(line);
                    plot_ui.points(handle);
                });

            let current_rate_label = BEAT_RATES
                .iter()
                .find(|(_, val)| (*val - self.freq_mul).abs() < f32::EPSILON)
                .map(|(label, _)| *label)
                .unwrap_or("1");

            ui.horizontal(|ui| {
                ui.label("Rate (x beat)");
                egui::ComboBox::from_id_salt(format!("Rate {}", self.index))
                    .selected_text(current_rate_label)
                    .show_ui(ui, |ui| {
                        for &(label, val) in BEAT_RATES {
                            ui.selectable_value(&mut self.freq_mul, val, label);
                        }
                    });
            });

            self.amount.slider_ui(ui);

            ui.horizontal(|ui| {
                for options in Polarity::iter() {
                    ui.radio_value(&mut self.amount_type, options, options.to_string());
                }
            });

            self.skew.slider_ui(ui);
        });
    }

    fn modulated_value(&self, beat_pos: f32, amount: f32) -> f32 {
        if !self.enabled {
            return 0.0;
        }

        let cycles = beat_pos * self.freq_mul;
        let mapped_result = self.shaped_mapped(cycles);
        mapped_result * self.amount.value * amount
    }
}

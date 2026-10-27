use crate::{
    animator::{AnimatedObject, AnimatorSettings, ObjectShape, animation_type::AnimationType},
    color::ColorParam,
    modulator::Modulator,
    parameters::{ConstantParam, ModulatedParam},
    preset::PresetState,
    timecode::TimeCode,
};

use anyhow::Ok;
use nannou::prelude::*;
use nannou_egui::egui;
use serde::{Deserialize, Serialize};

fn default_rect() -> Rect {
    Rect::from_w_h(800.0, 600.0)
}

#[derive(Serialize, Deserialize)]
pub struct BouncingBallSettings {
    pub ball_count: ConstantParam<u32>,
    pub speed: ModulatedParam,
    pub radius: ModulatedParam,
    ball_vel_range_x: ConstantParam<f32>,
    ball_vel_range_y: ConstantParam<f32>,
    #[serde(skip)]
    #[serde(default = "default_rect")]
    dimension: Rect,
    color: ColorParam,
    #[serde(skip)]
    animator: Vec<BouncingBallAnimator>,
    #[serde(skip)]
    visible: bool,
    #[serde(skip)]
    preset: PresetState,
}

impl BouncingBallSettings {
    pub fn new(win_rect: &Rect) -> Self {
        let mut instance = Self {
            ball_count: ConstantParam::new(20, 1, 400, "Ball Count", "ball_count"),
            speed: ModulatedParam::new(5.0, 1.0, 20.0, "Speed", "bounce_speed"),
            dimension: *win_rect,
            radius: ModulatedParam::new(10.0, 4.0, 40.0, "Radius", "bounce_radius"),
            ball_vel_range_x: ConstantParam::new(10.0, 1.0, 200.0, "Range X", "range_x"),
            ball_vel_range_y: ConstantParam::new(15.0, 1.0, 200.0, "Range Y", "range_y"),
            color: ColorParam::default(),
            animator: Vec::new(),
            visible: true,
            preset: PresetState::default(),
        };
        let _ = instance.load_preset_list();

        instance
    }
}

impl AnimatorSettings for BouncingBallSettings {
    fn control_ui(&mut self, ui: &mut egui::Ui, mods: &[Box<dyn Modulator>]) {
        if self.ball_count.slider_ui(ui) {
            self.hot_update();
        }
        if self.radius.slider_ui(ui, mods) {
            self.hot_update();
        }
        if self.speed.slider_ui(ui, mods) {
            self.hot_update();
        }

        if ui.horizontal(|ui| self.ball_vel_range_x.drag_ui(ui)).inner {
            self.init();
        }

        if ui.horizontal(|ui| self.ball_vel_range_y.drag_ui(ui)).inner {
            self.init();
        }

        if self.color.ui(ui, mods) {
            self.hot_update();
        }
    }

    fn animation_type(&self) -> AnimationType {
        AnimationType::BouncingBalls
    }

    fn init(&mut self) {
        self.animator.clear();

        for index in 0..self.ball_count.value as usize {
            self.animator
                .push(BouncingBallAnimator::from_settings(self, index));
        }
    }

    fn set_dimension(&mut self, window_rect: &Rect) {
        self.dimension = *window_rect;
    }

    fn hot_update(&mut self) {
        let current_count = self.animator.len();
        let target_count = self.ball_count.value as usize;

        if target_count > current_count {
            for index in current_count..target_count {
                self.animator
                    .push(BouncingBallAnimator::from_settings(self, index));
            }
        } else if target_count < current_count {
            self.animator.truncate(target_count);
        }

        let speed = self.speed.value();
        let radius = self.radius.value();
        for ball in self.animator.iter_mut() {
            ball.speed = speed;
            ball.radius = radius;
            ball.color = self.color.value_mapped(ball.index);
            ball.visible = self.visible;
        }
    }

    fn draw(&self, draw: &Draw) {
        for g in self.animator.iter() {
            g.draw(draw);
        }
    }

    fn update(&mut self, win_rect: &Rect, timecode: &TimeCode) {
        for g in self.animator.iter_mut() {
            g.update(win_rect, timecode);
        }
    }

    fn get_objects(&self) -> Vec<&dyn AnimatedObject> {
        self.animator
            .iter()
            .map(|b| b as &dyn AnimatedObject)
            .collect()
    }

    fn get_objects_mut(&mut self) -> Vec<&mut dyn AnimatedObject> {
        self.animator
            .iter_mut()
            .map(|b| b as &mut dyn AnimatedObject)
            .collect()
    }

    fn modulated_params_mut(&mut self) -> Vec<&mut ModulatedParam> {
        let mut params = vec![&mut self.speed, &mut self.radius];
        params.extend(self.color.modulated_params_mut());
        params
    }

    fn set_visibility(&mut self, state: bool) {
        self.visible = state;
        self.hot_update();
    }

    fn get_visibility(&self) -> bool {
        self.visible
    }

    fn preset_state(&self) -> &PresetState {
        &self.preset
    }
    fn preset_state_mut(&mut self) -> &mut PresetState {
        &mut self.preset
    }
    fn to_json(&self) -> anyhow::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
    fn apply_json(&mut self, json: &str) -> anyhow::Result<()> {
        let dimension = self.dimension;
        let preset = std::mem::take(&mut self.preset);

        *self = serde_json::from_str(json)?;

        self.dimension = dimension;
        self.preset = preset;
        self.init();
        Ok(())
    }
}

pub struct BouncingBallAnimator {
    pub speed: f32,
    pub position: Vec2,
    pub velocity: Vec2,
    pub radius: f32,
    pub color: Rgba8,
    pub index: usize,
    visible: bool,
}

impl BouncingBallAnimator {
    fn randomize_ball_spread(h: f32, w: f32) -> Vec2 {
        let vx = random_range(-h, h);
        let vy = random_range(-w, w);
        vec2(vx, vy)
    }

    fn randomize_ball_position(win: &Rect, r: f32) -> Vec2 {
        vec2(
            random_range(win.left() + r, win.right() - r),
            random_range(win.bottom() + r, win.top() - r),
        )
    }

    pub fn from_settings(settings: &BouncingBallSettings, index: usize) -> Self {
        let radius = settings.radius.value();
        BouncingBallAnimator {
            position: Self::randomize_ball_position(&settings.dimension, radius),
            velocity: Self::randomize_ball_spread(
                settings.ball_vel_range_x.value,
                settings.ball_vel_range_y.value,
            ),
            radius,
            color: settings.color.value_mapped(index),
            speed: settings.speed.value(),
            index,
            visible: settings.visible,
        }
    }
}

impl AnimatedObject for BouncingBallAnimator {
    fn update(&mut self, win_rect: &Rect, timecode: &TimeCode) {
        self.position += self.velocity * timecode.get_delta_time() * self.speed;

        let min_x = win_rect.left() + self.radius;
        let max_x = win_rect.right() - self.radius;
        let min_y = win_rect.bottom() + self.radius;
        let max_y = win_rect.top() - self.radius;

        if self.position.x < min_x {
            self.position.x = min_x;
            self.velocity.x = self.velocity.x.abs();
        } else if self.position.x > max_x {
            self.position.x = max_x;
            self.velocity.x = -self.velocity.x.abs();
        }

        if self.position.y < min_y {
            self.position.y = min_y;
            self.velocity.y = self.velocity.y.abs();
        } else if self.position.y > max_y {
            self.position.y = max_y;
            self.velocity.y = -self.velocity.y.abs();
        }
    }

    fn draw(&self, draw: &Draw) {
        if self.visible {
            draw.ellipse()
                .xy(self.position)
                .radius(self.radius)
                .color(self.color);
        }
    }

    fn shape(&self) -> ObjectShape {
        ObjectShape::Circle(self.position, self.radius)
    }

    fn color(&self) -> Rgba8 {
        self.color
    }
}

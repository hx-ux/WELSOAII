use crate::{animator::ObjectShape, parameters::ConstantParam, ui::icons::ICON_REFRESH};
use nannou::prelude::egui;
use nannou::prelude::*;
use serde::{Deserialize, Serialize};

/// Per-layer 2D canvas transform parameters (`Transform` X/Y, `Scale`, `Rotate`).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct PositionParam {
    pub translate_x: ConstantParam<f32>,
    pub translate_y: ConstantParam<f32>,
    pub scale: ConstantParam<f32>,
    pub rotate: ConstantParam<f32>,
}

impl Default for PositionParam {
    fn default() -> Self {
        Self::new()
    }
}

impl PositionParam {
    pub const MIN_TRANSLATE: f32 = -2000.0;
    pub const MAX_TRANSLATE: f32 = 2000.0;
    pub const DEFAULT_SCALE: f32 = 100.0;
    pub const MIN_SCALE: f32 = 0.0;
    pub const MAX_SCALE: f32 = 500.0;
    pub const MIN_ROTATE: f32 = 0.0;
    pub const MAX_ROTATE: f32 = 360.0;

    pub fn new() -> Self {
        Self {
            translate_x: ConstantParam::new(
                0.0,
                Self::MIN_TRANSLATE,
                Self::MAX_TRANSLATE,
                "X",
                "pos_x",
            )
            .steps(1.0),
            translate_y: ConstantParam::new(
                0.0,
                Self::MIN_TRANSLATE,
                Self::MAX_TRANSLATE,
                "Y",
                "pos_y",
            )
            .steps(1.0),
            scale: ConstantParam::new(
                Self::DEFAULT_SCALE,
                Self::MIN_SCALE,
                Self::MAX_SCALE,
                "Scale",
                "pos_scale",
            )
            .steps(1.0),
            rotate: ConstantParam::new(
                0.0,
                Self::MIN_ROTATE,
                Self::MAX_ROTATE,
                "Rotate",
                "pos_rotate",
            )
            .steps(1.0),
        }
    }

    pub fn offset(&self) -> Vec2 {
        vec2(self.translate_x.value, self.translate_y.value)
    }

    pub fn scale_factor(&self) -> f32 {
        self.scale.value.clamp(Self::MIN_SCALE, Self::MAX_SCALE) / Self::DEFAULT_SCALE
    }

    pub fn rotation_degrees(&self) -> f32 {
        self.rotate.value.clamp(Self::MIN_ROTATE, Self::MAX_ROTATE)
    }

    pub fn rotation_radians(&self) -> f32 {
        self.rotation_degrees().to_radians()
    }

    pub fn is_identity(&self) -> bool {
        self.offset() == Vec2::ZERO
            && self.rotation_degrees() == 0.0
            && (self.scale_factor() - 1.0).abs() < f32::EPSILON
    }

    pub fn transform_point(&self, point: Vec2) -> Vec2 {
        let offset = self.offset();
        let scaled = point * self.scale_factor();
        let (sin_a, cos_a) = self.rotation_radians().sin_cos();
        vec2(
            scaled.x * cos_a - scaled.y * sin_a + offset.x,
            scaled.x * sin_a + scaled.y * cos_a + offset.y,
        )
    }

    pub fn apply_to_draw(&self, draw: &Draw) -> Draw {
        if self.is_identity() {
            return draw.clone();
        }
        draw.xy(self.offset())
            .z_degrees(self.rotation_degrees())
            .scale(self.scale_factor())
    }

    pub fn transform_shape(&self, shape: ObjectShape) -> Option<ObjectShape> {
        let scale = self.scale_factor();

        if scale <= 0.0 {
            return None;
        }
        if self.is_identity() {
            return Some(shape);
        }

        let angle = self.rotation_radians();
        let (sin_a, cos_a) = angle.sin_cos();
        let is_axis_aligned = sin_a.abs() < 1e-6 && cos_a > 0.0;

        let transformed = match shape {
            ObjectShape::Circle(pos, radius) => {
                ObjectShape::Circle(self.transform_point(pos), radius * scale)
            }
            ObjectShape::Rect(rect) => {
                let center = self.transform_point(rect.xy());
                let size = rect.wh() * scale;
                if is_axis_aligned {
                    ObjectShape::Rect(Rect::from_x_y_w_h(center.x, center.y, size.x, size.y))
                } else {
                    ObjectShape::RotatedRect {
                        center,
                        size,
                        angle,
                    }
                }
            }
            ObjectShape::RotatedRect {
                center,
                size,
                angle: inner_angle,
            } => ObjectShape::RotatedRect {
                center: self.transform_point(center),
                size: size * scale,
                angle: inner_angle + angle,
            },
            ObjectShape::Ring {
                center,
                radius,
                thickness,
            } => ObjectShape::Ring {
                center: self.transform_point(center),
                radius: radius * scale,
                thickness,
            },
            ObjectShape::Polyline { points, thickness } => {
                let center = if !points.is_empty() {
                    let sum: Vec2 = points.iter().sum();
                    sum / points.len() as f32
                } else {
                    Vec2::ZERO
                };

                let (sin, cos) = angle.sin_cos();

                let transformed_points: Vec<Vec2> = points
                    .into_iter()
                    .map(|pt| {
                        let local = (pt - center) * scale;
                        let rotated =
                            Vec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos);
                        rotated + center
                    })
                    .collect();

                ObjectShape::Polyline {
                    points: transformed_points,
                    thickness,
                }
            }
        };

        Some(transformed)
    }

    pub fn reset(&mut self) {
        self.translate_x.reset();
        self.translate_y.reset();
        self.scale.reset();
        self.rotate.reset();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        egui::CollapsingHeader::new("Position")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Transform").strong());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(ICON_REFRESH).clicked() {
                            self.reset();
                            changed = true;
                        }
                    });
                });

                ui.add_space(4.0);

                changed |= self.translate_x.drag_ui(ui);
                changed |= self.translate_y.drag_ui(ui);
                changed |= self.scale.slider_ui(ui);
                changed |= self.rotate.slider_ui(ui);
            });

        changed
    }
}

pub trait Position {
    fn position(&self) -> &PositionParam;
    fn position_mut(&mut self) -> &mut PositionParam;

    fn position_ui(&mut self, ui: &mut egui::Ui) -> bool {
        self.position_mut().ui(ui)
    }

    fn scale_factor(&self) -> f32 {
        self.position().scale_factor()
    }

    fn apply_draw_transform(&self, draw: &Draw) -> Draw {
        self.position().apply_to_draw(draw)
    }

    fn transform_shape(&self, shape: ObjectShape) -> Option<ObjectShape> {
        self.position().transform_shape(shape)
    }
}

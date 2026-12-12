use crate::{
    animator::ObjectShape,
    parameters::ConstantParam,
    ui::{
        icons::{ICON_MINUS, ICON_PLUS, ICON_REFRESH},
        style_definitions::custom_colors,
    },
};
use nannou::prelude::egui;
use nannou::prelude::*;
use serde::{Deserialize, Serialize};

/// Per-layer 2D canvas transform parameters (`Transform` X/Y, `Scale`, `Rotate`).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct PositionParam {
    pub x: ConstantParam<f32>,
    pub y: ConstantParam<f32>,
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
            x: ConstantParam::new(0.0, Self::MIN_TRANSLATE, Self::MAX_TRANSLATE, "X", "pos_x")
                .steps(1.0),
            y: ConstantParam::new(0.0, Self::MIN_TRANSLATE, Self::MAX_TRANSLATE, "Y", "pos_y")
                .steps(1.0),
            scale: ConstantParam::new(
                Self::DEFAULT_SCALE,
                Self::MIN_SCALE,
                Self::MAX_SCALE,
                "Scale (%)",
                "pos_scale",
            )
            .steps(1.0),
            rotate: ConstantParam::new(
                0.0,
                Self::MIN_ROTATE,
                Self::MAX_ROTATE,
                "Rotate (deg)",
                "pos_rotate",
            )
            .steps(1.0),
        }
    }

    pub fn offset(&self) -> Vec2 {
        vec2(self.x.value, self.y.value)
    }

    /// Returns the normalized canvas scale factor (`100` -> `1.0`).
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

    /// Transforms a local-space point using TRS (`Translate * Rotate * Scale`) order.
    pub fn transform_point(&self, point: Vec2) -> Vec2 {
        let offset = self.offset();
        let scaled = point * self.scale_factor();
        let (sin_a, cos_a) = self.rotation_radians().sin_cos();
        vec2(
            scaled.x * cos_a - scaled.y * sin_a + offset.x,
            scaled.x * sin_a + scaled.y * cos_a + offset.y,
        )
    }

    /// Returns a child `Draw` context with the layer's TRS transform applied.
    pub fn apply_to_draw(&self, draw: &Draw) -> Draw {
        if self.is_identity() {
            return draw.clone();
        }
        draw.xy(self.offset())
            .z_degrees(self.rotation_degrees())
            .scale(self.scale_factor())
    }

    /// Transforms an animator's local collision shape into world space.
    /// Returns `None` when scale is zero (no visible or active area).
    pub fn transform_shape(&self, shape: ObjectShape) -> Option<ObjectShape> {
        let scale = self.scale_factor();
        if scale <= 0.0 {
            return None;
        }
        if self.is_identity() {
            return Some(shape);
        }

        let angle_rad = self.rotation_radians();
        let (sin_a, cos_a) = angle_rad.sin_cos();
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
                        angle_rad,
                    }
                }
            }
            ObjectShape::RotatedRect {
                center,
                size,
                angle_rad: inner_angle,
            } => ObjectShape::RotatedRect {
                center: self.transform_point(center),
                size: size * scale,
                angle_rad: inner_angle + angle_rad,
            },
        };

        Some(transformed)
    }

    pub fn reset(&mut self) {
        self.x.reset();
        self.y.reset();
        self.scale.reset();
        self.rotate.reset();
    }

    pub fn shift_axis(param: &mut ConstantParam<f32>, step_delta: f32) -> bool {
        let step = param.steps.unwrap_or(1.0).max(f32::EPSILON);
        let next = ((param.value + step_delta * step) / step).round() * step;
        let clamped = next.clamp(param.lower, param.upper);
        let changed = (clamped - param.value).abs() > f32::EPSILON;
        param.value = clamped;
        changed
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        egui::CollapsingHeader::new("Position")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Transform").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, ICON_REFRESH, "Reset position, scale, and rotation") {
                            self.reset();
                            changed = true;
                        }
                    });
                });

                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let pad_width = (ui.available_width() - 52.0 - 6.0).clamp(58.0, 120.0);
                    changed |= self.xy_pad_ui(ui, pad_width);
                    changed |= self.rotation_dial_ui(ui);
                });

                ui.add_space(6.0);

                changed |= axis_stepper_ui(ui, "X", &mut self.x);
                changed |= axis_stepper_ui(ui, "Y", &mut self.y);

                ui.add_space(4.0);

                let scale_readout =
                    format!("{:.0}% ({:.2}x)", self.scale.value, self.scale_factor());
                changed |= stepped_slider_ui(ui, "Scale", &scale_readout, &mut self.scale);

                let rot_readout = format!("{:.0} deg", self.rotation_degrees());
                changed |= stepped_slider_ui(ui, "Rotate", &rot_readout, &mut self.rotate);
            });

        changed
    }

    fn xy_pad_ui(&mut self, ui: &mut egui::Ui, width: f32) -> bool {
        const PAD_SPAN: f32 = 500.0;
        let pad_size = egui::vec2(width, 66.0);
        let (rect, response) = ui.allocate_exact_size(pad_size, egui::Sense::click_and_drag());
        let mut changed = false;

        if response.double_clicked() {
            self.x.reset();
            self.y.reset();
            changed = true;
        } else if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let norm_x = ((pointer.x - rect.center().x) / (rect.width() * 0.5)).clamp(-1.0, 1.0);
            let norm_y = ((rect.center().y - pointer.y) / (rect.height() * 0.5)).clamp(-1.0, 1.0);
            let next_x = (norm_x * PAD_SPAN)
                .round()
                .clamp(self.x.lower, self.x.upper);
            let next_y = (norm_y * PAD_SPAN)
                .round()
                .clamp(self.y.lower, self.y.upper);
            if next_x != self.x.value || next_y != self.y.value {
                self.x.value = next_x;
                self.y.value = next_y;
                changed = true;
            }
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let center = rect.center();
            let border_color = if response.hovered() || response.dragged() {
                custom_colors::ACCENT
            } else {
                egui::Color32::from_gray(70)
            };

            painter.rect(
                rect,
                egui::CornerRadius::same(4),
                custom_colors::NONINTERACTIVE_BG,
                egui::Stroke::new(1.0_f32, border_color),
                egui::StrokeKind::Inside,
            );

            let grid_stroke = egui::Stroke::new(0.8_f32, egui::Color32::from_gray(48));
            painter.line_segment(
                [
                    egui::pos2(rect.left(), center.y),
                    egui::pos2(rect.right(), center.y),
                ],
                grid_stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, rect.top()),
                    egui::pos2(center.x, rect.bottom()),
                ],
                grid_stroke,
            );

            let handle_x =
                center.x + (self.x.value / PAD_SPAN).clamp(-1.0, 1.0) * (rect.width() * 0.5);
            let handle_y =
                center.y - (self.y.value / PAD_SPAN).clamp(-1.0, 1.0) * (rect.height() * 0.5);
            let handle = egui::pos2(handle_x, handle_y);

            painter.line_segment(
                [center, handle],
                egui::Stroke::new(1.2_f32, custom_colors::SELECTION_STROKE),
            );
            painter.circle_filled(handle, 4.5, custom_colors::ACCENT);
        }

        response.on_hover_text("Drag to position (double-click to center)");
        changed
    }

    fn rotation_dial_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.vertical(|ui| {
            let dial_size = egui::vec2(52.0, 52.0);
            let (rect, response) = ui.allocate_exact_size(dial_size, egui::Sense::click_and_drag());
            let center = rect.center();
            let radius = rect.width().min(rect.height()) * 0.44;

            if response.double_clicked() {
                self.rotate.reset();
                changed = true;
            } else if (response.dragged() || response.clicked())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let d = pointer - center;
                if d.length_sq() > 1.0 {
                    let deg = (-d.x).atan2(-d.y).to_degrees().rem_euclid(360.0).round();
                    let next = deg.clamp(self.rotate.lower, self.rotate.upper);
                    if (next - self.rotate.value).abs() > f32::EPSILON {
                        self.rotate.value = next;
                        changed = true;
                    }
                }
            }

            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let ring_color = if response.hovered() || response.dragged() {
                    custom_colors::ACCENT
                } else {
                    egui::Color32::from_gray(70)
                };

                painter.circle(
                    center,
                    radius,
                    custom_colors::NONINTERACTIVE_BG,
                    egui::Stroke::new(1.2_f32, ring_color),
                );

                // Cardinal ticks at 0, 90, 180, 270 deg
                for step in 0..4 {
                    let a = (step as f32 * 90.0).to_radians();
                    let dir = egui::vec2(-a.sin(), -a.cos());
                    painter.line_segment(
                        [center + dir * (radius * 0.78), center + dir * radius],
                        egui::Stroke::new(1.0_f32, egui::Color32::from_gray(80)),
                    );
                }

                let angle_rad = self.rotation_radians();
                let dir = egui::vec2(-angle_rad.sin(), -angle_rad.cos());
                let tip = center + dir * (radius * 0.78);
                painter.line_segment(
                    [center, tip],
                    egui::Stroke::new(1.8_f32, custom_colors::ACCENT),
                );
                painter.circle_filled(center, 2.5, custom_colors::TEXT_NORMAL);
                painter.circle_filled(tip, 3.2, custom_colors::ACCENT);
            }

            response.on_hover_text("Drag to rotate 0-360 deg (double-click to reset)");
            ui.label(
                egui::RichText::new(format!("{:.0} deg", self.rotation_degrees()))
                    .small()
                    .color(custom_colors::TEXT_DIM),
            );
        });

        changed
    }
}

fn icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(2.0, 2.0);
        ui.add(egui::Button::new(icon).min_size(egui::vec2(18.0, 18.0)))
            .on_hover_text(tooltip)
            .clicked()
    })
    .inner
}

fn axis_stepper_ui(ui: &mut egui::Ui, axis_label: &str, param: &mut ConstantParam<f32>) -> bool {
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let drag_width = (ui.available_width() - 88.0).clamp(36.0, 72.0);
        ui.add_sized(
            [14.0, 18.0],
            egui::Label::new(egui::RichText::new(axis_label).monospace().strong()),
        );

        if icon_button(ui, ICON_MINUS, &format!("Shift {axis_label} by -1")) {
            changed |= PositionParam::shift_axis(param, -1.0);
        }

        let drag = egui::DragValue::new(&mut param.value)
            .speed(1.0)
            .max_decimals(0)
            .range(param.lower..=param.upper);
        if ui.add_sized([drag_width, 18.0], drag).changed() {
            let step = param.steps.unwrap_or(1.0);
            param.value = (param.value / step).round() * step;
            changed = true;
        }

        if icon_button(ui, ICON_PLUS, &format!("Shift {axis_label} by +1")) {
            changed |= PositionParam::shift_axis(param, 1.0);
        }

        if icon_button(ui, ICON_REFRESH, &format!("Reset {axis_label}")) {
            param.reset();
            changed = true;
        }
    });

    changed
}

fn stepped_slider_ui(
    ui: &mut egui::Ui,
    label: &str,
    readout: &str,
    param: &mut ConstantParam<f32>,
) -> bool {
    let mut changed = false;

    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, ICON_REFRESH, &format!("Reset {label}")) {
                    param.reset();
                    changed = true;
                }
                ui.label(
                    egui::RichText::new(readout)
                        .small()
                        .monospace()
                        .color(custom_colors::TEXT_DIM),
                );
            });
        });

        ui.spacing_mut().slider_width = (ui.available_width() - 62.0).max(40.0);
        let step = param.steps.unwrap_or(1.0) as f64;
        let slider = egui::Slider::new(&mut param.value, param.lower..=param.upper)
            .step_by(step)
            .max_decimals(0);
        changed |= ui.add(slider).changed();
    });

    changed
}

/// Shared position, scale, and rotation capability implemented by every animator.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_identity() {
        let pos = PositionParam::new();
        assert_eq!(pos.x.value, 0.0);
        assert_eq!(pos.y.value, 0.0);
        assert_eq!(pos.scale.value, 100.0);
        assert_eq!(pos.rotate.value, 0.0);
        assert_eq!(pos.scale_factor(), 1.0);
        assert_eq!(pos.rotation_degrees(), 0.0);
        assert!(pos.is_identity());
    }

    #[test]
    fn transform_point_applies_scale_then_rotate_then_translate() {
        let mut pos = PositionParam::new();
        pos.x.value = 10.0;
        pos.y.value = -5.0;
        pos.scale.value = 200.0; // 2x
        pos.rotate.value = 90.0; // +90 deg CCW

        let out = pos.transform_point(vec2(3.0, 0.0));
        // (3,0) * 2 = (6,0); rot +90 = (0,6); +(10,-5) = (10,1)
        assert!((out.x - 10.0).abs() < 1e-4, "expected x=10, got {}", out.x);
        assert!((out.y - 1.0).abs() < 1e-4, "expected y=1, got {}", out.y);
    }

    #[test]
    fn zero_scale_collapses_shape() {
        let mut pos = PositionParam::new();
        pos.scale.value = 0.0;
        assert!(
            pos.transform_shape(ObjectShape::Circle(vec2(10.0, 20.0), 15.0))
                .is_none()
        );
        assert!(
            pos.transform_shape(ObjectShape::Rect(Rect::from_w_h(100.0, 50.0)))
                .is_none()
        );
    }

    #[test]
    fn max_scale_is_five_times() {
        let mut pos = PositionParam::new();
        pos.scale.value = 500.0;
        assert_eq!(pos.scale_factor(), 5.0);

        let shape = pos
            .transform_shape(ObjectShape::Circle(vec2(2.0, -3.0), 4.0))
            .unwrap();
        match shape {
            ObjectShape::Circle(center, radius) => {
                assert!((center - vec2(10.0, -15.0)).length() < 1e-4);
                assert!((radius - 20.0).abs() < 1e-4);
            }
            _ => panic!("expected circle"),
        }
    }

    #[test]
    fn rotated_rect_produces_rotated_rect_and_360_stays_axis_aligned() {
        let mut pos = PositionParam::new();
        pos.rotate.value = 45.0;
        let shape = pos
            .transform_shape(ObjectShape::Rect(Rect::from_w_h(20.0, 10.0)))
            .unwrap();
        assert!(matches!(shape, ObjectShape::RotatedRect { .. }));

        pos.rotate.value = 360.0;
        let shape_360 = pos
            .transform_shape(ObjectShape::Rect(Rect::from_w_h(20.0, 10.0)))
            .unwrap();
        assert!(matches!(shape_360, ObjectShape::Rect(_)));
    }

    #[test]
    fn serde_round_trip() {
        let mut pos = PositionParam::new();
        pos.x.value = -42.0;
        pos.y.value = 17.0;
        pos.scale.value = 250.0;
        pos.rotate.value = 135.0;

        let json = serde_json::to_string(&pos).unwrap();
        let restored: PositionParam = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.x.value, -42.0);
        assert_eq!(restored.y.value, 17.0);
        assert_eq!(restored.scale.value, 250.0);
        assert_eq!(restored.rotate.value, 135.0);

        #[derive(Deserialize)]
        struct Wrapper {
            #[serde(default)]
            position: PositionParam,
        }
        let empty: Wrapper = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.position, PositionParam::default());
    }

    #[test]
    fn shift_axis_steps_and_clamps_bounds() {
        let mut pos = PositionParam::new();
        assert!(PositionParam::shift_axis(&mut pos.x, 1.0));
        assert_eq!(pos.x.value, 1.0);
        assert!(PositionParam::shift_axis(&mut pos.x, -1.0));
        assert_eq!(pos.x.value, 0.0);
        assert!(!PositionParam::shift_axis(&mut pos.x, 0.0));

        pos.x.value = pos.x.upper;
        assert!(!PositionParam::shift_axis(&mut pos.x, 1.0));
        assert_eq!(pos.x.value, pos.x.upper);

        pos.y.value = pos.y.lower + 0.5;
        assert!(PositionParam::shift_axis(&mut pos.y, -1.0));
        assert_eq!(pos.y.value, pos.y.lower);
    }

    #[test]
    fn reset_restores_all_position_parameters_to_default() {
        let mut pos = PositionParam::new();
        pos.x.value = 120.0;
        pos.y.value = -75.0;
        pos.scale.value = 240.0;
        pos.rotate.value = 180.0;

        pos.reset();
        assert_eq!(pos, PositionParam::default());
    }

    #[test]
    fn ui_renders_cleanly_in_constrained_side_panel() {
        let ctx = egui::Context::default();
        let mut default_pos = PositionParam::new();
        let mut custom_pos = PositionParam::new();
        custom_pos.x.value = 123.0;
        custom_pos.y.value = -85.0;
        custom_pos.scale.value = 250.0;
        custom_pos.rotate.value = 135.0;

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };

        for pos in [&mut default_pos, &mut custom_pos] {
            let mut changed = false;
            let mut content_rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(raw_input.clone(), |ui| {
                egui::Panel::left("position_test_panel")
                    .exact_size(160.0)
                    .show_inside(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            changed = pos.ui(ui);
                            content_rect = ui.min_rect();
                        });
                    });
            });

            assert!(!changed);
            assert!(content_rect.height() > 50.0);
            assert!(
                content_rect.width() <= 165.0,
                "PositionParam UI overflowed narrow panel: {content_rect:?}"
            );
            assert!(!output.shapes.is_empty());
        }
    }
}

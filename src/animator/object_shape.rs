use nannou::{
    geom::{Point2, Rect},
    glam::Vec2,
    prelude::{Draw, Srgba},
};

use crate::{
    animator::animation_type::AnimationType, modulator::Modulator, parameters::ModulatedParam,
    timecode::TimeCode,
};

pub enum ObjectShape {
    Circle(Vec2, f32),
    Ring {
        center: Vec2,
        radius: f32,
        thickness: f32,
    },
    Rect(Rect),
    RotatedRect {
        center: Vec2,
        size: Vec2,
        angle: f32,
    },
    Polyline {
        points: Vec<Point2>,
        thickness: f32,
    },
    Polylines {
        paths: Vec<(Vec<Point2>, f32)>,
    },
}

impl ObjectShape {
    /// Returns axis-aligned bounding box `(left, right, bottom, top)` in world coordinates.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        match self {
            ObjectShape::Circle(pos, radius) => (
                pos.x - radius,
                pos.x + radius,
                pos.y - radius,
                pos.y + radius,
            ),
            ObjectShape::Ring {
                center,
                radius,
                thickness,
            } => {
                let r = radius + thickness * 0.5;
                (center.x - r, center.x + r, center.y - r, center.y + r)
            }
            ObjectShape::Rect(r) => (r.left(), r.right(), r.bottom(), r.top()),
            ObjectShape::RotatedRect {
                center,
                size,
                angle,
            } => {
                let (sin_a, cos_a) = angle.sin_cos();
                let hx = size.x * 0.5;
                let hy = size.y * 0.5;
                let ext_x = hx * cos_a.abs() + hy * sin_a.abs();
                let ext_y = hx * sin_a.abs() + hy * cos_a.abs();
                (
                    center.x - ext_x,
                    center.x + ext_x,
                    center.y - ext_y,
                    center.y + ext_y,
                )
            }
            ObjectShape::Polyline { points, thickness } => {
                if points.is_empty() {
                    return (0.0, 0.0, 0.0, 0.0);
                }
                let mut min_x = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for p in points {
                    min_x = min_x.min(p.x);
                    max_x = max_x.max(p.x);
                    min_y = min_y.min(p.y);
                    max_y = max_y.max(p.y);
                }
                let pad = thickness * 0.5;
                (min_x - pad, max_x + pad, min_y - pad, max_y + pad)
            }
            ObjectShape::Polylines { paths } => {
                let mut min_x = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                let mut max_pad = 0.0f32;
                for (points, thickness) in paths {
                    max_pad = max_pad.max(thickness * 0.5);
                    for p in points {
                        min_x = min_x.min(p.x);
                        max_x = max_x.max(p.x);
                        min_y = min_y.min(p.y);
                        max_y = max_y.max(p.y);
                    }
                }
                if min_x > max_x {
                    return (0.0, 0.0, 0.0, 0.0);
                }
                (
                    min_x - max_pad,
                    max_x + max_pad,
                    min_y - max_pad,
                    max_y + max_pad,
                )
            }
        }
    }

    /// Tests whether any part of this shape overlaps a `ReceiverGrid` cell.
    pub fn intersects_cell(&self, cell_rect: &Rect) -> bool {
        match self {
            ObjectShape::Circle(pos, radius) => {
                if *radius <= 0.0 {
                    return false;
                }
                let closest = closest_point_on_rect(*pos, cell_rect);
                pos.distance_squared(closest) < *radius * *radius
            }
            ObjectShape::Ring {
                center,
                radius,
                thickness,
            } => {
                let outer = *radius + *thickness * 0.5;
                let inner = (*radius - *thickness * 0.5).max(0.0);
                if outer <= 0.0 {
                    return false;
                }
                let closest = closest_point_on_rect(*center, cell_rect);
                if center.distance_squared(closest) > outer * outer {
                    return false;
                }
                let farthest_dx = (center.x - cell_rect.x()).abs() + cell_rect.w() * 0.5;
                let farthest_dy = (center.y - cell_rect.y()).abs() + cell_rect.h() * 0.5;
                farthest_dx * farthest_dx + farthest_dy * farthest_dy >= inner * inner
            }
            ObjectShape::Rect(r) => {
                r.left() < cell_rect.right()
                    && r.right() > cell_rect.left()
                    && r.top() > cell_rect.bottom()
                    && r.bottom() < cell_rect.top()
            }
            ObjectShape::RotatedRect {
                center,
                size,
                angle,
            } => {
                let eu = size.x * 0.5;
                let ev = size.y * 0.5;
                if eu <= 0.0 || ev <= 0.0 {
                    return false;
                }
                let ex = cell_rect.w() * 0.5;
                let ey = cell_rect.h() * 0.5;
                let (sin_a, cos_a) = angle.sin_cos();
                let abs_c = cos_a.abs();
                let abs_s = sin_a.abs();
                let dx = center.x - cell_rect.x();
                let dy = center.y - cell_rect.y();

                dx.abs() < ex + eu * abs_c + ev * abs_s
                    && dy.abs() < ey + eu * abs_s + ev * abs_c
                    && (dx * cos_a + dy * sin_a).abs() < eu + ex * abs_c + ey * abs_s
                    && (-dx * sin_a + dy * cos_a).abs() < ev + ex * abs_s + ey * abs_c
            }
            ObjectShape::Polyline { points, thickness } => {
                if points.len() < 2 {
                    return false;
                }
                let half = thickness * 0.5;
                points
                    .windows(2)
                    .any(|seg| segment_rect_dist_sq(seg[0], seg[1], cell_rect) <= half * half)
            }
            ObjectShape::Polylines { paths } => paths.iter().any(|(points, thickness)| {
                let half = thickness * 0.5;
                points
                    .windows(2)
                    .any(|seg| segment_rect_dist_sq(seg[0], seg[1], cell_rect) <= half * half)
            }),
        }
    }
}

//     pub fn draw(&self, draw: &Draw, color: Srgba) {
//         match self {
//             ObjectShape::Circle(pos, radius) => {
//                 draw.ellipse().xy(*pos).radius(*radius).color(color);
//             }
//             ObjectShape::Ring {
//                 center,
//                 radius,
//                 thickness,
//             } => {
//                 draw.ellipse()
//                     .xy(*center)
//                     .radius(*radius)
//                     .no_fill()
//                     .stroke_weight(*thickness)
//                     .stroke_color(color);
//             }
//             ObjectShape::Rect(r) => {
//                 draw.rect().xy(r.xy()).wh(r.wh()).color(color);
//             }
//             ObjectShape::RotatedRect {
//                 center,
//                 size,
//                 angle,
//             } => {
//                 draw.rect()
//                     .xy(*center)
//                     .wh(*size)
//                     .rotate(*angle)
//                     .color(color);
//             }
//             ObjectShape::Polyline { points, thickness } => {
//                 if points.len() >= 2 {
//                     draw.polyline()
//                         .weight(*thickness)
//                         .color(color)
//                         .points(points.iter().copied());
//                 }
//             }
//             ObjectShape::Polylines { paths } => {
//                 for (points, thickness) in paths {
//                     if points.len() >= 2 {
//                         draw.polyline()
//                             .weight(*thickness)
//                             .color(color)
//                             .points(points.iter().copied());
//                     }
//                 }
//             }
//         }
//     }
// }

fn closest_point_on_rect(p: Vec2, rect: &Rect) -> Vec2 {
    Vec2::new(
        p.x.clamp(rect.left(), rect.right()),
        p.y.clamp(rect.bottom(), rect.top()),
    )
}

fn point_rect_dist_sq(p: Vec2, rect: &Rect) -> f32 {
    p.distance_squared(closest_point_on_rect(p, rect))
}

/// Minimum squared distance between a segment and a rect. Zero when they overlap.
fn segment_rect_dist_sq(a: Vec2, b: Vec2, rect: &Rect) -> f32 {
    if segment_intersects_rect(a, b, rect) {
        return 0.0;
    }
    let mut best = point_rect_dist_sq(a, rect).min(point_rect_dist_sq(b, rect));
    for corner in [
        Vec2::new(rect.left(), rect.bottom()),
        Vec2::new(rect.left(), rect.top()),
        Vec2::new(rect.right(), rect.bottom()),
        Vec2::new(rect.right(), rect.top()),
    ] {
        best = best.min(point_segment_dist_sq(corner, a, b));
    }
    best
}

/// Liang-Barsky segment/AABB clipping test.
fn segment_intersects_rect(a: Vec2, b: Vec2, rect: &Rect) -> bool {
    let d = b - a;
    let mut t_min = 0.0f32;
    let mut t_max = 1.0f32;
    for (p, q) in [
        (-d.x, a.x - rect.left()),
        (d.x, rect.right() - a.x),
        (-d.y, a.y - rect.bottom()),
        (d.y, rect.top() - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t_min = t_min.max(t);
            } else {
                t_max = t_max.min(t);
            }
            if t_min > t_max {
                return false;
            }
        }
    }
    true
}

fn point_segment_dist_sq(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-6 {
        return p.distance_squared(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance_squared(a + ab * t)
}

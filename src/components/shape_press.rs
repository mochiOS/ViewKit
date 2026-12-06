use std::time::Instant;

use crate::{
    geometry::{Point, Rect},
    omochi::{DEFAULT_BURGERS, DEFAULT_MATERIAL, OmochiSurface, PullMode, rounded_rect_points},
    theme::Theme,
};

/// Press feedback for a custom surface. The caller owns gesture recognition and activation.
pub struct ShapePress(Feedback);

enum Feedback {
    StateLayer { origin: Point, drag_slop: f32 },
    Elastic(OmochiSurface),
}

pub enum ShapePressAppearance {
    StateLayer,
    Scale { factor: f32, animating: bool },
}

impl ShapePress {
    pub fn begin(theme: &Theme, origin: Point, drag_slop: f32, now: Instant) -> Self {
        if theme.motion.omochi.enabled {
            let surface =
                OmochiSurface::new(DEFAULT_MATERIAL, DEFAULT_BURGERS, PullMode::Displacement);
            surface.begin_press(origin, now);
            Self(Feedback::Elastic(surface))
        } else {
            Self(Feedback::StateLayer { origin, drag_slop })
        }
    }

    /// Returns whether the caller should retain this feedback after the input.
    pub fn update(&self, position: Point, ending: bool, now: Instant) -> bool {
        match &self.0 {
            Feedback::StateLayer { origin, drag_slop } => {
                !ending && (position.x - origin.x).hypot(position.y - origin.y) <= *drag_slop
            }
            Feedback::Elastic(surface) => {
                if ending {
                    surface.end_press(now);
                } else {
                    surface.move_press(position, now);
                }
                true
            }
        }
    }

    pub fn sample(&self, bounds: Rect, corner_radius: f32, now: Instant) -> ShapePressAppearance {
        let Feedback::Elastic(surface) = &self.0 else {
            return ShapePressAppearance::StateLayer;
        };
        let points = rounded_rect_points(bounds.size.width, bounds.size.height, corner_radius, 8)
            .into_iter()
            .map(|point| Point::new(point.x + bounds.origin.x, point.y + bounds.origin.y))
            .collect::<Vec<_>>();
        let sample = surface.sample(&points, now);
        let (left, right) = sample.points.iter().fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(left, right), point| (left.min(point.x), right.max(point.x)),
        );
        let factor = ((right - left) / bounds.size.width.max(1.0)).clamp(0.92, 1.03);
        ShapePressAppearance::Scale {
            factor,
            animating: sample.animating,
        }
    }
}

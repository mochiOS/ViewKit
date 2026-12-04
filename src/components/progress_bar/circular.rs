use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use crate::draw_command::DrawCommand;
use crate::geometry::{Point, Rect};
use crate::theme::{CircularProgressMotion, CircularProgressTokens, Color};
use crate::view::PaintContext;

pub(super) fn paint(
    bounds: Rect,
    tokens: CircularProgressTokens,
    track: Color,
    indicator: Color,
    progress: Option<f32>,
    elapsed: Option<Duration>,
    context: &mut PaintContext<'_>,
) {
    let diameter = bounds.size.width.min(bounds.size.height).min(tokens.diameter);
    let ring = Ring {
        center: Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        ),
        diameter,
        stroke: tokens.stroke_width.min(diameter / 3.0),
    };
    if let Some(progress) = progress {
        let sweep = progress * TAU;
        let gap = sweep.min(2.0 * (tokens.track_gap + ring.stroke) / diameter);
        ring.arc(-FRAC_PI_2 + sweep + gap, TAU - sweep - gap * 2.0, track, context);
        ring.arc(-FRAC_PI_2, sweep, indicator, context);
    } else {
        if tokens.show_indeterminate_track {
            ring.arc(0.0, TAU, track, context);
        }
        let (start, sweep) = elapsed.map_or((-FRAC_PI_2, FRAC_PI_2), |elapsed| {
            moving_arc(elapsed, tokens.motion)
        });
        ring.arc(start + ring.stroke / diameter, sweep, indicator, context);
    }
}

fn moving_arc(elapsed: Duration, motion: CircularProgressMotion) -> (f32, f32) {
    let period = u128::from(motion.rotation_ms.max(1));
    let rotation = elapsed.as_millis() / period % u128::from(motion.rotations_per_cycle.max(1));
    let phase = (elapsed.as_millis() % period) as f32 / period as f32;
    let head = motion.expansion_degrees * super::animation_edge(phase, 0.0, 0.5, motion.easing);
    let tail = motion.expansion_degrees * super::animation_edge(phase, 0.5, 0.5, motion.easing);
    let step = (motion.rotation_degrees + motion.expansion_degrees).rem_euclid(360.0);
    let start = -90.0 + step * rotation as f32 + motion.rotation_degrees * phase + tail;
    (start.to_radians(), (head - tail).max(0.1).to_radians())
}

#[derive(Clone, Copy)]
struct Ring {
    center: Point,
    diameter: f32,
    stroke: f32,
}

impl Ring {
    fn arc(self, start: f32, sweep: f32, color: Color, context: &mut PaintContext<'_>) {
        if self.stroke <= 0.0 || sweep <= 0.0 || color.alpha == 0 {
            return;
        }
        let cap = self.stroke / 2.0;
        let radius = self.diameter / 2.0 - cap;
        // When round ends meet, use the native ellipse and avoid a
        // self-intersecting contour near a complete revolution.
        if sweep >= TAU - 2.0 * (cap / radius).asin() {
            context.display_list.push(DrawCommand::StrokeEllipse {
                rect: circle_bounds(self.center, radius),
                color,
                width: self.stroke,
            });
            return;
        }
        if sweep < 0.002 {
            context.display_list.push(DrawCommand::FillEllipse {
                rect: circle_bounds(point(self.center, radius, start), cap),
                color,
            });
            return;
        }

        let end = start + sweep;
        let steps = (sweep / (PI / 30.0)).ceil() as usize;
        let angle = |step| start + sweep * step as f32 / steps as f32;
        let mut points = Vec::with_capacity(steps * 2 + 21);
        points.extend((0..=steps).map(|step| point(self.center, radius + cap, angle(step))));
        let end_center = point(self.center, radius, end);
        points.extend((1..=10).map(|step| point(end_center, cap, end + PI * step as f32 / 10.0)));
        points.extend((0..steps).rev().map(|step| point(self.center, radius - cap, angle(step))));
        let start_center = point(self.center, radius, start);
        points.extend((1..10).map(|step| point(start_center, cap, start + PI + PI * step as f32 / 10.0)));
        context.display_list.push(DrawCommand::FillPolygon { points, color });
    }
}

fn point(center: Point, radius: f32, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    Point::new(center.x + radius * cos, center.y + radius * sin)
}

fn circle_bounds(center: Point, radius: f32) -> Rect {
    Rect::new(center.x - radius, center.y - radius, 2.0 * radius, 2.0 * radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circular_motion_expands_contracts_and_returns_to_its_start() {
        let motion = crate::theme::Theme::MATERIAL_LIGHT.progress_bar.circular.motion;
        let arc = |ms| moving_arc(Duration::from_millis(ms), motion);
        assert_eq!(arc(0), arc(6660));
        assert!(arc(0).1 < arc(333).1);
        assert!((arc(666).1 - 290.0_f32.to_radians()).abs() < 0.001);
        assert!(arc(666).1 > arc(999).1);
        assert!(arc(1331).1 < 0.01);
        assert!(((arc(1331).0 - arc(1332).0).abs() - TAU).abs() < 0.025);
    }

    #[test]
    fn circular_motion_uses_the_active_provider() {
        let material = crate::theme::Theme::MATERIAL_LIGHT.progress_bar.circular;
        let omochi = crate::theme::Theme::LIGHT.progress_bar.circular;
        let elapsed = Duration::from_millis(550);
        assert_ne!(material.diameter, omochi.diameter);
        let (_, material_sweep) = moving_arc(elapsed, material.motion);
        let (_, omochi_sweep) = moving_arc(elapsed, omochi.motion);
        assert!(material_sweep > PI);
        assert!((omochi_sweep - FRAC_PI_2).abs() < f32::EPSILON);
    }
}

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use crate::draw_command::DrawCommand;
use crate::geometry::{Point, Rect};
use crate::theme::{CircularProgressTokens, Color};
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
        let (start, sweep) = elapsed.map_or((-FRAC_PI_2, FRAC_PI_2), |elapsed| {
            super::motion::circular_arc(elapsed, tokens.motion)
        });
        if tokens.show_indeterminate_track {
            let gap = sweep.min(2.0 * (tokens.track_gap + ring.stroke) / diameter);
            ring.arc(start + sweep + gap, TAU - sweep - gap * 2.0, track, context);
        }
        ring.arc(start, sweep, indicator, context);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub(super) center: Point,
    pub(super) diameter: f32,
    pub(super) stroke: f32,
}

impl Ring {
    pub(super) fn arc(self, start: f32, sweep: f32, color: Color, context: &mut PaintContext<'_>) {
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
        let arc = |ms| super::super::motion::circular_arc(Duration::from_millis(ms), motion);
        let close = |left: f32, right: f32| assert!((left - right).abs() < 0.001, "{left} != {right}");
        assert_eq!(arc(0), arc(6000));
        close(arc(0).1, TAU * 0.1);
        close(arc(150).0, 72.0_f32.to_radians());
        close(arc(300).0, 144.0_f32.to_radians());
        close(arc(600).0, 198.0_f32.to_radians());
        close(arc(3000).1, TAU * 0.87);
        assert!(arc(3000).1 > arc(4000).1);
        close(arc(5999).1, TAU * 0.1);
        assert!((arc(5999).0 - 4.0 * TAU).abs() < 0.004);
    }

    #[test]
    fn circular_motion_uses_the_active_provider() {
        let material = crate::theme::Theme::MATERIAL_LIGHT.progress_bar.circular;
        let omochi = crate::theme::Theme::LIGHT.progress_bar.circular;
        let elapsed = Duration::from_millis(2000);
        assert_ne!(material.diameter, omochi.diameter);
        let (_, material_sweep) = super::super::motion::circular_arc(elapsed, material.motion);
        let (_, omochi_sweep) = super::super::motion::circular_arc(elapsed, omochi.motion);
        assert!(material_sweep > PI);
        assert!((omochi_sweep - FRAC_PI_2).abs() < f32::EPSILON);
    }
}

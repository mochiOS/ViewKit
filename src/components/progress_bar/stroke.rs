use std::f32::consts::{FRAC_PI_2, PI};

use crate::draw_command::DrawCommand;
use crate::geometry::Point;
use crate::theme::Color;
use crate::view::PaintContext;

pub(super) fn paint(
    samples: &[(Point, f32)],
    radius: f32,
    color: Color,
    context: &mut PaintContext<'_>,
) {
    let Some(&first) = samples.first() else { return };
    let Some((&last, remaining)) = samples.split_last() else { return };
    if remaining.is_empty() || radius <= 0.0 || color.alpha == 0 {
        return;
    }
    let offset = |(point, tangent): (Point, f32), angle: f32| {
        let (sin, cos) = (tangent + angle).sin_cos();
        Point::new(point.x + radius * cos, point.y + radius * sin)
    };
    let mut points = Vec::with_capacity(samples.len() * 2 + 18);
    points.extend(samples.iter().map(|&sample| offset(sample, -FRAC_PI_2)));
    points.extend((1..=10).map(|step| offset(last, -FRAC_PI_2 + PI * step as f32 / 10.0)));
    points.extend(remaining.iter().rev().map(|&sample| offset(sample, FRAC_PI_2)));
    points.extend((1..10).map(|step| offset(first, FRAC_PI_2 + PI * step as f32 / 10.0)));
    context.display_list.push(DrawCommand::FillPolygon { points, color });
}

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use crate::geometry::{Point, Rect};
use crate::theme::{CircularProgressTokens, CircularProgressWave, Color};
use crate::view::PaintContext;

use super::{circular, motion, stroke};

pub(super) fn is_wavy(profile: CircularProgressWave, progress: f32) -> bool {
    progress > profile.progress_range[0] && progress < profile.progress_range[1]
}

pub(super) fn paint(
    bounds: Rect,
    tokens: CircularProgressTokens,
    profile: CircularProgressWave,
    (track, indicator): (Color, Color),
    progress: Option<f32>,
    elapsed: Option<Duration>,
    context: &mut PaintContext<'_>,
) {
    if progress.is_some_and(|value| !is_wavy(profile, value)) {
        let tokens = CircularProgressTokens { diameter: profile.diameter, ..tokens };
        circular::paint(bounds, tokens, track, indicator, progress, elapsed, context);
        return;
    }
    let diameter = bounds.size.width.min(bounds.size.height).min(profile.diameter);
    let center = Point::new(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    );
    let width = tokens.stroke_width.min(diameter / 3.0) * (diameter / profile.diameter).min(1.0);
    let radius = (diameter - width) / 2.0;
    if !radius.is_finite() || radius <= 0.0 || width <= 0.0 {
        return;
    }
    let lobes = (TAU * radius / profile.wavelength.max(1.0)).round().clamp(5.0, 32.0) as usize;
    let (start, sweep) = if let Some(progress) = progress {
        (-FRAC_PI_2, progress * TAU)
    } else {
        elapsed.map_or((FRAC_PI_2, FRAC_PI_2), |elapsed| {
            let (angle, sweep) = motion::circular_arc(elapsed, tokens.motion);
            (angle + FRAC_PI_2, sweep)
        })
    };
    let period = u128::from(profile.cycle_ms.max(1));
    let phase = elapsed.filter(|_| profile.cycle_ms > 0).map_or(0.0, |elapsed| {
        (elapsed.as_millis() % period) as f32 / period as f32 / lobes as f32
    });

    let ring = circular::Ring { center, diameter, stroke: width };
    let gap = (tokens.track_gap + width) / radius;
    ring.arc(start + sweep + gap, TAU - sweep - 2.0 * gap, track, context);

    let Some(path) = WavePath::new(rounded_star(profile, lobes)) else {
        ring.arc(start, sweep, indicator, context);
        return;
    };
    let fraction = sweep / TAU;
    let steps = (path.length * radius * fraction).ceil().clamp(6.0, 192.0) as usize;
    let rotation = start - phase * TAU;
    let (sin, cos) = rotation.sin_cos();
    let samples: Vec<_> = (0..=steps).map(|step| {
        let end = phase + fraction * step as f32 / steps as f32;
        let point = path.at(end);
        let direction = difference(path.at(end + 0.002), path.at(end - 0.002));
        let point = Point::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos);
        (translate(center, point, radius), direction.y.atan2(direction.x) + rotation)
    }).collect();
    stroke::paint(&samples, width / 2.0, indicator, context);
}

struct WavePath {
    points: Vec<Point>,
    distances: Vec<f32>,
    length: f32,
}

impl WavePath {
    fn new(mut points: Vec<Point>) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        points.push(points[0]);
        let mut distances = Vec::with_capacity(points.len());
        let mut length = 0.0;
        distances.push(length);
        for edge in points.windows(2) {
            length += norm(difference(edge[1], edge[0]));
            distances.push(length);
        }
        Some(Self { points, distances, length })
    }

    fn at(&self, position: f32) -> Point {
        let distance = position.rem_euclid(1.0) * self.length;
        let right = self.distances.partition_point(|&offset| offset <= distance)
            .min(self.distances.len() - 1);
        let left = right - 1;
        let fraction = (distance - self.distances[left]) / (self.distances[right] - self.distances[left]);
        mix(self.points[left], self.points[right], fraction)
    }
}

// As in the Material reference, round the tips and valleys of a regular
// alternating-radius star. All sides have equal length, so the corner budgets
// are shared by every side and the closing wave has the same shape as the rest.
// https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/CircularWavyProgressModifiers.kt
fn rounded_star(profile: CircularProgressWave, lobes: usize) -> Vec<Point> {
    let vertices: Vec<_> = (0..2 * lobes).map(|index| {
        let radius = if index % 2 == 0 { 1.0 } else { profile.inner_radius.clamp(0.1, 0.99) };
        polar(radius, PI * index as f32 / lobes as f32)
    }).collect();
    let corner = |index: usize| {
        let vertex = vertices[index];
        let directions = [
            unit(difference(vertices[(index + vertices.len() - 1) % vertices.len()], vertex)),
            unit(difference(vertices[(index + 1) % vertices.len()], vertex)),
        ];
        let cosine = directions[0].x * directions[1].x + directions[0].y * directions[1].y;
        let cotangent = (1.0 + cosine) / (1.0 - cosine * cosine).max(0.000_001).sqrt();
        Corner { vertex, directions, cotangent, radius: profile.corner_radii[index % 2] }
    };

    let requested_cut = |corner: Corner| corner.radius * corner.cotangent;
    let edge = norm(difference(vertices[1], vertices[0]));
    let round_size = requested_cut(corner(0)) + requested_cut(corner(1));
    let rounding_scale = (edge / round_size.max(0.000_001)).min(1.0);
    let smooth = profile.tip_smoothing.min((edge - round_size).max(0.0) / requested_cut(corner(0)).max(0.000_001));
    let mut points = Vec::with_capacity(lobes * 32);
    for index in 0..vertices.len() {
        let curve = corner(index);
        curve.append(rounding_scale, if index % 2 == 0 { smooth } else { 0.0 }, &mut points);
    }
    let mut points = crate::contour::clean(&points);
    let radius = points.iter().map(|&point| norm(point)).fold(0.0, f32::max);
    for point in &mut points {
        *point = translate(Point::default(), *point, radius.recip());
    }
    let first = points.iter().enumerate().max_by(|(_, a), (_, b)| a.x.total_cmp(&b.x))
        .map_or(0, |(index, _)| index);
    points.rotate_left(first);
    points
}

#[derive(Clone, Copy)]
struct Corner {
    vertex: Point,
    directions: [Point; 2],
    cotangent: f32,
    radius: f32,
}

impl Corner {
    fn append(self, scale: f32, smooth: f32, points: &mut Vec<Point>) {
        let radius = self.radius * scale;
        let cut = radius * self.cotangent;
        if cut <= 0.000_001 {
            points.push(self.vertex);
            return;
        }
        let [left, right] = self.directions;
        let center = translate(self.vertex, unit(translate(left, right, 1.0)), radius.hypot(cut));
        let tangencies = self.directions.map(|direction| translate(self.vertex, direction, cut));
        let midpoint = mix(tangencies[0], tangencies[1], 0.5);
        let arc_ends = tangencies.map(|point| {
            translate(center, unit(difference(mix(point, midpoint, smooth), center)), radius)
        });
        let flanks = self.directions.map(|direction| translate(self.vertex, direction, cut * (1.0 + smooth)));
        if smooth > 0.0 {
            let before = flank(flanks[0], left, arc_ends[0], center);
            points.extend((0..4).map(|step| cubic(before, step as f32 / 4.0)));
        }
        let bearings = arc_ends.map(|point| {
            let from_center = difference(point, center);
            from_center.y.atan2(from_center.x)
        });
        let sweep = (bearings[1] - bearings[0] + PI).rem_euclid(TAU) - PI;
        points.extend((0..=8).map(|step| {
            translate(center, polar(radius, bearings[0] + sweep * step as f32 / 8.0), 1.0)
        }));
        if smooth > 0.0 {
            let after = flank(flanks[1], right, arc_ends[1], center);
            points.extend((0..4).rev().map(|step| cubic(after, step as f32 / 4.0)));
        }
    }
}

fn flank(from: Point, direction: Point, to: Point, center: Point) -> [Point; 4] {
    let radial = difference(to, center);
    let tangent = Point::new(-radial.y, radial.x);
    let intersection = cross(direction, tangent);
    let anchor = if intersection.abs() > 0.000_001 {
        translate(from, direction, cross(difference(to, from), tangent) / intersection)
    } else {
        to
    };
    [from, mix(from, anchor, 2.0 / 3.0), anchor, to]
}

fn cubic([a, b, c, d]: [Point; 4], t: f32) -> Point {
    let middle = mix(b, c, t);
    mix(mix(mix(a, b, t), middle, t), mix(middle, mix(c, d, t), t), t)
}

fn polar(radius: f32, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    Point::new(radius * cos, radius * sin)
}

fn difference(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn translate(point: Point, direction: Point, distance: f32) -> Point {
    Point::new(point.x + direction.x * distance, point.y + direction.y * distance)
}

fn mix(a: Point, b: Point, fraction: f32) -> Point {
    translate(a, difference(b, a), fraction)
}

fn norm(point: Point) -> f32 {
    point.x.hypot(point.y)
}

fn unit(point: Point) -> Point {
    translate(Point::default(), point, norm(point).max(0.000_001).recip())
}

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;

    #[test]
    fn rounded_star_repeats_each_wave_and_closes_without_a_seam() {
        let profile = Theme::MATERIAL_LIGHT.progress_bar.circular.wave.unwrap();
        for lobes in [5, 6, 7, 9, 16] {
            let path = WavePath::new(rounded_star(profile, lobes)).unwrap();
            assert_eq!(path.points.first(), path.points.last());
            let peak = norm(path.at(0.0));
            let valley = norm(path.at(0.5 / lobes as f32));
            assert!(peak > 0.99 && peak <= 1.001);
            assert!(valley > 0.7 && valley < peak - 0.018);
            for lobe in 0..lobes {
                assert!((norm(path.at(lobe as f32 / lobes as f32)) - peak).abs() < 0.002);
                assert!((norm(path.at((lobe as f32 + 0.5) / lobes as f32)) - valley).abs() < 0.002);
            }
        }
    }

    #[test]
    fn circular_wave_renders_two_separate_native_strokes_at_multiple_phases() {
        let theme = Theme::MATERIAL_DARK;
        let progress_tokens = theme.progress_bar;
        let tokens = progress_tokens.circular;
        let profile = tokens.wave.unwrap();
        assert_eq!((profile.diameter, profile.wavelength), (48.0, 15.0));
        for phase in [0, 241, 529, 873] {
            let mut list = DisplayList::new();
            let mut text = TextMeasurer::new();
            paint(
                Rect::new(0.0, 0.0, 48.0, 48.0), tokens, profile,
                (progress_tokens.track, progress_tokens.fill),
                Some(0.42), Some(Duration::from_millis(phase)),
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
            );
            let [DrawCommand::FillPolygon { points: background, color: track },
                DrawCommand::FillPolygon { points: active, color: fill }] = list.commands()
            else { panic!("expected the track and indicator contours") };
            assert_eq!((*track, *fill), (progress_tokens.track, progress_tokens.fill));
            assert!(active.iter().chain(background).all(|point| {
                (-0.02..=48.02).contains(&point.x) && (-0.02..=48.02).contains(&point.y)
            }));
            assert!(!crate::contour::triangulate(active).is_empty());
            assert!(active.iter().all(|&a| background.iter().all(|&b| norm(difference(a, b)) > 1.0)));
        }
    }
}

use std::f32::consts::PI;
use std::time::Duration;

use crate::draw_command::DrawCommand;
use crate::geometry::{Point, Rect};
use crate::theme::{Color, CornerRadius, LinearProgressWave, ProgressBarTokens};
use crate::view::{PaintContext, View};

use super::{Rectangle, RectangleColor};

pub(super) fn is_wavy(profile: LinearProgressWave, progress: f32) -> bool {
    progress > profile.progress_range[0] && progress < profile.progress_range[1]
}

pub(super) fn paint(
    bounds: Rect,
    tokens: ProgressBarTokens,
    profile: LinearProgressWave,
    (track, indicator): (Color, Color),
    progress: Option<f32>,
    elapsed: Option<Duration>,
    context: &mut PaintContext<'_>,
) {
    let width = bounds.size.width;
    let height = bounds.size.height.min(profile.height);
    let stroke = tokens.track_height.unwrap_or(4.0).min(height).min(width);
    let cap = stroke / 2.0;
    let y = bounds.origin.y + bounds.size.height / 2.0;
    let wave = Wave {
        origin: Point::new(bounds.origin.x, y),
        wavelength: if progress.is_some() {
            profile.wavelength
        } else {
            profile.indeterminate_wavelength
        }.max(2.0),
        amplitude: if progress.is_none_or(|progress| is_wavy(profile, progress)) {
            (height - stroke) / 2.0
        } else {
            0.0
        },
        phase: elapsed.filter(|_| profile.cycle_ms > 0).map_or(0.0, |elapsed| {
            let period = u128::from(profile.cycle_ms);
            (elapsed.as_millis() % period) as f32 / period as f32
        }),
    };
    let segments = if let Some(progress) = progress {
        [(0.0, progress), (1.0, 1.0)]
    } else {
        elapsed.map_or([(0.35, 0.65), (1.0, 1.0)], |elapsed| {
            super::motion::linear_segments(elapsed, tokens.linear_motion)
        })
    };

    let mut track_start = 0.0_f32;
    for (start, end) in segments {
        if end <= start {
            continue;
        }
        let start = (start * width).clamp(cap, width - cap);
        let end = (end * width).clamp(cap, width - cap);
        let gap = tokens.track_gap.min((end - cap).max(0.0));
        paint_track(
            bounds.origin.x, y, stroke, track_start, start - cap - gap, track, context,
        );
        wave.stroke(start, end, cap, indicator, context);
        track_start = track_start.max(end + cap + gap);
    }
    paint_track(bounds.origin.x, y, stroke, track_start, width, track, context);

    if let Some(progress) = progress {
        let stop_size = tokens.stop_size.min(stroke);
        let inset = (stroke - stop_size).max(0.0) / 2.0;
        let right = width - inset;
        let start = (right - stop_size).max(width * progress + cap);
        let size = right - start;
        if size > 0.0 {
            context.display_list.push(DrawCommand::FillEllipse {
                rect: Rect::new(bounds.origin.x + start, y - size / 2.0, size, size),
                color: indicator,
            });
        }
    }
}

fn paint_track(
    x: f32,
    y: f32,
    stroke: f32,
    start: f32,
    end: f32,
    color: Color,
    context: &mut PaintContext<'_>,
) {
    if start < end {
        Rectangle::new()
            .color(RectangleColor::Custom(color))
            .radius(CornerRadius::Full)
            .paint(Rect::new(x + start, y - stroke / 2.0, end - start, stroke), context);
    }
}

struct Wave {
    origin: Point,
    wavelength: f32,
    amplitude: f32,
    phase: f32,
}

impl Wave {
    // A half-cycle is a quadratic from the center line back to that line.
    // Its control point is twice the desired amplitude from the center.
    fn sample(&self, x: f32) -> (Point, f32) {
        let cycle = (x / self.wavelength + self.phase).rem_euclid(1.0);
        let sign = if cycle < 0.5 { 1.0 } else { -1.0 };
        let t = (2.0 * cycle).fract();
        let amplitude = sign * self.amplitude;
        let y = 4.0 * amplitude * t * (1.0 - t);
        let slope = 8.0 * amplitude * (1.0 - 2.0 * t) / self.wavelength;
        (Point::new(self.origin.x + x, self.origin.y + y), slope.atan())
    }

    fn stroke(
        &self,
        start: f32,
        end: f32,
        radius: f32,
        color: Color,
        context: &mut PaintContext<'_>,
    ) {
        if end - start < 0.001 {
            let (point, _) = self.sample(start);
            context.display_list.push(DrawCommand::FillEllipse {
                rect: Rect::new(point.x - radius, point.y - radius, radius * 2.0, radius * 2.0),
                color,
            });
            return;
        }
        if self.amplitude == 0.0 {
            paint_track(
                self.origin.x, self.origin.y, 2.0 * radius, start - radius, end + radius, color, context,
            );
            return;
        }

        let steps = ((end - start) / 2.0).ceil().clamp(2.0, 512.0) as usize;
        let at = |step| self.sample(start + (end - start) * step as f32 / steps as f32);
        let offset = |point: Point, angle: f32| {
            let (sin, cos) = angle.sin_cos();
            Point::new(point.x + radius * cos, point.y + radius * sin)
        };
        let mut points = Vec::with_capacity(2 * steps + 21);
        for step in 0..=steps {
            let (point, tangent) = at(step);
            points.push(offset(point, tangent - PI / 2.0));
        }
        let (last, tangent) = at(steps);
        points.extend((1..=10).map(|step| {
            offset(last, tangent - PI / 2.0 + PI * step as f32 / 10.0)
        }));
        for step in (0..steps).rev() {
            let (point, tangent) = at(step);
            points.push(offset(point, tangent + PI / 2.0));
        }
        let (first, tangent) = at(0);
        points.extend((1..10).map(|step| {
            offset(first, tangent + PI / 2.0 + PI * step as f32 / 10.0)
        }));
        context.display_list.push(DrawCommand::FillPolygon { points, color });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;

    #[test]
    fn material_linear_wave_has_the_specified_amplitude_and_wavelength() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let tokens = theme.progress_bar;
            let profile = tokens.linear_wave.unwrap();
            assert_eq!((profile.height, profile.wavelength, profile.indeterminate_wavelength), (10.0, 40.0, 20.0));
            for (value, is_wave) in [(0.1, false), (0.42, true), (0.95, false), (1.0, false)] {
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                paint(Rect::new(0.0, 0.0, 240.0, 20.0), tokens, profile,
                    (tokens.track, tokens.fill), Some(value), None,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
                let wave = list.commands().iter().find_map(|command| match command {
                    DrawCommand::FillPolygon { points, .. } => Some(points),
                    _ => None,
                });
                assert_eq!(wave.is_some(), is_wave);
                if let Some(points) = wave {
                    assert!(points.iter().all(|p| (4.99..=15.01).contains(&p.y)));
                    assert!(points.iter().any(|p| p.y <= 5.2));
                    assert!(points.iter().any(|p| p.y >= 14.8));
                    let active_end = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                    let track_start = list.commands().iter().find_map(|cmd| match cmd {
                        DrawCommand::FillRoundedRect { rect, color, .. } if *color == tokens.track => Some(rect.origin.x),
                        _ => None,
                    }).unwrap();
                    assert!((3.99..=4.15).contains(&(track_start - active_end)));
                }
                assert_eq!(list.commands().iter().any(|cmd| matches!(cmd, DrawCommand::FillEllipse { .. })), value < 1.0);
            }
        }
        assert!(Theme::LIGHT.progress_bar.linear_wave.is_none());
    }

    #[test]
    fn linear_wavy_indeterminate_paints_both_segments_without_a_stop() {
        let theme = Theme::MATERIAL_LIGHT;
        let tokens = theme.progress_bar;
        let mut list = DisplayList::new();
        let mut text = TextMeasurer::new();
        paint(Rect::new(0.0, 0.0, 240.0, 20.0), tokens, tokens.linear_wave.unwrap(),
            (tokens.track, tokens.fill), None, Some(Duration::from_millis(1100)),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
        let segments: Vec<_> = list.commands().iter().filter_map(|command| match command {
            DrawCommand::FillPolygon { points, color } if *color == tokens.fill => {
                Some(points.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), point| {
                    (left.min(point.x), right.max(point.x))
                }))
            }
            _ => None,
        }).collect();
        assert_eq!(segments.len(), 2);
        assert!(segments[0].1 < segments[1].0);
        assert!(!list.commands().iter().any(|cmd| matches!(cmd, DrawCommand::FillEllipse { .. })));
    }
}

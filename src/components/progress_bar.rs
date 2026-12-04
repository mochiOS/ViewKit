use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::geometry::{Rect, Size};
use crate::theme::{Color, ProgressBarTokens};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Rectangle, RectangleColor};

mod circular;
mod circular_wave;
mod motion;
mod stroke;
mod wave;

pub struct ProgressBar {
    value: Option<f32>,
    minimum: f32,
    maximum: f32,
    circular: bool,
    wavy: bool,
    enabled: bool,
    accessibility_label: Option<String>,
}

impl ProgressBar {
    pub fn new(value: f32) -> Self {
        Self {
            value: Some(value),
            minimum: 0.0,
            maximum: 1.0,
            circular: false,
            wavy: false,
            enabled: true,
            accessibility_label: None,
        }
    }

    /// Indicates ongoing work whose completion fraction is unknown.
    pub fn indeterminate() -> Self {
        Self { value: None, ..Self::new(0.0) }
    }

    /// Displays the same progress value and accessibility role as a ring.
    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    /// Requests a wave profile when the theme supplies one for this shape.
    pub fn wavy(mut self) -> Self {
        self.wavy = true;
        self
    }

    pub fn range(mut self, minimum: f32, maximum: f32) -> Self {
        if minimum.is_finite() && maximum.is_finite() && minimum != maximum {
            self.minimum = minimum.min(maximum);
            self.maximum = minimum.max(maximum);
        }
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    fn clamped_value(&self) -> Option<f32> {
        self.value.map(|value| {
            if value.is_finite() { value.clamp(self.minimum, self.maximum) } else { self.minimum }
        })
    }

    fn progress(&self, value: f32) -> f32 {
        let minimum = f64::from(self.minimum);
        ((f64::from(value) - minimum) / (f64::from(self.maximum) - minimum)) as f32
    }
}

impl View for ProgressBar {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let preferred = if self.circular {
            let profile = context.theme.progress_bar.circular;
            let diameter = profile.wave.filter(|_| self.wavy).map_or(profile.diameter, |wave| wave.diameter);
            Size::new(diameter, diameter)
        } else {
            Size::new(
                context.theme.layout.range_control_width,
                context.theme.layout.range_control_height,
            )
        };
        constraints.constrain(preferred)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        let tokens = context.theme.progress_bar;
        let track_color = if self.enabled {
            tokens.track
        } else {
            tokens.disabled_track
        };

        let fill_color = if self.enabled {
            tokens.fill
        } else {
            tokens.disabled_fill
        };

        let mut node = AccessibilityNode::new(AccessibilityRole::ProgressIndicator, bounds);
        node.label = self.accessibility_label.clone();
        let value = self.clamped_value();
        node.numeric_value = value;
        node.numeric_minimum = value.map(|_| self.minimum);
        node.numeric_maximum = value.map(|_| self.maximum);
        node.enabled = self.enabled;
        context.record_accessibility(node);

        let progress = value.map(|value| self.progress(value));
        let wave = tokens.linear_wave.filter(|_| self.wavy && !self.circular);
        let circular_wave = tokens.circular.wave.filter(|_| self.wavy && self.circular);
        let animate_wave = wave.is_some_and(|wave| {
            wave.cycle_ms > 0 && progress.is_some_and(|value| wave::is_wavy(wave, value))
        }) || circular_wave.is_some_and(|wave| {
            wave.cycle_ms > 0 && progress.is_some_and(|value| circular_wave::is_wavy(wave, value))
        });
        let elapsed = ((value.is_none() || animate_wave) && self.enabled
            && !context.theme.motion.fast.duration.is_zero())
            .then(|| animation_time(bounds, context));
        if let Some(profile) = circular_wave {
            circular_wave::paint(bounds, tokens.circular, profile, (track_color, fill_color), progress, elapsed, context);
            return;
        }
        if self.circular {
            circular::paint(bounds, tokens.circular, track_color, fill_color, progress, elapsed, context);
            return;
        }
        if let Some(profile) = wave {
            wave::paint(bounds, tokens, profile, (track_color, fill_color), progress, elapsed, context);
            return;
        }

        let track_height = tokens.track_height
            .unwrap_or(context.theme.layout.range_track_height)
            .min(bounds.size.height);
        let track = Rect::new(
            bounds.origin.x,
            bounds.origin.y + (bounds.size.height - track_height) / 2.0,
            bounds.size.width,
            track_height,
        );

        let Some(progress) = progress else {
            let segments = elapsed.map_or([(0.35, 0.65), (1.0, 1.0)], |elapsed| {
                motion::linear_segments(elapsed, tokens.linear_motion)
            });
            paint_indeterminate(track, tokens, track_color, fill_color, segments, context);
            return;
        };

        let fill_width = track.size.width * progress;
        let track_start = if tokens.track_gap > 0.0 {
            (fill_width + tokens.track_gap.min(fill_width)).min(track.size.width)
        } else {
            0.0
        };
        if track_start < track.size.width {
            Rectangle::new()
                .color(RectangleColor::Custom(track_color))
                .radius(tokens.radius)
                .paint(Rect::new(
                    track.origin.x + track_start,
                    track.origin.y,
                    track.size.width - track_start,
                    track.size.height,
                ), context);
        }

        if fill_width > 0.0 {
            Rectangle::new()
                .color(RectangleColor::Custom(fill_color))
                .radius(tokens.radius)
                .paint(
                    Rect::new(
                        track.origin.x,
                        track.origin.y,
                        fill_width,
                        track.size.height,
                    ),
                    context,
                );
        }

        let stop_size = tokens.stop_size.min(track.size.height).min(track.size.width);
        if stop_size > 0.0 {
            let inset = ((track.size.height - stop_size) / 2.0).min(track.size.width - stop_size);
            Rectangle::new()
                .color(RectangleColor::Custom(fill_color))
                .radius(tokens.radius)
                .paint(Rect::new(
                    track.origin.x + track.size.width - stop_size - inset,
                    track.origin.y + (track.size.height - stop_size) / 2.0,
                    stop_size,
                    stop_size,
                ), context);
        }
    }
}

fn animation_time(bounds: Rect, context: &mut PaintContext<'_>) -> Duration {
    // The phase persists across declarative view rebuilds.
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let now = Instant::now();
    let origin = *ORIGIN.get_or_init(|| now);
    context.request_redraw_in_at(bounds, now + Duration::from_millis(16));
    now.saturating_duration_since(origin)
}

fn paint_indeterminate(
    track: Rect,
    tokens: ProgressBarTokens,
    track_color: Color,
    fill_color: Color,
    segments: [(f32, f32); 2],
    context: &mut PaintContext<'_>,
) {
    let width = track.size.width;
    let paint_segment = |start, end, color, context: &mut PaintContext<'_>| {
        if end > start {
            Rectangle::new()
                .color(RectangleColor::Custom(color))
                .radius(tokens.radius)
                .paint(Rect::new(track.origin.x + start, track.origin.y, end - start, track.size.height), context);
        }
    };
    let mut track_start = 0.0_f32;
    for (start, end) in segments {
        if end > start {
            let (start, end) = (start * width, end * width);
            paint_segment(track_start, start - tokens.track_gap, track_color, context);
            paint_segment(start, end, fill_color, context);
            track_start = track_start.max(end + tokens.track_gap);
        }
    }
    paint_segment(track_start, width, track_color, context);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;

    #[test]
    fn circular_wave_reports_unknown_progress_and_respects_reduced_motion() {
        for reduced in [false, true] {
            let mut theme = Theme::MATERIAL_LIGHT;
            if reduced {
                theme.motion = theme.motion.reduced();
            }
            let bar = ProgressBar::indeterminate().circular().wavy().accessibility_label("Updating");
            let mut display = DisplayList::new();
            let mut text = TextMeasurer::new();
            let mut nodes = Vec::new();
            let mut redraw = crate::view::RedrawSchedule::new();
            let size = bar.measure(
                Constraints::loose(Size::new(80.0, 80.0)),
                &mut MeasureContext { theme: &theme, typography: &theme.typography, text_measurer: &mut text },
            );
            assert_eq!(size, Size::new(48.0, 48.0));
            bar.paint(Rect::new(0.0, 0.0, size.width, size.height),
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes).with_redraw_schedule(&mut redraw));
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].role, AccessibilityRole::ProgressIndicator);
            assert_eq!(nodes[0].label.as_deref(), Some("Updating"));
            assert_eq!(nodes[0].numeric_value, None);
            assert_eq!(redraw.deadline().is_some(), !reduced);
            assert_eq!(display.commands().len(), 2);
        }
    }

    #[test]
    fn linear_wave_honors_reduced_motion_with_determinate_semantics() {
        for reduced in [false, true] {
            let mut theme = Theme::MATERIAL_DARK;
            if reduced {
                theme.motion = theme.motion.reduced();
            }
            let mut display = DisplayList::new();
            let mut text = TextMeasurer::new();
            let mut redraw = crate::view::RedrawSchedule::new();
            let mut nodes = Vec::new();
            ProgressBar::new(0.42).wavy().paint(
                Rect::new(0.0, 0.0, 240.0, 20.0),
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_redraw_schedule(&mut redraw)
                    .with_accessibility_nodes(&mut nodes),
            );
            assert_eq!(nodes[0].numeric_value, Some(0.42));
            assert_eq!(redraw.deadline().is_some(), !reduced);
            assert!(display.commands().iter().any(|cmd| matches!(cmd, DrawCommand::FillPolygon { .. })));
        }
    }

    #[test]
    fn material_circular_progress_uses_a_centered_ring_and_gapped_track() {
        let bounds = Rect::new(0.0, 0.0, 80.0, 40.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for (value, expected_colors) in [
                (0.0, vec![theme.progress_bar.track]),
                (25.0, vec![theme.progress_bar.track, theme.progress_bar.fill]),
                (100.0, vec![theme.progress_bar.fill]),
            ] {
                let bar = ProgressBar::new(value).range(0.0, 100.0).circular();
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                let mut nodes = Vec::new();
                assert_eq!(bar.measure(
                    Constraints::loose(Size::new(100.0, 100.0)),
                    &mut MeasureContext { theme: &theme, typography: &theme.typography, text_measurer: &mut text },
                ), Size::new(40.0, 40.0));
                bar.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes));

                let colors: Vec<_> = list.commands().iter().map(|command| match command {
                    DrawCommand::StrokeEllipse { rect, color, width } => {
                        assert_eq!((*rect, *width), (Rect::new(22.0, 2.0, 36.0, 36.0), 4.0));
                        *color
                    }
                    DrawCommand::FillPolygon { points, color } => {
                        assert_eq!(value, 25.0);
                        assert!(points.iter().all(|p| (19.99..=60.01).contains(&p.x) && (-0.01..=40.01).contains(&p.y)));
                        // The unfilled ends leave visible spacing around the
                        // active quadrant's 12 and 3 o'clock endpoints.
                        if *color == theme.progress_bar.track {
                            for (x, y) in [(40.0, 2.0), (58.0, 20.0)] {
                                let distance = points.iter().map(|p| (p.x - x).hypot(p.y - y))
                                    .fold(f32::INFINITY, f32::min);
                                assert!((4.9..=5.3).contains(&distance), "Track gap was {distance}");
                            }
                        }
                        *color
                    }
                    command => panic!("Unexpected progress command: {command:?}"),
                }).collect();
                assert_eq!(colors, expected_colors);
                assert_eq!(nodes[0].role, AccessibilityRole::ProgressIndicator);
                assert_eq!(nodes[0].numeric_value, Some(value));
            }
        }
    }

    #[test]
    fn circular_indeterminate_progress_keeps_its_role_without_a_false_value() {
        for enabled in [false, true] {
            for is_reduced in [false, true] {
                let mut theme = Theme::MATERIAL_DARK;
                if is_reduced {
                    theme.motion = theme.motion.reduced();
                }
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                let mut nodes = Vec::new();
                let mut redraw = crate::view::RedrawSchedule::new();
                ProgressBar::indeterminate().circular().enabled(enabled)
                    .accessibility_label("Loading files")
                    .paint(Rect::new(0.0, 0.0, 24.0, 24.0),
                        &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                            .with_accessibility_nodes(&mut nodes)
                            .with_redraw_schedule(&mut redraw));
                assert_eq!(redraw.deadline().is_some(), enabled && !is_reduced);
                assert_eq!(nodes.len(), 1);
                assert_eq!(nodes[0].role, AccessibilityRole::ProgressIndicator);
                assert_eq!(nodes[0].label.as_deref(), Some("Loading files"));
                assert_eq!(nodes[0].enabled, enabled);
                assert_eq!((nodes[0].numeric_minimum, nodes[0].numeric_maximum, nodes[0].numeric_value), (None, None, None));
                assert!(matches!(list.commands(), [DrawCommand::FillPolygon { .. }] | [DrawCommand::FillEllipse { .. }]));
            }
        }
    }

    #[test]
    fn material_linear_progress_separates_the_track_and_marks_the_endpoint() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let mut display = DisplayList::new();
            let mut text = TextMeasurer::new();
            let mut nodes = Vec::new();
            let bounds = Rect::new(10.0, 20.0, 100.0, 20.0);
            ProgressBar::new(50.0)
                .range(0.0, 100.0)
                .accessibility_label("Installation")
                .paint(bounds, &mut PaintContext::new(
                    &mut display, &theme, &theme.typography, &mut text,
                ).with_accessibility_nodes(&mut nodes));

            let rects: Vec<_> = display.commands().iter().filter_map(|command| match command {
                DrawCommand::FillRoundedRect { rect, color, .. } => Some((*rect, *color)),
                _ => None,
            }).collect();
            assert_eq!(rects, [
                (Rect::new(64.0, 28.0, 46.0, 4.0), theme.progress_bar.track),
                (Rect::new(10.0, 28.0, 50.0, 4.0), theme.progress_bar.fill),
                (Rect::new(106.0, 28.0, 4.0, 4.0), theme.progress_bar.fill),
            ]);
            assert_eq!(nodes[0].role, AccessibilityRole::ProgressIndicator);
            assert_eq!(nodes[0].numeric_value, Some(50.0));
            assert_eq!(nodes[0].numeric_maximum, Some(100.0));
        }
    }

    #[test]
    fn extreme_and_invalid_progress_values_remain_bounded() {
        let fraction = |bar: ProgressBar| bar.progress(bar.clamped_value().unwrap());
        assert_eq!(fraction(ProgressBar::new(0.0).range(-f32::MAX, f32::MAX)), 0.5);
        assert_eq!(fraction(ProgressBar::new(f32::NAN)), 0.0);
        assert_eq!(fraction(ProgressBar::new(2.0)), 1.0);
    }

    #[test]
    fn material_progress_mode_changes_keep_size_and_report_only_measured_values() {
        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let regular_motion = theme.motion;
            for reduced in [false, true] {
                theme.motion = if reduced {
                    regular_motion.reduced()
                } else {
                    regular_motion
                };
                for (circular, wavy) in [(false, false), (true, false), (false, true), (true, true)] {
                    let mut text = TextMeasurer::new();
                    let mut initial_size = None;
                    for value in [None, Some(0.42), Some(1.0), None] {
                        let mut indicator = value
                            .map_or_else(ProgressBar::indeterminate, ProgressBar::new)
                            .accessibility_label("Installing update");
                        if circular {
                            indicator = indicator.circular();
                        }
                        if wavy {
                            indicator = indicator.wavy();
                        }
                        let size = indicator.measure(
                            Constraints::loose(Size::new(240.0, 80.0)),
                            &mut MeasureContext {
                                theme: &theme,
                                typography: &theme.typography,
                                text_measurer: &mut text,
                            },
                        );
                        assert_eq!(size, *initial_size.get_or_insert(size));
                        let bounds = Rect::new(10.0, 8.0, size.width, size.height);
                        let mut display = DisplayList::new();
                        let mut redraw = crate::view::RedrawSchedule::new();
                        let mut nodes = Vec::new();
                        indicator.paint(
                            bounds,
                            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                                .with_redraw_schedule(&mut redraw)
                                .with_accessibility_nodes(&mut nodes),
                        );
                        let [node] = nodes.as_slice() else {
                            panic!("Expected one progress indicator");
                        };
                        assert_eq!(node.bounds, bounds);
                        assert_eq!(node.role, AccessibilityRole::ProgressIndicator);
                        assert_eq!(node.label.as_deref(), Some("Installing update"));
                        assert_eq!(node.numeric_value, value);
                        assert_eq!(node.numeric_minimum, value.map(|_| 0.0));
                        assert_eq!(node.numeric_maximum, value.map(|_| 1.0));
                        assert_eq!(
                            redraw.deadline().is_some(),
                            !reduced && (value.is_none() || wavy && value == Some(0.42)),
                        );
                        assert!(!display.commands().is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn indeterminate_progress_paints_two_moving_segments_with_clear_track_gaps() {
        let profile = Theme::MATERIAL_LIGHT.progress_bar.linear_motion;
        let phase = |ms| motion::linear_segments(Duration::from_millis(ms), profile);
        assert_eq!(phase(0), phase(1750));
        assert_eq!(phase(100)[0], (0.0, 0.0));
        assert!(phase(500)[1].0 < phase(500)[1].1);
        let segments = phase(1100);
        assert!(segments[0].0 < segments[0].1 && segments[0].1 < segments[1].0);
        assert!(segments[1].0 < segments[1].1);
        for ms in 0..1750 {
            let [(a, b), (c, d)] = phase(ms);
            assert!([a, b, c, d].into_iter().all(|edge| (0.0..=1.0).contains(&edge)));
            assert!(a <= b && c <= d);
            assert!(a == b || c == d || b <= c);
        }

        let theme = Theme::MATERIAL_LIGHT;
        let mut display = DisplayList::new();
        let mut text = TextMeasurer::new();
        paint_indeterminate(
            Rect::new(0.0, 0.0, 100.0, 4.0),
            theme.progress_bar,
            theme.progress_bar.track,
            theme.progress_bar.fill,
            [(0.2, 0.3), (0.7, 0.8)],
            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
        );
        let segments: Vec<_> = display.commands().iter().filter_map(|command| match command {
            DrawCommand::FillRoundedRect { rect, .. } => Some((rect.origin.x.round(), rect.size.width.round())),
            _ => None,
        }).collect();
        assert_eq!(segments, [(0.0, 16.0), (20.0, 10.0), (34.0, 32.0), (70.0, 10.0), (84.0, 16.0)]);
    }

    #[test]
    fn reduced_motion_indeterminate_progress_has_no_numeric_accessibility_value() {
        let mut theme = Theme::MATERIAL_DARK;
        theme.motion = theme.motion.reduced();
        let mut display = DisplayList::new();
        let mut text = TextMeasurer::new();
        let mut nodes = Vec::new();
        let mut redraw = crate::view::RedrawSchedule::new();
        let bounds = Rect::new(0.0, 0.0, 100.0, 20.0);
        ProgressBar::indeterminate()
            .accessibility_label("Checking for updates")
            .paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes)
                .with_redraw_schedule(&mut redraw));
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].role, AccessibilityRole::ProgressIndicator);
        assert_eq!(nodes[0].label.as_deref(), Some("Checking for updates"));
        assert_eq!((nodes[0].numeric_value, nodes[0].numeric_minimum, nodes[0].numeric_maximum), (None, None, None));
        assert!(redraw.deadline().is_none());
        assert!(display.commands().iter().any(|command| matches!(command,
            DrawCommand::FillRoundedRect { rect, color, .. }
            if *color == theme.progress_bar.fill && (rect.origin.x - 35.0).abs() < 0.01
                && (rect.size.width - 30.0).abs() < 0.01)));
    }
}

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::geometry::{Rect, Size};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Rectangle, RectangleColor};

pub struct ProgressBar {
    value: f32,
    minimum: f32,
    maximum: f32,
    enabled: bool,
    accessibility_label: Option<String>,
}

impl ProgressBar {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            minimum: 0.0,
            maximum: 1.0,
            enabled: true,
            accessibility_label: None,
        }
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

    fn clamped_value(&self) -> f32 {
        if self.value.is_finite() {
            self.value.clamp(self.minimum, self.maximum)
        } else {
            self.minimum
        }
    }

    fn progress(&self) -> f32 {
        let minimum = f64::from(self.minimum);
        ((f64::from(self.clamped_value()) - minimum) / (f64::from(self.maximum) - minimum)) as f32
    }
}

impl View for ProgressBar {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(Size::new(
            context.theme.layout.range_control_width,
            context.theme.layout.range_control_height,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        let tokens = context.theme.progress_bar;
        let track_height = tokens.track_height
            .unwrap_or(context.theme.layout.range_track_height)
            .min(bounds.size.height);
        let track = Rect::new(
            bounds.origin.x,
            bounds.origin.y + (bounds.size.height - track_height) / 2.0,
            bounds.size.width,
            track_height,
        );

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
        node.numeric_value = Some(self.clamped_value());
        node.numeric_minimum = Some(self.minimum);
        node.numeric_maximum = Some(self.maximum);
        node.enabled = self.enabled;
        context.record_accessibility(node);

        let fill_width = track.size.width * self.progress();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;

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
        assert_eq!(ProgressBar::new(0.0).range(-f32::MAX, f32::MAX).progress(), 0.5);
        assert_eq!(ProgressBar::new(f32::NAN).progress(), 0.0);
        assert_eq!(ProgressBar::new(2.0).progress(), 1.0);
    }
}

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::geometry::{Rect, Size};
use crate::theme::{Color, CornerRadius, Theme};
use crate::typography::TextAlignment;
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Rectangle, RectangleColor, Text};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Error,
}

pub struct Badge {
    label: String,
    tone: BadgeTone,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            tone: BadgeTone::Neutral,
        }
    }

    pub fn tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    fn colors(&self, context: &PaintContext<'_>) -> (Color, Color) {
        let recipe = context.theme.badge;
        match self.tone {
            BadgeTone::Neutral => (recipe.neutral_background, recipe.neutral_foreground),
            BadgeTone::Accent => (recipe.accent_background, recipe.accent_foreground),
            BadgeTone::Success => (recipe.success_background, recipe.semantic_foreground),
            BadgeTone::Warning => (recipe.warning_background, recipe.semantic_foreground),
            BadgeTone::Error => (recipe.error_background, recipe.semantic_foreground),
        }
    }
}

impl View for Badge {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let measured = Text::caption(self.label.as_str())
            .measure_unbounded_with_typography(context.text_measurer, context.typography);

        let horizontal = context.theme.badge.horizontal_padding * 2.0;
        let height =
            context.typography.caption.line_height + context.theme.badge.vertical_padding * 2.0;
        constraints.constrain(Size::new((measured.width + horizontal).max(height), height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        let (background, foreground) = self.colors(context);
        let mut node = AccessibilityNode::new(AccessibilityRole::Status, bounds);
        node.label = Some(self.label.clone());
        context.record_accessibility(node);

        Rectangle::new()
            .color(RectangleColor::Custom(background))
            .radius(context.theme.badge.radius)
            .paint(bounds, context);

        let line_height = context.typography.caption.line_height;
        Text::caption(self.label.clone())
            .accessibility_hidden(true)
            .alignment(TextAlignment::Center)
            .color(foreground)
            .paint(
                Rect::new(
                    bounds.origin.x,
                    bounds.origin.y + context.theme.badge.vertical_padding,
                    bounds.size.width,
                    line_height,
                ),
                context,
            );
    }
}

/// A passive status dot or counter. Supply a localized description containing
/// the full count, even when the visible count uses a compact form.
#[derive(Clone)]
pub struct NotificationBadge {
    description: String,
    count: Option<usize>,
    accessibility_hidden: bool,
}

impl NotificationBadge {
    pub fn dot(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            count: None,
            accessibility_hidden: false,
        }
    }

    pub fn count(count: usize, description: impl Into<String>) -> Self {
        Self {
            count: Some(count),
            ..Self::dot(description)
        }
    }

    /// Suppresses a duplicate accessibility node when the parent names the state.
    pub fn accessibility_hidden(mut self, hidden: bool) -> Self {
        self.accessibility_hidden = hidden;
        self
    }

    pub(super) fn description(&self) -> &str {
        &self.description
    }

    fn label(&self, theme: &Theme) -> Option<Text> {
        let count = self.count?;
        let Some(tokens) = theme.badge.notification else {
            return Some(
                Text::caption(count.to_string())
                    .accessibility_hidden(true)
                    .single_line(true)
                    .color(theme.colors.text_secondary),
            );
        };
        let label = if count > 99 {
            "99+".into()
        } else {
            count.to_string()
        };
        Some(
            Text::caption(label)
                .accessibility_hidden(true)
                .alignment(TextAlignment::Center)
                .single_line(true)
                .font_size(tokens.label.font_size)
                .line_height(tokens.label.line_height)
                .weight(tokens.label.font_weight)
                .color(tokens.foreground),
        )
    }
}

impl View for NotificationBadge {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.badge.notification;
        if let Some(label) = self.label(context.theme) {
            let size = label.measure(
                Constraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
                context,
            );
            let (minimum, padding) = tokens.map_or((0.0, 0.0), |tokens| {
                (tokens.count_minimum, tokens.count_padding)
            });
            let height = size.height.max(minimum);
            return constraints.constrain(Size::new(
                (size.width.ceil() + padding * 2.0).max(if minimum > 0.0 { height } else { 0.0 }),
                height,
            ));
        }
        let diameter = tokens.map_or(context.theme.layout.status_marker_size, |tokens| {
            tokens.dot_diameter
        });
        constraints.constrain(Size::new(diameter, diameter))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.is_empty() {
            return;
        }
        let size = self.measure(
            Constraints::loose(bounds.size),
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
        );
        let mut frame = Rect::new(
            bounds.origin.x + (bounds.size.width - size.width) * 0.5,
            bounds.origin.y + (bounds.size.height - size.height) * 0.5,
            size.width,
            size.height,
        );
        if self.count.is_none() {
            let diameter = size.width.min(size.height);
            frame = Rect::new(
                bounds.origin.x + (bounds.size.width - diameter) * 0.5,
                bounds.origin.y + (bounds.size.height - diameter) * 0.5,
                diameter,
                diameter,
            );
        }
        if !self.accessibility_hidden {
            let mut node = AccessibilityNode::new(AccessibilityRole::Status, frame);
            node.label = Some(self.description.clone());
            context.record_accessibility(node);
        }

        let tokens = context.theme.badge.notification;
        if let Some(tokens) = tokens {
            Rectangle::new()
                .color(RectangleColor::Custom(tokens.background))
                .radius(tokens.radius)
                .paint(frame, context);
        } else if self.count.is_none() {
            Rectangle::new()
                .color(RectangleColor::Custom(context.theme.list.status_marker))
                .radius(CornerRadius::Full)
                .paint(frame, context);
        }

        if let Some(label) = self.label(context.theme) {
            let inset = tokens
                .map_or(0.0, |tokens| tokens.count_padding)
                .min(frame.size.width * 0.5);
            label.paint(
                Rect::new(
                    frame.origin.x + inset,
                    frame.origin.y,
                    frame.size.width - inset * 2.0,
                    frame.size.height,
                ),
                context,
            );
        }
    }
}

#[cfg(test)]
mod notification_tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::typography::TextMeasurer;

    fn capture(
        badge: NotificationBadge,
        theme: &Theme,
        scale: f32,
    ) -> (Size, DisplayList, Vec<AccessibilityNode>) {
        let mut fonts = TextMeasurer::new();
        fonts.set_font_scale(scale);
        let size = badge.measure(
            Constraints::loose(Size::new(160.0, 80.0)),
            &mut MeasureContext {
                theme,
                typography: &theme.typography,
                text_measurer: &mut fonts,
            },
        );
        let mut display = DisplayList::new();
        let mut nodes = Vec::new();
        badge.paint(
            Rect::new(3.0, 4.0, size.width, size.height),
            &mut PaintContext::new(&mut display, theme, &theme.typography, &mut fonts)
                .with_accessibility_nodes(&mut nodes),
        );
        (size, display, nodes)
    }

    #[test]
    fn material_notification_badges_use_paired_roles_and_default_dimensions() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let tokens = theme.badge.notification.unwrap();
            assert_eq!(tokens.background, theme.colors.destructive);
            assert!(tokens.background.contrast_ratio(tokens.foreground) >= 4.5);
            assert_eq!(tokens.radius, CornerRadius::Full);
            let (size, display, nodes) = capture(NotificationBadge::dot("Unread"), &theme, 1.0);
            assert_eq!(size, Size::new(6.0, 6.0));
            assert_eq!(nodes[0].label.as_deref(), Some("Unread"));
            assert!(!nodes[0].focusable);
            assert!(display.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedRect { color, .. } if *color == tokens.background)));
            let (size, display, _) = capture(NotificationBadge::count(2, "2 unread"), &theme, 1.0);
            assert_eq!(size, Size::new(16.0, 16.0));
            assert!(display.commands().iter().any(|draw| matches!(draw, DrawCommand::DrawText { command }
                if command.text == "2" && command.color == tokens.foreground && command.font_size == 11.0)));
        }
    }

    #[test]
    fn scaled_badge_exposes_the_full_count_and_keeps_its_visible_label_inside() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let (size, display, nodes) = capture(
                NotificationBadge::count(214, "未読214件"),
                &theme,
                24.0 / 13.0,
            );
            let text = display
                .commands()
                .iter()
                .find_map(|draw| match draw {
                    DrawCommand::DrawText { command } => Some(command),
                    _ => None,
                })
                .expect("visible count");
            assert_eq!(text.text, "99+");
            assert!(size.height >= text.line_height && size.width > size.height);
            assert!(text.bounds.origin.x + text.bounds.size.width <= 3.0 + size.width);
            assert!(text.bounds.origin.y + text.bounds.size.height <= 4.0 + size.height);
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].role, AccessibilityRole::Status);
            assert_eq!(nodes[0].label.as_deref(), Some("未読214件"));
            let (_, _, nodes) = capture(
                NotificationBadge::dot("Unread").accessibility_hidden(true),
                &theme,
                1.0,
            );
            assert!(nodes.is_empty());
        }
    }
}

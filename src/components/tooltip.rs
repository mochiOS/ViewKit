use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{BorderStyle, Rectangle, RectangleColor, Text};

pub struct Tooltip {
    label: String,
}

impl Tooltip {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

impl View for Tooltip {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.tooltip;
        let width = constraints.maximum.width.min(tokens.maximum_width);
        let label = Text::caption(self.label.as_str()).measure(
            Constraints::loose(Size::new(
                (width - tokens.horizontal_padding * 2.0).max(0.0),
                f32::INFINITY,
            )),
            context,
        );
        constraints.constrain(Size::new(
            (label.width + tokens.horizontal_padding * 2.0)
                .max(tokens.minimum_width)
                .min(width),
            (label.height + tokens.vertical_padding * 2.0).max(tokens.minimum_height),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.tooltip.background))
            .radius(context.theme.tooltip.radius)
            .shadow(context.theme.tooltip.shadow)
            .border(BorderStyle::custom(
                context.theme.tooltip.border,
                context.theme.tooltip.stroke_width,
            ))
            .paint(bounds, context);

        let mut node = AccessibilityNode::new(AccessibilityRole::Tooltip, bounds);
        node.label = Some(self.label.clone());
        context.record_accessibility(node);

        let tokens = context.theme.tooltip;
        let horizontal = tokens.horizontal_padding.min(bounds.size.width * 0.5);
        let vertical = tokens.vertical_padding.min(bounds.size.height * 0.5);
        let inner = Rect::new(
            bounds.origin.x + horizontal,
            bounds.origin.y + vertical,
            bounds.size.width - horizontal * 2.0,
            bounds.size.height - vertical * 2.0,
        );
        if inner.is_empty() {
            return;
        }
        let label = Text::caption(self.label.as_str())
            .accessibility_hidden(true)
            .color(tokens.foreground);
        let text = label.measure(
            Constraints::loose(inner.size),
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
        );
        let text_bounds = Rect::new(
            inner.origin.x,
            inner.origin.y + (inner.size.height - text.height) * 0.5,
            inner.size.width,
            text.height,
        );
        context.display_list.push(DrawCommand::PushClip { rect: inner });
        label.paint(text_bounds, context);
        context.display_list.push(DrawCommand::PopClip);
    }

    fn handle_event(
        &self,
        _bounds: Rect,
        _event: &ViewEvent,
        _context: &mut EventContext<'_>,
    ) -> EventResult {
        EventResult::Ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn material_plain_tooltip_dimensions_use_provider_tokens() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let mut fonts = TextMeasurer::new();
            let mut context = MeasureContext {
                theme: &theme,
                typography: &theme.typography,
                text_measurer: &mut fonts,
            };
            assert_eq!(theme.tooltip.radius, crate::theme::CornerRadius::Custom(4.0));
            assert_eq!(theme.tooltip.stroke_width, 0.0);
            assert_eq!(
                Tooltip::new("A").measure(Constraints::loose(Size::new(640.0, 600.0)), &mut context),
                Size::new(40.0, 24.0),
            );
            let size = Tooltip::new("A precise label with several words ".repeat(9))
                .measure(Constraints::loose(Size::new(640.0, 600.0)), &mut context);
            assert!(size.width <= 320.0 && size.width >= 260.0);
            assert!(size.height > 24.0);
        }
    }

    #[test]
    fn tooltip_paints_full_scaled_labels_inside_its_measurement() {
        use crate::draw_command::DisplayList;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK, Theme::LIGHT] {
            for label in [
                "Switch to the previous application in the workspace",
                "ワークスペースの前のアプリケーションに切り替えます",
            ] {
                let view = Tooltip::new(label);
                let mut fonts = TextMeasurer::new();
                fonts.set_font_scale(24.0 / 13.0);
                let mut measure = MeasureContext {
                    theme: &theme,
                    typography: &theme.typography,
                    text_measurer: &mut fonts,
                };
                let size = view.measure(Constraints::loose(Size::new(155.0, 600.0)), &mut measure);
                let bounds = Rect::new(5.0, 10.0, size.width, size.height);
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                view.paint(
                    bounds,
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut fonts)
                        .with_accessibility_nodes(&mut nodes),
                );
                let text = display.commands().iter().find_map(|item| match item {
                    DrawCommand::DrawText { command } => Some(command),
                    _ => None,
                }).expect("full tooltip text");
                assert_eq!(text.text, label);
                assert_eq!(text.color, theme.tooltip.foreground);
                assert!(text.bounds.size.height >= text.line_height * 2.0);
                assert!(text.bounds.origin.y >= bounds.origin.y + theme.tooltip.vertical_padding);
                assert!(text.bounds.origin.y + text.bounds.size.height <= bounds.origin.y + size.height);
                assert!(text.bounds.origin.x + text.bounds.size.width <= bounds.origin.x + size.width);
                assert_eq!(nodes.len(), 1);
                assert_eq!(nodes[0].role, AccessibilityRole::Tooltip);
                assert_eq!(nodes[0].label.as_deref(), Some(label));
                assert!(!nodes[0].focusable);
            }
        }
    }

    #[test]
    fn tooltip_fits_optically_scaled_latin_text() {
        let mut text_measurer = TextMeasurer::new();
        let mut context = MeasureContext {
            theme: &Theme::LIGHT,
            typography: &Typography::DEFAULT,
            text_measurer: &mut text_measurer,
        };

        assert_eq!(
            Tooltip::new("Tooltip").measure(
                Constraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
                &mut context,
            ),
            Size::new(59.0, 24.0),
        );
    }
}

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Button, ButtonStyle, Rectangle, RectangleColor, Text};

/// An unintrusive status surface. The owner controls when a message is removed.
pub struct Snackbar {
    message: String,
    action: Option<Button>,
}

struct Layout {
    height: f32,
    message: Rect,
    action: Rect,
}

impl Snackbar {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), action: None }
    }

    pub fn action(mut self, button: Button) -> Self {
        self.action = Some(button.style(ButtonStyle::Ghost).toolbar());
        self
    }

    fn message_view(&self) -> Text {
        Text::body(self.message.as_str()).accessibility_hidden(true)
    }

    fn action_size(&self, width: f32, context: &mut MeasureContext<'_>) -> Size {
        self.action.as_ref().map_or(Size::new(0.0, 0.0), |button| {
            button.measure(Constraints::loose(Size::new(width, f32::INFINITY)), context)
        })
    }

    fn layout(&self, width: f32, context: &mut MeasureContext<'_>) -> Layout {
        let tokens = context.theme.snackbar;
        let inset = tokens.horizontal_padding.min(width / 2.0);
        let inner_width = width - 2.0 * inset;
        let action = self.action_size(inner_width, context);
        let gap = if self.action.is_some() { context.theme.spacing.small } else { 0.0 };
        let text = self.message_view();
        let line_height = context.typography.body.line_height;
        let inline_width = (inner_width - action.width - gap).max(0.0);
        let inline = text.measure(Constraints::loose(Size::new(inline_width, f32::INFINITY)), context);
        let stacked = self.action.is_some() && (inline_width < line_height || inline.height > 2.0 * line_height);
        let (message, message_width) = if stacked {
            (text.measure(Constraints::loose(Size::new(inner_width, f32::INFINITY)), context), inner_width)
        } else {
            (inline, inline_width)
        };
        let content_height = if stacked { message.height + gap + action.height } else { message.height.max(action.height) };
        let minimum = if message.height > line_height { tokens.multiline_height } else { tokens.minimum_height };
        let height = (content_height + 2.0 * tokens.vertical_padding).max(minimum);
        let message_y = if stacked { (height - content_height) / 2.0 } else { (height - message.height) / 2.0 };
        let action_y = if stacked { message_y + message.height + gap } else { (height - action.height) / 2.0 };
        Layout {
            height,
            message: Rect::new(inset, message_y, message_width, message.height),
            action: Rect::new(width - inset - action.width, action_y, action.width, action.height),
        }
    }
}

impl View for Snackbar {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.snackbar;
        let message = self.message_view().measure_unbounded_with_typography(context.text_measurer, context.typography);
        let action = self.action_size(tokens.maximum_width, context);
        let gap = if self.action.is_some() { context.theme.spacing.small } else { 0.0 };
        let natural_width = message.width + action.width + gap + 2.0 * tokens.horizontal_padding;
        let width = constraints.constrain(Size::new(natural_width.min(tokens.maximum_width), 0.0)).width;
        constraints.constrain(Size::new(width, self.layout(width, context).height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let tokens = context.theme.snackbar;
        let width = bounds.size.width.min(tokens.maximum_width);
        if width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        let layout = self.layout(width, &mut MeasureContext {
            theme: context.theme,
            typography: context.typography,
            text_measurer: context.text_measurer,
        });
        let bounds = Rect::new(bounds.origin.x + (bounds.size.width - width) / 2.0, bounds.origin.y,
            width, bounds.size.height);
        Rectangle::new().color(RectangleColor::Custom(tokens.background))
            .radius(tokens.radius).shadow(tokens.shadow).paint(bounds, context);
        context.display_list.push(DrawCommand::PushClip { rect: bounds });
        let message = absolute(bounds, layout.message);
        if let Some(visible) = message.intersection(bounds) {
            let mut node = AccessibilityNode::new(AccessibilityRole::Status, visible);
            node.label = Some(self.message.clone());
            context.record_accessibility(node);
            self.message_view().color(tokens.foreground).paint(message, context);
        }
        if let (Some(action), Some(target)) = (&self.action, absolute(bounds, layout.action).intersection(bounds)) {
            context.with_control_surface(tokens.background, |context| {
                context.with_control_foreground(tokens.action, |context| {
                    action.paint(target, context);
                });
            });
        }
        context.display_list.push(DrawCommand::PopClip);
    }

    fn handle_event(&self, bounds: Rect, event: &ViewEvent, context: &mut EventContext<'_>) -> EventResult {
        let Some(action) = &self.action else { return EventResult::Ignored };
        let width = bounds.size.width.min(context.theme().snackbar.maximum_width);
        let layout = self.layout(width, &mut context.measure_context());
        let frame = Rect::new(bounds.origin.x + (bounds.size.width - width) / 2.0, bounds.origin.y,
            width, bounds.size.height);
        let Some(action_bounds) = absolute(frame, layout.action).intersection(frame) else { return EventResult::Ignored };
        action.handle_event(action_bounds, event, context)
    }
}

fn absolute(parent: Rect, child: Rect) -> Rect {
    Rect::new(parent.origin.x + child.origin.x, parent.origin.y + child.origin.y,
        child.size.width, child.size.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::geometry::Point;
    use crate::platform::{Key, PointerButton};
    use crate::theme::{Color, Theme};
    use crate::typography::TextMeasurer;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn snackbar_uses_inverse_roles_and_wraps_message_and_action_without_collision() {
        let message = "変更を保存できませんでした。アクセス権を確認してから、もう一度操作してください。";
        let surface = Snackbar::new(message).action(Button::new("閉じる"));
        let mut text = TextMeasurer::new();
        let themes = [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK, Theme::LIGHT, Theme::DARK,
            Theme::MATERIAL_LIGHT.with_accent(Color::rgb(40, 45, 50)),
            Theme::MATERIAL_DARK.with_accent(Color::rgb(200, 220, 246))];
        for theme in themes {
            let tokens = theme.snackbar;
            assert_eq!(tokens.background, theme.shell.inverse_surface.with_alpha(255));
            assert!(tokens.foreground.contrast_ratio(tokens.background) >= 4.5);
            assert!(tokens.action.contrast_ratio(tokens.background) >= 4.5);

            let mut context = MeasureContext { theme: &theme, typography: &theme.typography, text_measurer: &mut text };
            let wide = surface.layout(600.0, &mut context);
            let narrow = surface.layout(168.0, &mut context);
            assert!(wide.action.origin.x >= wide.message.origin.x + wide.message.size.width);
            assert!(narrow.action.origin.y >= narrow.message.origin.y + narrow.message.size.height);
            assert!(narrow.height > wide.height);

            let bounds = Rect::new(10.0, 40.0, 168.0, narrow.height);
            let mut list = DisplayList::new();
            let mut nodes = Vec::new();
            surface.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes));
            assert!(list.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedRect { rect, color, .. } if *rect == bounds && *color == tokens.background)));
            assert_eq!(nodes.len(), 2);
            assert_eq!(nodes[0].role, AccessibilityRole::Status);
            assert_eq!(nodes[0].label.as_deref(), Some(message));
            assert!(!nodes[0].focusable);
            assert_eq!(nodes[1].label.as_deref(), Some("閉じる"));
            assert_eq!(nodes[1].bounds, absolute(bounds, narrow.action));
        }
    }

    #[test]
    fn status_action_dispatch_matches_accessibility_bounds_for_keyboard_and_pointer() {
        let invoked = Rc::new(Cell::new(0));
        let count = Rc::clone(&invoked);
        let view = Snackbar::new("Preferences could not be saved.").action(
            Button::new("Dismiss").on_click(move || count.set(count.get() + 1)),
        );
        let theme = Theme::MATERIAL_DARK;
        let mut text = TextMeasurer::new();
        let bounds = Rect::new(30.0, 44.0, 360.0, 48.0);
        let mut list = DisplayList::new();
        let mut nodes = Vec::new();
        view.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
            .with_accessibility_nodes(&mut nodes));
        let action = nodes[1].bounds;
        let position = Point::new(action.origin.x + action.size.width / 2.0, action.origin.y + action.size.height / 2.0);
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);

        view.handle_event(bounds, &ViewEvent::PointerPressed { position, button: PointerButton::Primary }, &mut context);
        view.handle_event(bounds, &ViewEvent::PointerReleased { position, button: PointerButton::Primary }, &mut context);
        assert_eq!(invoked.get(), 1);
        view.handle_event(bounds, &ViewEvent::KeyboardFocusRequested { bounds: Some(action) }, &mut context);
        view.handle_event(bounds, &ViewEvent::KeyPressed { key: Key::Enter, modifiers: Default::default() }, &mut context);
        assert_eq!(invoked.get(), 2);
    }
}

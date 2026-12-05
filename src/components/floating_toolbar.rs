//! Contextual actions in a floating horizontal or vertical surface.
use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    view::{Constraints, MeasureContext, PaintContext, View},
};

use super::{Rectangle, RectangleColor};

/// Color treatment for a floating toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingToolbarStyle {
    #[default]
    Standard,
    Vibrant,
}

/// Place this surface over content using the parent layout. The toolbar owns
/// its surface and insets, and the child arranges its actions.
pub struct FloatingToolbar<Content> {
    content: Content,
    vertical: bool,
    style: FloatingToolbarStyle,
}

impl<Content: View> FloatingToolbar<Content> {
    pub fn horizontal(content: Content) -> Self {
        Self {
            content,
            vertical: false,
            style: FloatingToolbarStyle::Standard,
        }
    }

    pub fn vertical(content: Content) -> Self {
        Self {
            vertical: true,
            ..Self::horizontal(content)
        }
    }

    pub fn style(mut self, style: FloatingToolbarStyle) -> Self {
        self.style = style;
        self
    }

    fn child_bounds(&self, bounds: Rect, context: &mut MeasureContext<'_>) -> Rect {
        let theme = context.theme;
        let tokens = theme.design_system.floating_toolbar(theme, self.style);
        let inset = tokens
            .padding
            .min(bounds.size.width.min(bounds.size.height) * 0.5);
        let available = Rect::new(
            bounds.origin.x + inset,
            bounds.origin.y + inset,
            bounds.size.width - inset * 2.0,
            bounds.size.height - inset * 2.0,
        );
        let child = self
            .content
            .measure(Constraints::loose(available.size), context);
        Rect::new(
            available.origin.x + (available.size.width - child.width) * 0.5,
            available.origin.y + (available.size.height - child.height) * 0.5,
            child.width,
            child.height,
        )
    }
}

impl<Content: View> View for FloatingToolbar<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let theme = context.theme;
        let tokens = theme.design_system.floating_toolbar(theme, self.style);
        let padding = tokens.padding * 2.0;
        let maximum = constraints.maximum;
        let child = self.content.measure(
            Constraints::loose(Size::new(
                (maximum.width - padding).max(0.0),
                (maximum.height - padding).max(0.0),
            )),
            context,
        );
        let mut size = Size::new(child.width + padding, child.height + padding);
        if self.vertical {
            size.width = size.width.max(tokens.thickness);
        } else {
            size.height = size.height.max(tokens.thickness);
        }
        constraints.constrain(size)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.is_empty() {
            return;
        }
        let theme = context.theme;
        let tokens = theme.design_system.floating_toolbar(theme, self.style);
        context.record_accessibility(AccessibilityNode::new(AccessibilityRole::Toolbar, bounds));
        Rectangle::new()
            .color(RectangleColor::Custom(tokens.surface))
            .radius(tokens.radius)
            .shadow(tokens.shadow)
            .paint(bounds, context);
        let child = self.child_bounds(
            bounds,
            &mut MeasureContext {
                theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
        );
        context.with_control_surface(tokens.surface, |context| {
            context.with_control_foreground(tokens.content, |context| self.content.paint(child, context));
        });
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if bounds.is_empty() {
            return EventResult::Ignored;
        }
        let child = self.child_bounds(bounds, &mut context.measure_context());
        self.content.handle_event(child, event, context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::Button,
        draw_command::{DisplayList, DrawCommand},
        geometry::Point,
        platform::PointerButton,
        theme::{Color, Theme},
        typography::TextMeasurer,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn material_floating_toolbars_keep_surface_tokens_and_interaction_aligned() {
        for (theme, surface) in [
            (Theme::MATERIAL_LIGHT, 0xeeeeee),
            (Theme::MATERIAL_DARK, 0x1f1f1f),
        ] {
            for style in [
                FloatingToolbarStyle::Standard,
                FloatingToolbarStyle::Vibrant,
            ] {
                for vertical in [false, true] {
                    let invoked = Rc::new(Cell::new(0));
                    let count = invoked.clone();
                    let action = Button::new("A")
                        .toolbar()
                        .on_click(move || count.set(count.get() + 1));
                    let toolbar = if vertical {
                        FloatingToolbar::vertical(action)
                    } else {
                        FloatingToolbar::horizontal(action)
                    }
                    .style(style);
                    let mut text = TextMeasurer::new();
                    let size = toolbar.measure(
                        Constraints::loose(Size::new(200.0, 200.0)),
                        &mut MeasureContext {
                            theme: &theme,
                            typography: &theme.typography,
                            text_measurer: &mut text,
                        },
                    );
                    assert_eq!(if vertical { size.width } else { size.height }, 64.0);
                    let bounds = Rect::new(18.0, 30.0, size.width, size.height);
                    let mut list = DisplayList::new();
                    let mut nodes = Vec::new();
                    toolbar.paint(
                        bounds,
                        &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                            .with_accessibility_nodes(&mut nodes),
                    );
                    let expected_surface = match style {
                        FloatingToolbarStyle::Standard => Color::from_rgb_hex(surface),
                        FloatingToolbarStyle::Vibrant => theme.colors.accent_soft,
                    };
                    assert!(list.commands().iter().any(|command| matches!(command,
                        DrawCommand::FillRoundedRect { rect, radius, color }
                            if *rect == bounds && *color == expected_surface && *radius == size.width.min(size.height) * 0.5)));
                    let foreground = list
                        .commands()
                        .iter()
                        .find_map(|command| match command {
                            DrawCommand::DrawText { command } if command.text == "A" => {
                                Some(command.color)
                            }
                            _ => None,
                        })
                        .expect("Toolbar action label");
                    assert!(foreground.contrast_ratio(expected_surface) >= 4.5);
                    let expected_foreground = match style {
                        FloatingToolbarStyle::Standard => theme.colors.text_secondary,
                        FloatingToolbarStyle::Vibrant if theme.is_dark() => {
                            Color::from_rgb_hex(0xd0e4ff)
                        }
                        FloatingToolbarStyle::Vibrant => Color::from_rgb_hex(0x164974),
                    };
                    assert_eq!(foreground, expected_foreground);
                    assert_eq!(nodes[0].role, AccessibilityRole::Toolbar);
                    assert_eq!(nodes[1].role, AccessibilityRole::Button);
                    let action_bounds = nodes[1].bounds;
                    assert!(action_bounds.origin.x >= bounds.origin.x + 8.0);
                    assert!(action_bounds.origin.y >= bounds.origin.y + 8.0);
                    let position = Point::new(
                        action_bounds.origin.x + action_bounds.size.width / 2.0,
                        action_bounds.origin.y + action_bounds.size.height / 2.0,
                    );
                    let mut context = EventContext::new(&theme, &theme.typography, &mut text);
                    toolbar.handle_event(
                        bounds,
                        &ViewEvent::PointerPressed {
                            position,
                            button: PointerButton::Primary,
                        },
                        &mut context,
                    );
                    toolbar.handle_event(
                        bounds,
                        &ViewEvent::PointerReleased {
                            position,
                            button: PointerButton::Primary,
                        },
                        &mut context,
                    );
                    assert_eq!(invoked.get(), 1);
                }
            }
        }
    }
}

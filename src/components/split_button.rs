//! A primary action paired with a native menu of related commands.
use super::{Button, ButtonInteractionState, ButtonSize, ButtonStyle, MenuButton, SymbolName};
use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    draw_command::DrawCommand,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    theme::{Color, ControlVisualState, ShadowStyle, Theme},
    view::{Constraints, MeasureContext, PaintContext, View},
};
use std::{cell::RefCell, rc::Rc};

/// Color emphasis for the two faces of a split button.
#[derive(Clone, Copy, Default)]
pub enum SplitButtonStyle {
    #[default]
    Filled,
    Tonal,
}

/// Two adjacent actions with independent pointer and keyboard targets.
/// Retain and clone the instance to keep focus and the active menu across rebuilds.
#[derive(Clone)]
pub struct SplitButton {
    label: String,
    style: SplitButtonStyle,
    enabled: bool,
    interaction: ButtonInteractionState,
    action: Option<Rc<RefCell<Box<dyn FnMut()>>>>,
    menu: MenuButton,
}

impl SplitButton {
    pub fn new(label: impl Into<String>, options_label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            style: SplitButtonStyle::Filled,
            enabled: true,
            interaction: ButtonInteractionState::new(),
            action: None,
            menu: MenuButton::new(options_label, SymbolName::ChevronDown).size(ButtonSize::Large),
        }
    }

    pub fn style(mut self, style: SplitButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self.menu = self.menu.enabled(enabled);
        self
    }

    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.action = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn option(mut self, label: impl Into<String>, callback: impl FnMut() + 'static) -> Self {
        self.menu = self.menu.option(label, callback);
        self
    }

    pub fn disabled_option(mut self, label: impl Into<String>) -> Self {
        self.menu = self.menu.disabled_option(label);
        self
    }

    fn face_style(&self) -> ButtonStyle {
        match self.style {
            SplitButtonStyle::Filled => ButtonStyle::Primary,
            SplitButtonStyle::Tonal => ButtonStyle::Standard,
        }
    }

    fn label_style(&self, theme: &Theme, enabled: bool) -> ButtonStyle {
        ButtonStyle::Custom {
            background: Color::TRANSPARENT,
            hovered_background: Color::TRANSPARENT,
            border: Color::TRANSPARENT,
            hovered_border: Color::TRANSPARENT,
            foreground: if enabled {
                self.face_style().foreground_color(theme)
            } else {
                theme.colors.text_primary
            },
        }
    }

    fn primary(&self, theme: &Theme) -> Button {
        let action = self.action.clone();
        Button::with_interaction_and_label(self.interaction.clone(), self.label.clone())
            .style(self.label_style(theme, self.enabled))
            .size(ButtonSize::Large)
            .enabled(self.enabled)
            .focus_ring(false)
            .shadow(ShadowStyle::None)
            .omochi(false)
            .on_click(move || {
                if let Some(action) = &action {
                    (action.borrow_mut())();
                }
            })
    }

    fn menu_enabled(&self) -> bool {
        self.enabled && self.menu.has_options()
    }

    fn trigger(&self, theme: &Theme) -> Button {
        self.menu.split_trigger(
            self.label_style(theme, self.menu_enabled()),
            theme.button_design.split(theme).trailing_icon,
        )
    }

    fn bounds(bounds: Rect, theme: &Theme) -> [Rect; 2] {
        let tokens = theme.button_design.split(theme);
        let gap = tokens.gap.min(bounds.size.width.max(0.0));
        let width = (bounds.size.width - gap).max(0.0);
        let trailing = tokens.trailing_width.min(width * 0.5);
        let leading = width - trailing;
        [
            Rect::new(
                bounds.origin.x,
                bounds.origin.y,
                leading,
                bounds.size.height,
            ),
            Rect::new(
                bounds.origin.x + leading + gap,
                bounds.origin.y,
                trailing,
                bounds.size.height,
            ),
        ]
    }

    fn paint_face(
        &self,
        bounds: Rect,
        trailing: bool,
        enabled: bool,
        interaction: &ButtonInteractionState,
        context: &mut PaintContext<'_>,
    ) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        let theme = context.theme;
        let tokens = theme.button_design.split(theme);
        interaction.set_enabled(enabled);
        let state = interaction.visual_state();
        let full = bounds.size.height.min(bounds.size.width) * 0.5;
        let outer =
            tokens
                .outer_radius
                .resolve(&theme.radius, bounds.size.width, bounds.size.height);
        let inner = if matches!(
            state,
            ControlVisualState::Hovered | ControlVisualState::Pressed
        ) {
            tokens.active_inner_radius.min(full)
        } else {
            tokens.inner_radius.min(full)
        };
        let radii = if trailing && self.menu.is_open() {
            [outer; 4]
        } else if trailing {
            [inner, outer, outer, inner]
        } else {
            [outer, inner, inner, outer]
        };
        let color = if enabled {
            self.face_style().resolve(theme, state).background
        } else {
            theme.colors.text_primary.with_alpha(31)
        };
        context
            .display_list
            .push(DrawCommand::FillRoundedCornersRect {
                rect: bounds,
                radii,
                color,
            });
        if enabled && interaction.is_focus_visible() {
            let tokens = theme.button_design.tokens(theme);
            context
                .display_list
                .push(DrawCommand::StrokeInsideRoundedCornersRect {
                    rect: bounds,
                    radii,
                    color: self.face_style().foreground_color(theme),
                    width: tokens.focus_ring_width,
                });
        }
    }
}

impl View for SplitButton {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.button_design.split(context.theme);
        let menu_extent = tokens.trailing_width + tokens.gap;
        let label = self.primary(context.theme).measure(
            Constraints::loose(Size::new(
                (constraints.maximum.width - menu_extent).max(0.0),
                constraints.maximum.height,
            )),
            context,
        );
        constraints.constrain(Size::new(
            label.width.max(tokens.trailing_width) + menu_extent,
            label.height,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let [leading, trailing] = Self::bounds(bounds, context.theme);
        let mut group = AccessibilityNode::new(AccessibilityRole::Group, bounds);
        group.enabled = self.enabled;
        context.record_accessibility(group);
        self.paint_face(leading, false, self.enabled, &self.interaction, context);
        self.paint_face(
            trailing,
            true,
            self.menu_enabled(),
            &self.menu.split_interaction(),
            context,
        );
        self.primary(context.theme).paint(leading, context);
        self.trigger(context.theme).paint(trailing, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let [leading, trailing] = Self::bounds(bounds, context.theme());
        let primary = self
            .primary(context.theme())
            .handle_event(leading, event, context);
        let trigger = self.trigger(context.theme());
        let options = self
            .menu
            .handle_trigger_event(trailing, event, context, |context| {
                trigger.handle_event(trailing, event, context)
            });
        primary.merge(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::DisplayList,
        geometry::Point,
        platform::{Key, KeyModifiers, PointerButton},
        typography::TextMeasurer,
    };
    use std::cell::Cell;

    fn faces(list: &DisplayList) -> Vec<(Rect, [f32; 4], Color)> {
        list.commands()
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRoundedCornersRect { rect, radii, color } => {
                    Some((*rect, *radii, *color))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn small_split_button_uses_connected_geometry_and_semantic_colors() {
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let [leading, trailing] = SplitButton::bounds(bounds, &theme);
            for style in [SplitButtonStyle::Filled, SplitButtonStyle::Tonal] {
                let split = SplitButton::new("Build", "Build options")
                    .style(style)
                    .option("Clean build", || {});
                let mut text = TextMeasurer::new();
                let mut list = DisplayList::new();
                let mut nodes = Vec::new();
                split.paint(
                    bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                let color = split
                    .face_style()
                    .resolve(&theme, ControlVisualState::Rest)
                    .background;
                assert_eq!(trailing.origin.x - leading.size.width, 2.0);
                assert_eq!(trailing.size.width, 48.0);
                assert_eq!(
                    faces(&list),
                    [
                        (leading, [20.0, 4.0, 4.0, 20.0], color),
                        (trailing, [4.0, 20.0, 20.0, 4.0], color),
                    ]
                );
                assert_eq!(nodes[0].role, AccessibilityRole::Group);
                assert_eq!(nodes[1].label.as_deref(), Some("Build"));
                assert_eq!(nodes[2].label.as_deref(), Some("Build options"));
                assert_ne!(nodes[1].identity, nodes[2].identity);
                assert!(nodes[1].focusable && nodes[2].focusable);
            }
        }
    }

    #[test]
    fn split_button_keeps_the_primary_action_and_menu_independent() {
        let primary = Rc::new(Cell::new(0));
        let secondary = Rc::new(Cell::new(0));
        let on_click = primary.clone();
        let on_clean = secondary.clone();
        let split = SplitButton::new("Build", "Build options")
            .on_click(move || on_click.set(on_click.get() + 1))
            .disabled_option("Unavailable")
            .option("Clean build", move || on_clean.set(on_clean.get() + 1));
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        let [_, trailing] = SplitButton::bounds(bounds, &theme);
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let position = Point::new(30.0, 20.0);
        split.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        split.handle_event(
            bounds,
            &ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(primary.get(), 1);
        assert!(context.take_context_menu_request().is_none());

        split.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(trailing),
            },
            &mut context,
        );
        split.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut context,
        );
        let request = context
            .take_context_menu_request()
            .expect("options action opens the menu");
        assert!(split.menu.is_open());
        assert!(!request.items[0].enabled);
        assert_eq!(request.position, Point::new(trailing.origin.x, 40.0));
        split.clone().handle_event(
            bounds,
            &ViewEvent::ContextMenuResult {
                request_id: request.request_id,
                command_id: Some(2),
            },
            &mut context,
        );
        assert!(!split.menu.is_open());
        assert_eq!(primary.get(), 1);
        assert_eq!(secondary.get(), 1);
    }
}

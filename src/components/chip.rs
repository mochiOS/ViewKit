//! Compact actions and filters with design-provider appearance.
use super::{
    BorderStyle, Button, ButtonInteractionState, ButtonStyle, HStack, Icon, Padding, Rectangle,
    RectangleColor, SymbolName, Text,
};
use crate::{
    accessibility::AccessibilityRole,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    layout::{StackAlignment, StackGap},
    state::Binding,
    theme::{Color, ControlVisualState, CornerRadius, ShadowStyle, Theme},
    typography::TextRole,
    view::{Constraints, MeasureContext, PaintContext, View},
};

enum Kind {
    Assist,
    Filter(Binding<bool>),
    Input { remove_label: String },
    Suggestion,
}

/// An assist, filter, removable input, or suggestion chip.
///
/// Preserve its interaction state across view rebuilds when the control can keep keyboard focus.
pub struct Chip {
    label: String,
    kind: Kind,
    leading: Option<SymbolName>,
    elevated: bool,
    enabled: bool,
    interaction: ButtonInteractionState,
    action: Option<std::cell::RefCell<Box<dyn FnMut()>>>,
}

impl Chip {
    fn new(label: impl Into<String>, kind: Kind) -> Self {
        Self {
            label: label.into(),
            kind,
            leading: None,
            elevated: false,
            enabled: true,
            interaction: ButtonInteractionState::new(),
            action: None,
        }
    }

    pub fn assist(label: impl Into<String>, icon: SymbolName) -> Self {
        Self {
            leading: Some(icon),
            ..Self::new(label, Kind::Assist)
        }
    }

    pub fn filter(label: impl Into<String>, selection: Binding<bool>) -> Self {
        Self::new(label, Kind::Filter(selection))
    }

    /// Displays a captured value whose only action is removal.
    /// Supply a localized accessible action name, for example “Remove report.pdf”.
    pub fn input(label: impl Into<String>, remove_label: impl Into<String>) -> Self {
        Self::new(
            label,
            Kind::Input {
                remove_label: remove_label.into(),
            },
        )
    }

    pub fn suggestion(label: impl Into<String>) -> Self {
        Self::new(label, Kind::Suggestion)
    }

    /// Adds elevation to assist, filter and suggestion chips.
    pub fn elevated(mut self, elevated: bool) -> Self {
        self.elevated = elevated && !matches!(self.kind, Kind::Input { .. });
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_interaction(mut self, interaction: ButtonInteractionState) -> Self {
        self.interaction = interaction;
        self
    }

    /// Handles a chip action, after updating the binding for filter chips.
    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.action = Some(std::cell::RefCell::new(Box::new(callback)));
        self
    }

    fn selected(&self) -> Option<bool> {
        match &self.kind {
            Kind::Filter(value) => Some(value.get()),
            _ => None,
        }
    }

    fn content(&self, theme: &Theme, foreground: Color) -> impl View + use<> {
        let tokens = theme.design_system.chip(theme);
        let leading = self.leading.or(self
            .selected()
            .filter(|selected| *selected)
            .map(|_| SymbolName::Checkmark));
        let trailing = matches!(self.kind, Kind::Input { .. }).then_some(SymbolName::X);
        let mut parts = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::Custom(tokens.icon_gap));
        if let Some(symbol) = leading {
            parts = parts.child(Icon::new(symbol).size(tokens.icon_size).color(foreground));
        }
        parts = parts.child(
            Text::styled(&self.label, TextRole::Label)
                .single_line(true)
                .color(foreground)
                .accessibility_hidden(true),
        );
        if let Some(symbol) = trailing {
            parts = parts.child(Icon::new(symbol).size(tokens.icon_size).color(foreground));
        }
        Padding::only(
            tokens.vertical_padding,
            if trailing.is_some() {
                tokens.icon_inset
            } else {
                tokens.label_inset
            },
            tokens.vertical_padding,
            if leading.is_some() {
                tokens.icon_inset
            } else {
                tokens.label_inset
            },
        )
        .content(parts)
    }

    fn control(&self) -> Button {
        let label = match &self.kind {
            Kind::Input { remove_label } => remove_label,
            _ => &self.label,
        };
        let control = Button::with_interaction(self.interaction.clone())
            .accessibility_label(label)
            .content_padding(false)
            .style(ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground: Color::TRANSPARENT,
            })
            .enabled(self.enabled)
            .focus_ring(false)
            .boundary_drawn_by_parent()
            .shadow(ShadowStyle::None)
            .omochi(false);
        match self.selected() {
            Some(selected) => control
                .accessibility_role(AccessibilityRole::Checkbox)
                .accessibility_checked(selected),
            None => control,
        }
    }

    fn radius(
        &self,
        face: Rect,
        theme: &Theme,
        state: ControlVisualState,
        now: std::time::Instant,
    ) -> (CornerRadius, Option<std::time::Instant>) {
        let tokens = theme.design_system.chip(theme);
        let radius = match (state, self.selected()) {
            (ControlVisualState::Pressed, _) => tokens.pressed_radius,
            (_, Some(true)) => tokens.selected_radius,
            _ => tokens.rest_radius,
        }
        .resolve(&theme.radius, face.size.width, face.size.height);
        let (value, next) = theme
            .button_design
            .shape_motion(theme)
            .map_or((radius, None), |motion| {
                self.interaction.animate_radius(radius, motion, now)
            });
        (CornerRadius::Custom(value), next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::{DisplayList, DrawCommand},
        geometry::Point,
        platform::{Key, KeyModifiers, PointerButton},
        state::State,
        typography::TextMeasurer,
    };
    use std::{cell::Cell, rc::Rc, time::Instant};

    #[test]
    fn material_filter_has_separate_visual_and_accessible_bounds() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let selected = State::new(false);
            let chip = Chip::filter("With grants only", selected.binding());
            let mut text = TextMeasurer::new();
            let size = chip.measure(
                Constraints::loose(Size::new(320.0, 100.0)),
                &mut MeasureContext {
                    theme: &theme,
                    typography: &theme.typography,
                    text_measurer: &mut text,
                },
            );
            assert_eq!(size.height, 48.0);
            let bounds = Rect::new(0.0, 0.0, size.width, size.height);
            let tokens = theme.design_system.chip(&theme);
            let now = Instant::now();
            let face = Rect::new(0.0, 8.0, size.width, 32.0);
            assert_eq!(
                chip.radius(face, &theme, ControlVisualState::Rest, now).0,
                CornerRadius::Custom(12.0)
            );
            let disabled = tokens.appearance(ControlVisualState::Disabled, true, false);
            assert_eq!(disabled.foreground.alpha, 97);
            assert_eq!(disabled.background.alpha, 31);
            assert_eq!(disabled.border, Color::TRANSPARENT);
            let mut nodes = Vec::new();
            let mut list = DisplayList::new();
            chip.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            assert!(list.commands().iter().any(|command| matches!(command,
                DrawCommand::PushRoundedClip { rect, radius }
                    if *rect == face && *radius == 12.0)));
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].bounds, bounds);
            assert_eq!(nodes[0].label.as_deref(), Some("With grants only"));
            assert_eq!(nodes[0].role, AccessibilityRole::Checkbox);
            assert_eq!(nodes[0].checked, Some(false));
            assert!(nodes[0].focusable);

            let position = Point::new(5.0, 3.0);
            let mut events = EventContext::new(&theme, &theme.typography, &mut text);
            chip.handle_event(
                bounds,
                &ViewEvent::PointerPressed {
                    position,
                    button: PointerButton::Primary,
                },
                &mut events,
            );
            chip.handle_event(
                bounds,
                &ViewEvent::PointerReleased {
                    position,
                    button: PointerButton::Primary,
                },
                &mut events,
            );
            assert!(selected.get(), "the full 48-unit target is clickable");
            chip.handle_event(
                bounds,
                &ViewEvent::KeyboardFocusRequested {
                    bounds: Some(bounds),
                },
                &mut events,
            );
            chip.handle_event(
                bounds,
                &ViewEvent::KeyPressed {
                    key: Key::Enter,
                    modifiers: KeyModifiers::default(),
                },
                &mut events,
            );
            assert!(!selected.get(), "enter toggles the focused chip");
        }
    }

    #[test]
    fn input_chip_has_a_single_named_remove_action_and_respects_disabled_state() {
        let count = Rc::new(Cell::new(0));
        let calls = count.clone();
        let mut chip = Chip::input("report.pdf", "Remove report.pdf")
            .on_click(move || calls.set(calls.get() + 1));
        let bounds = Rect::new(0.0, 0.0, 144.0, 48.0);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut nodes = Vec::new();
        let mut list = DisplayList::new();
        chip.paint(
            bounds,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label.as_deref(), Some("Remove report.pdf"));
        assert_eq!(nodes[0].role, AccessibilityRole::Button);

        let mut events = EventContext::new(&theme, &theme.typography, &mut text);
        let position = Point::new(130.0, 24.0);
        for enabled in [true, false] {
            chip = chip.enabled(enabled);
            chip.handle_event(
                bounds,
                &ViewEvent::PointerPressed {
                    position,
                    button: PointerButton::Primary,
                },
                &mut events,
            );
            chip.handle_event(
                bounds,
                &ViewEvent::PointerReleased {
                    position,
                    button: PointerButton::Primary,
                },
                &mut events,
            );
            assert_eq!(count.get(), 1);
        }
    }
}

impl View for Chip {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.design_system.chip(context.theme);
        let measured = self
            .content(context.theme, tokens.label)
            .measure(Constraints::loose(constraints.maximum), context);
        constraints.constrain(Size::new(
            measured.width.max(tokens.target),
            measured.height.max(tokens.height).max(tokens.target),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let theme = context.theme;
        let tokens = theme.design_system.chip(theme);
        self.interaction.set_enabled(self.enabled);
        let state = self.interaction.visual_state();
        let colors = tokens.appearance(state, self.selected().unwrap_or(false), self.elevated);
        let label_height =
            context.typography.label.line_height * context.text_measurer.font_scale();
        let height = tokens
            .height
            .max(label_height + 2.0 * tokens.vertical_padding)
            .min(bounds.size.height);
        let face = Rect::new(
            bounds.origin.x,
            bounds.origin.y + (bounds.size.height - height) / 2.0,
            bounds.size.width,
            height,
        );
        let (radius, next) = self.radius(face, theme, state, std::time::Instant::now());
        if let Some(next) = next {
            context.request_redraw_in_at(bounds.expanded(8.0), next);
        }
        let boundaries = theme.show_button_boundaries && self.enabled;
        let outline = if boundaries {
            tokens
                .label
                .contrasting_outline_on(context.control_surface())
        } else {
            colors.border
        };
        let elevation = if self.enabled && self.elevated {
            if matches!(state, ControlVisualState::Hovered) {
                tokens.hover_elevation
            } else {
                tokens.elevation
            }
        } else {
            ShadowStyle::None
        };
        Rectangle::new()
            .radius(radius)
            .color(RectangleColor::Custom(colors.background))
            .border(BorderStyle::custom(
                outline,
                if boundaries { 2.0 } else { 1.0 },
            ))
            .shadow(elevation)
            .paint(face, context);
        self.control()
            .radius(radius)
            .content(self.content(theme, colors.foreground))
            .paint_with_target(face, bounds, context, 0.0);
        if self.enabled && self.interaction.is_focus_visible() {
            let color = tokens
                .focus
                .contrasting_outline_on(context.control_surface());
            let outline =
                CornerRadius::Custom(radius.resolve(&theme.radius, face.size.width, height) + 3.0);
            Rectangle::new()
                .radius(outline)
                .color(RectangleColor::Custom(Color::TRANSPARENT))
                .border(BorderStyle::custom(color, 2.0))
                .shadow(ShadowStyle::None)
                .paint(face.expanded(3.0), context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.interaction.take_clicked();
        let result = self.control().handle_event(bounds, event, context);
        if self.interaction.take_clicked() {
            if let Kind::Filter(selection) = &self.kind {
                selection.update(|selected| *selected = !*selected);
            }
            if let Some(action) = &self.action {
                (action.borrow_mut())();
            }
        }
        result
    }
}

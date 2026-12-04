//! Primary destinations presented in a rail or an inline navigation drawer.
use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    draw_command::DrawCommand,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    state::{Binding, State},
    theme::{Color, ControlVisualState, NavigationTokens, ShadowStyle},
    typography::TextAlignment,
    view::{Constraints, MeasureContext, PaintContext, View},
};

use super::{Button, ButtonInteractionState, ButtonStyle, Icon, SymbolName, Text};

/// Standard inline forms for primary navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationPresentation {
    #[default]
    CollapsedRail,
    ExpandedRail,
    Drawer,
}

#[derive(Clone)]
struct Destination {
    id: usize,
    label: String,
    symbol: SymbolName,
    enabled: bool,
    interaction: ButtonInteractionState,
}

/// Retain and clone the destinations if a parent rebuilds while changing the
/// presentation. Their focus, input state, and selected ID remain stable.
#[derive(Clone)]
pub struct NavigationDestinations {
    selection: Binding<usize>,
    items: Vec<Destination>,
    label: Option<String>,
    presentation: NavigationPresentation,
    dismiss_after_selection: Option<State<bool>>,
}

impl NavigationDestinations {
    pub fn new(selection: Binding<usize>) -> Self {
        Self {
            selection,
            items: Vec::new(),
            label: None,
            presentation: NavigationPresentation::default(),
            dismiss_after_selection: None,
        }
    }

    pub fn presentation(mut self, presentation: NavigationPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub(crate) fn dismiss_after_selection(mut self, open: State<bool>) -> Self {
        self.dismiss_after_selection = Some(open);
        self
    }

    /// Add a destination with a unique ID within the navigation surface.
    pub fn item(
        mut self,
        id: usize,
        label: impl Into<String>,
        symbol: SymbolName,
        enabled: bool,
    ) -> Self {
        self.items.push(Destination {
            id,
            label: label.into(),
            symbol,
            enabled,
            interaction: ButtonInteractionState::new(),
        });
        self
    }

    fn collapsed(&self) -> bool {
        self.presentation == NavigationPresentation::CollapsedRail
    }

    fn item_height(&self, tokens: &NavigationTokens, text_height: f32) -> f32 {
        let content = if self.collapsed() {
            tokens.collapsed_indicator.height + tokens.icon_label_gap + text_height
        } else {
            tokens.icon_size.max(text_height)
        };
        tokens.minimum_item_height.max(content + tokens.gap * 2.0)
    }

    fn bounds(
        &self,
        bounds: Rect,
        tokens: &NavigationTokens,
        index: usize,
        height: f32,
    ) -> Option<Rect> {
        let inset = tokens.horizontal_inset.min(bounds.size.width * 0.5);
        Rect::new(
            bounds.origin.x + inset,
            bounds.origin.y + tokens.top + index as f32 * (height + tokens.gap),
            bounds.size.width - inset * 2.0,
            height,
        )
        .intersection(bounds)
    }

    fn button(&self, item: &Destination, selected: bool) -> Button {
        let selection = self.selection.clone();
        let open = self.dismiss_after_selection.clone();
        let id = item.id;
        Button::with_interaction(item.interaction.clone())
            .accessibility_label(item.label.clone())
            .accessibility_selected(selected)
            .style(ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground: Color::TRANSPARENT,
            })
            .focus_ring(false)
            .shadow(ShadowStyle::None)
            .omochi(false)
            .enabled(item.enabled)
            .on_click(move || {
                selection.set(id);
                if let Some(open) = &open {
                    open.set_if_changed(false);
                }
            })
    }

    fn label_height(&self, context: &MeasureContext<'_>) -> f32 {
        let style = if self.collapsed() {
            context.typography.caption
        } else {
            context.typography.label
        };
        style.line_height * context.text_measurer.font_scale()
    }

    fn paint_item(
        &self,
        item: &Destination,
        row: Rect,
        tokens: &NavigationTokens,
        label_height: f32,
        context: &mut PaintContext<'_>,
    ) {
        let selected = self.selection.get() == item.id;
        self.button(item, selected).paint(row, context);
        let mut icon_color = if selected {
            tokens.selected_icon
        } else {
            tokens.inactive
        };
        let mut label_color = if selected {
            tokens.selected_label
        } else {
            tokens.inactive
        };
        if !item.enabled {
            icon_color = icon_color.with_alpha(97);
            label_color = label_color.with_alpha(97);
        }
        let (indicator, icon_x, icon_y, label_bounds) = if self.collapsed() {
            let width = tokens.collapsed_indicator.width.min(row.size.width);
            let height = tokens.collapsed_indicator.height.min(row.size.height);
            let text_y = row.origin.y
                + ((row.size.height - height - tokens.icon_label_gap - label_height) * 0.5)
                    .max(0.0);
            let indicator = Rect::new(
                row.origin.x + (row.size.width - width) * 0.5,
                text_y,
                width,
                height,
            );
            let label_overhang = (tokens.horizontal_inset - tokens.gap).max(0.0);
            (
                indicator,
                indicator.origin.x + (width - tokens.icon_size) * 0.5,
                text_y + (height - tokens.icon_size) * 0.5,
                Rect::new(
                    row.origin.x - label_overhang,
                    text_y + height + tokens.icon_label_gap,
                    row.size.width + 2.0 * label_overhang,
                    label_height,
                ),
            )
        } else {
            let icon_inset = context.theme.spacing.large;
            let icon_x = row.origin.x + icon_inset;
            let label_x = icon_x + tokens.icon_size + tokens.icon_label_gap;
            (
                row,
                icon_x,
                row.origin.y + (row.size.height - tokens.icon_size) * 0.5,
                Rect::new(
                    label_x,
                    row.origin.y + (row.size.height - label_height) * 0.5,
                    (row.origin.x + row.size.width - icon_inset - label_x).max(0.0),
                    label_height,
                ),
            )
        };
        let mut fill = if selected {
            tokens.indicator
        } else {
            Color::TRANSPARENT
        };
        let opacity = match item.interaction.visual_state() {
            ControlVisualState::Hovered => 20,
            ControlVisualState::Pressed => 26,
            _ => 0,
        };
        if opacity != 0 {
            fill = icon_color.with_alpha(opacity).over(fill);
        }
        let radius = tokens.indicator_radius.resolve(
            &context.theme.radius,
            indicator.size.width,
            indicator.size.height,
        );
        if fill.alpha != 0 {
            context.display_list.push(DrawCommand::FillRoundedRect {
                rect: indicator,
                radius,
                color: fill,
            });
        }
        Icon::new(item.symbol)
            .size(tokens.icon_size)
            .color(icon_color)
            .paint(
                Rect::new(icon_x, icon_y, tokens.icon_size, tokens.icon_size),
                context,
            );
        let text = if self.collapsed() {
            Text::caption(item.label.clone()).alignment(TextAlignment::Center)
        } else {
            Text::label(item.label.clone())
        };
        text.color(label_color)
            .single_line(true)
            .accessibility_hidden(true)
            .paint(label_bounds, context);
        if item.enabled && item.interaction.is_focus_visible() {
            context
                .display_list
                .push(DrawCommand::StrokeInsideRoundedRect {
                    rect: indicator,
                    radius,
                    color: context.theme.colors.focus_ring,
                    width: context.theme.button.focus_ring_width,
                });
        }
    }
}

impl View for NavigationDestinations {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let theme = context.theme;
        let tokens = theme.design_system.navigation(theme, self.presentation);
        let height = self.item_height(&tokens, self.label_height(context));
        constraints.constrain(Size::new(
            tokens.width,
            tokens.top + self.items.len() as f32 * (height + tokens.gap),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let theme = context.theme;
        let tokens = theme.design_system.navigation(theme, self.presentation);
        self.paint_with_tokens(bounds, &tokens, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let theme = context.theme();
        let tokens = theme.design_system.navigation(theme, self.presentation);
        self.handle_event_with_tokens(bounds, &tokens, event, context)
    }
}

impl NavigationDestinations {
    pub(crate) fn preferred_rail_width(
        &self,
        tokens: &NavigationTokens,
        maximum_width: f32,
        context: &mut MeasureContext<'_>,
    ) -> f32 {
        let label_insets = 2.0 * (tokens.horizontal_inset + context.theme.spacing.large)
            + tokens.icon_size
            + tokens.icon_label_gap;
        self.items
            .iter()
            .fold(tokens.width.min(maximum_width), |width, item| {
                let label = Text::label(item.label.clone()).single_line(true);
                let natural = label
                    .measure_unbounded_with_typography(context.text_measurer, context.typography);
                width.max(natural.width + label_insets).min(maximum_width)
            })
    }

    pub(crate) fn handle_event_with_tokens(
        &self,
        bounds: Rect,
        tokens: &NavigationTokens,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let height = self.item_height(tokens, self.label_height(&context.measure_context()));
        let selected = self.selection.get();
        let mut result = EventResult::Ignored;
        for (index, item) in self.items.iter().enumerate() {
            if let Some(row) = self.bounds(bounds, tokens, index, height) {
                result = result.merge(
                    self.button(item, selected == item.id)
                        .handle_event(row, event, context),
                );
            }
        }
        result
    }
    pub(crate) fn paint_with_tokens(
        &self,
        bounds: Rect,
        tokens: &NavigationTokens,
        context: &mut PaintContext<'_>,
    ) {
        self.paint_with_header(bounds, tokens, context, |_| {});
    }

    pub(crate) fn paint_with_header(
        &self,
        bounds: Rect,
        tokens: &NavigationTokens,
        context: &mut PaintContext<'_>,
        header: impl FnOnce(&mut PaintContext<'_>),
    ) {
        if bounds.is_empty() {
            return;
        }
        let theme = context.theme;
        let mut landmark = AccessibilityNode::new(AccessibilityRole::Navigation, bounds);
        landmark.label = self.label.clone();
        context.record_accessibility(landmark);
        let limit = bounds.size.width.min(bounds.size.height) * 0.5;
        let radii = tokens.container_radii.map(|radius| radius.min(limit));
        context
            .display_list
            .push(DrawCommand::FillRoundedCornersRect {
                rect: bounds,
                radii,
                color: tokens.surface,
            });
        let label_height = self.label_height(&MeasureContext {
            theme,
            typography: context.typography,
            text_measurer: context.text_measurer,
        });
        let height = self.item_height(tokens, label_height);
        context
            .display_list
            .push(DrawCommand::PushRoundedCornersClip {
                rect: bounds,
                radii,
            });
        header(context);
        for (index, item) in self.items.iter().enumerate() {
            if let Some(row) = self.bounds(bounds, tokens, index, height) {
                self.paint_item(item, row, tokens, label_height, context);
            }
        }
        context.display_list.push(DrawCommand::PopClip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::DisplayList,
        geometry::Point,
        platform::{Key, KeyModifiers, PointerButton},
        state::State,
        theme::Theme,
        typography::TextMeasurer,
    };

    #[test]
    fn material_navigation_rails_and_standard_drawer_share_selection_and_input() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let selection = State::new(1);
            let destinations = NavigationDestinations::new(selection.binding())
                .accessibility_label("System settings")
                .item(1, "一般", SymbolName::Settings, true)
                .item(2, "Search", SymbolName::Search, true)
                .item(3, "Files", SymbolName::Folder, false);
            let mut identity = None;
            for (presentation, width, indicator_height) in [
                (NavigationPresentation::CollapsedRail, 96.0, 32.0),
                (NavigationPresentation::ExpandedRail, 220.0, 56.0),
                (NavigationPresentation::Drawer, 360.0, 56.0),
            ] {
                selection.set(1);
                let nav = destinations.clone().presentation(presentation);
                let mut text = TextMeasurer::new();
                let size = nav.measure(
                    Constraints::loose(Size::new(480.0, 400.0)),
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text,
                    },
                );
                assert_eq!(size.width, width);
                let bounds = Rect::new(10.0, 20.0, size.width, size.height);
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                nav.paint(
                    bounds,
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                assert_eq!(nodes[0].role, AccessibilityRole::Navigation);
                assert_eq!(nodes[0].label.as_deref(), Some("System settings"));
                assert!(nodes[1].selected);
                assert_eq!(
                    nodes[1].identity,
                    *identity.get_or_insert(nodes[1].identity)
                );
                assert!(!nodes[3].enabled);
                let radii = if presentation == NavigationPresentation::Drawer {
                    [0.0, 16.0, 16.0, 0.0]
                } else {
                    [0.0; 4]
                };
                assert!(
                    matches!(display.commands().first(), Some(DrawCommand::FillRoundedCornersRect { rect, radii: corners, color })
                    if *rect == bounds && *corners == radii && *color == theme.colors.background)
                );
                let indicator = display
                    .commands()
                    .iter()
                    .find_map(|command| match command {
                        DrawCommand::FillRoundedRect { rect, color, .. }
                            if *color == theme.list.selected_background =>
                        {
                            Some(*rect)
                        }
                        _ => None,
                    })
                    .expect("Selected navigation destination indicator");
                assert_eq!(indicator.size.height, indicator_height);
                if presentation == NavigationPresentation::CollapsedRail {
                    assert_eq!(indicator.size.width, 56.0);
                }
                let mut events = EventContext::new(&theme, &theme.typography, &mut text);
                let disabled = nodes[3].bounds;
                let position = Point::new(disabled.origin.x + 10.0, disabled.origin.y + 10.0);
                nav.handle_event(
                    bounds,
                    &ViewEvent::PointerPressed {
                        position,
                        button: PointerButton::Primary,
                    },
                    &mut events,
                );
                nav.handle_event(
                    bounds,
                    &ViewEvent::PointerReleased {
                        position,
                        button: PointerButton::Primary,
                    },
                    &mut events,
                );
                assert_eq!(selection.get(), 1);
                nav.handle_event(
                    bounds,
                    &ViewEvent::KeyboardFocusRequested {
                        bounds: Some(nodes[2].bounds),
                    },
                    &mut events,
                );
                nav.handle_event(
                    bounds,
                    &ViewEvent::KeyPressed {
                        key: Key::Enter,
                        modifiers: KeyModifiers::default(),
                    },
                    &mut events,
                );
                assert_eq!(selection.get(), 2);
            }
        }
    }
}

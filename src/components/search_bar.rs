//! An editable search bar for screens that own their search results.
use super::{TextField, TextFieldInteractionState};
use crate::{
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    state::Binding,
    theme::{CornerRadius, Theme},
    view::{Constraints, MeasureContext, PaintContext, View},
};

/// Layout of a separate results surface below an expanded search bar.
#[derive(Clone, Copy, Debug)]
pub struct DockedSearchResultsStyle {
    pub gap: f32,
    pub corner_radius: CornerRadius,
}

/// Search input with the current design provider's search appearance.
/// Query editing, selection, clipboard and input methods follow TextField.
pub struct SearchBar(TextField);

impl SearchBar {
    pub fn new(query: Binding<String>) -> Self {
        Self(TextField::new(query).search_presentation())
    }

    /// Reuses a retained input identity, for example when rebuilding search results.
    pub fn with_interaction(interaction: TextFieldInteractionState) -> Self {
        Self(TextField::with_interaction(interaction).search_presentation())
    }

    /// The placeholder also serves as the field's accessible name.
    pub fn placeholder(self, placeholder: impl Into<String>) -> Self {
        Self(self.0.placeholder(placeholder))
    }

    pub fn enabled(self, enabled: bool) -> Self {
        Self(self.0.enabled(enabled))
    }

    pub fn on_submit(self, submit: impl FnMut() + 'static) -> Self {
        Self(self.0.on_submit(submit))
    }

    /// Returns the provider's separated docked results style, if it uses one.
    pub fn docked_results_style(theme: &Theme) -> Option<DockedSearchResultsStyle> {
        theme.design_system.search_bar(theme).docked_results
    }

    /// Preferred search bar height including room for scaled text.
    pub fn preferred_height(theme: &Theme, line_height: f32, font_scale: f32) -> f32 {
        theme.design_system.search_bar(theme).height + line_height * (font_scale - 1.0).max(0.0)
    }
}

impl View for SearchBar {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.0.measure(constraints, context)
    }

    fn first_baseline(&self, size: Size, context: &mut MeasureContext<'_>) -> Option<f32> {
        self.0.first_baseline(size, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.0.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.0.handle_event(bounds, event, context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accessibility::AccessibilityRole,
        draw_command::{DisplayList, DrawCommand},
        geometry::Point,
        platform::{Key, KeyModifiers},
        state::State,
        typography::{TextMeasurer, TextRole},
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn material_docked_search_separates_the_results_with_the_provider_gap_and_shape() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let style = SearchBar::docked_results_style(&theme).unwrap();
            assert_eq!(style.gap, 2.0);
            assert_eq!(
                style.corner_radius.resolve(&theme.radius, 100.0, 100.0),
                12.0
            );
        }
        let mut theme = Theme::MATERIAL_LIGHT;
        theme.design_system = crate::theme::DesignSystem::Omochi;
        assert!(SearchBar::docked_results_style(&theme).is_none());
    }

    #[test]
    fn material_search_uses_capsule_surface_and_provider_dimensions() {
        for (theme, expected_color) in [
            (Theme::MATERIAL_LIGHT, 0xe8e8e8),
            (Theme::MATERIAL_DARK, 0x2a2a2a),
        ] {
            let query = State::new(String::new());
            let bar = SearchBar::new(query.binding()).placeholder("Search applications");
            let mut text = TextMeasurer::new();
            let mut measure = MeasureContext {
                theme: &theme,
                typography: &theme.typography,
                text_measurer: &mut text,
            };
            assert_eq!(
                bar.measure(Constraints::loose(Size::new(300.0, 120.0)), &mut measure)
                    .height,
                56.0
            );
            assert!(
                SearchBar::preferred_height(
                    &theme,
                    theme.typography.style(TextRole::Body).line_height,
                    1.8
                ) > 56.0
            );
            let bounds = Rect::new(20.0, 20.0, 260.0, 56.0);
            let mut list = DisplayList::new();
            let mut nodes = Vec::new();
            bar.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            assert!(
                list.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedRect { rect, radius, color }
                    if *rect == bounds && *radius == 28.0
                        && *color == crate::theme::Color::from_rgb_hex(expected_color))),
                "unexpected search surface for {expected_color:x}: {:?}",
                list.commands()
            );
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].role, AccessibilityRole::TextField);
            assert_eq!(nodes[0].label.as_deref(), Some("Search applications"));
            assert!(nodes[0].focusable && nodes[0].enabled);
        }
    }

    #[test]
    fn search_query_uses_text_editing_and_submit_and_disabled_does_not_accept_input() {
        let value = State::new(String::new());
        let submits = Rc::new(Cell::new(0));
        let callback = submits.clone();
        let bar = SearchBar::new(value.binding())
            .placeholder("検索")
            .on_submit(move || callback.set(callback.get() + 1));
        let bounds = Rect::new(0.0, 0.0, 300.0, 56.0);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        bar.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(bounds),
            },
            &mut context,
        );
        bar.handle_event(
            bounds,
            &ViewEvent::TextInput {
                text: "設定".into(),
            },
            &mut context,
        );
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;

        let mut events = EventDispatcher::new();
        let modifiers = KeyModifiers::default();
        let enter = PlatformEvent::KeyPressed { key: Key::Enter, modifiers };
        let release = PlatformEvent::KeyReleased { key: Key::Enter, modifiers };
        assert!(events.dispatch(&bar, bounds, &enter, &mut context).is_consumed());
        assert_eq!(value.get(), "設定");
        assert_eq!(submits.get(), 1);
        assert!(events.dispatch(&bar, bounds, &enter, &mut context).is_consumed());
        assert_eq!(submits.get(), 1, "holding Enter repeated the search action");
        events.dispatch(&bar, bounds, &release, &mut context);
        assert!(events.dispatch(&bar, bounds, &enter, &mut context).is_consumed());
        assert_eq!(submits.get(), 2);
        let disabled = bar.enabled(false);
        assert_eq!(
            disabled.handle_event(
                bounds,
                &ViewEvent::PointerMoved {
                    position: Point::new(40.0, 25.0)
                },
                &mut context
            ),
            EventResult::Ignored
        );
        disabled.handle_event(
            bounds,
            &ViewEvent::TextInput {
                text: "追加".into(),
            },
            &mut context,
        );
        assert_eq!(value.get(), "設定");
    }
}

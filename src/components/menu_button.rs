//! An icon button that opens a standard command menu.
use super::{
    Button, ButtonInteractionState, ButtonSize, ButtonStyle, IconButton, IconButtonTone,
    IconButtonInteractionState, SymbolName,
};
use crate::{
    event::{ContextMenuItem, ContextMenuRequest, EventContext, EventResult, ViewEvent},
    geometry::{Point, Rect, Size},
    view::{Constraints, MeasureContext, PaintContext, View},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone)]
struct OptionItem {
    label: String,
    enabled: bool,
    checked: bool,
    destructive: bool,
    callback: Rc<RefCell<Box<dyn FnMut()>>>,
}

/// A native symbol-only command menu with a visible hover target and an
/// accessible label. Clones share interaction and open-menu state; retain a
/// base instance in the application and clone it during ordinary view rebuilds.
#[derive(Clone)]
pub struct MenuButton {
    label: String,
    symbol: SymbolName,
    size: ButtonSize,
    tone: IconButtonTone,
    enabled: bool,
    interaction: IconButtonInteractionState,
    clicked: Rc<Cell<bool>>,
    options: Vec<OptionItem>,
    request: Rc<Cell<Option<u64>>>,
    active_options: Rc<RefCell<Vec<OptionItem>>>,
}
impl MenuButton {
    /// Creates a command menu using the shared icon-button appearance.
    pub fn new(label: impl Into<String>, symbol: SymbolName) -> Self {
        Self {
            label: label.into(),
            symbol,
            size: ButtonSize::Small,
            tone: IconButtonTone::Plain,
            enabled: true,
            interaction: IconButtonInteractionState::new(),
            clicked: Rc::new(Cell::new(false)),
            options: vec![],
            request: Rc::new(Cell::new(None)),
            active_options: Rc::new(RefCell::new(Vec::new())),
        }
    }
    /// Selects a standard native control size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub(super) fn tone(mut self, tone: IconButtonTone) -> Self {
        self.tone = tone;
        self
    }
    /// Enables or disables both button activation and command dispatch.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// Adds an enabled command to the menu.
    pub fn option(mut self, label: impl Into<String>, callback: impl FnMut() + 'static) -> Self {
        self.options.push(OptionItem {
            label: label.into(),
            enabled: true,
            checked: false,
            destructive: false,
            callback: Rc::new(RefCell::new(Box::new(callback))),
        });
        self
    }
    /// Adds a visible unavailable command, without an action callback.
    pub fn disabled_option(mut self, label: impl Into<String>) -> Self {
        self.options.push(OptionItem {
            label: label.into(),
            enabled: false,
            checked: false,
            destructive: false,
            callback: Rc::new(RefCell::new(Box::new(|| {}))),
        });
        self
    }
    pub(super) fn button_action(mut self, button: Rc<Button>) -> Self {
        self.options.push(OptionItem {
            label: button.action_label(),
            enabled: button.action_enabled(),
            checked: button.action_checked(),
            destructive: button.action_destructive(),
            callback: Rc::new(RefCell::new(Box::new(move || button.activate_from_menu()))),
        });
        self
    }
    fn button(&self) -> IconButton {
        let clicked = self.clicked.clone();
        IconButton::with_interaction(self.symbol, self.interaction.clone())
            .size(self.size)
            .tone(self.tone)
            .enabled(self.enabled)
            .accessibility_label(self.label.clone())
            .on_click(move || clicked.set(true))
    }

    pub(super) fn split_interaction(&self) -> ButtonInteractionState {
        self.interaction.button_state()
    }

    pub(super) fn is_open(&self) -> bool {
        self.request.get().is_some()
    }

    pub(super) fn split_trigger(&self, style: ButtonStyle, icon_extent: f32) -> Button {
        let clicked = self.clicked.clone();
        Button::with_interaction_and_label(self.split_interaction(), "")
            .leading_symbol(if self.is_open() {
                SymbolName::ChevronTop
            } else {
                self.symbol
            })
            .leading_symbol_extent(icon_extent)
            .style(style)
            .size(self.size)
            .enabled(self.enabled && !self.options.is_empty())
            .accessibility_label(self.label.clone())
            .shadow(crate::theme::ShadowStyle::None)
            .focus_ring(false)
            .omochi(false)
            .on_click(move || clicked.set(true))
    }

    pub(super) fn has_options(&self) -> bool {
        !self.options.is_empty()
    }

    pub(super) fn handle_trigger_event(
        &self,
        b: Rect,
        e: &ViewEvent,
        c: &mut EventContext<'_>,
        dispatch: impl FnOnce(&mut EventContext<'_>) -> EventResult,
    ) -> EventResult {
        if let ViewEvent::ReconcileComponents { retained } = e {
            if !retained.contains(&self.interaction.identity()) {
                self.request.set(None);
                self.active_options.borrow_mut().clear();
            }
            return dispatch(c);
        }
        if let ViewEvent::ContextMenuResult {
            request_id,
            command_id,
        } = e
        {
            if self.request.get() == Some(*request_id) {
                self.request.set(None);
                let options = core::mem::take(&mut *self.active_options.borrow_mut());
                if self.enabled {
                    if let Some(option) = command_id
                        .and_then(|id| id.checked_sub(1))
                        .and_then(|i| options.get(i as usize))
                        .filter(|o| o.enabled)
                    {
                        (option.callback.borrow_mut())();
                        c.request_redraw();
                    }
                }
                c.request_redraw_in(b);
                return EventResult::Consumed;
            }
        }
        let result = dispatch(c);
        if self.clicked.replace(false) && self.enabled && !self.options.is_empty() {
            let id = ContextMenuRequest::next_id();
            self.request.set(Some(id));
            self.active_options.replace(self.options.clone());
            c.show_context_menu(ContextMenuRequest {
                request_id: id,
                position: Point::new(b.origin.x, b.origin.y + b.size.height),
                items: self
                    .options
                    .iter()
                    .enumerate()
                    .map(|(i, o)| ContextMenuItem {
                        command_id: u32::try_from(i + 1).unwrap_or(u32::MAX),
                        label: o.label.clone(),
                        enabled: o.enabled,
                        checked: o.checked,
                        destructive: o.destructive,
                        separator: false,
                    })
                    .collect(),
            });
            c.request_redraw_in(b);
            return EventResult::Consumed;
        }
        result
    }
}
impl View for MenuButton {
    fn measure(&self, b: Constraints, c: &mut MeasureContext<'_>) -> Size {
        self.button().measure(b, c)
    }
    fn paint(&self, b: Rect, c: &mut PaintContext<'_>) {
        self.button().paint(b, c);
    }
    fn handle_event(&self, b: Rect, e: &ViewEvent, c: &mut EventContext<'_>) -> EventResult {
        self.handle_trigger_event(b, e, c, |c| self.button().handle_event(b, e, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accessibility::AccessibilityRole,
        draw_command::{DisplayList, DrawCommand},
        platform::{Key, KeyModifiers},
        theme::Theme,
        typography::TextMeasurer,
    };
    #[test]
    fn symbol_menu_has_button_semantics_without_visible_text_or_chevron() {
        let menu = MenuButton::new("More", SymbolName::More).option("Open", || {});
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut nodes = vec![];
        let mut list = DisplayList::new();
        let b = Rect::new(0., 0., 24., 24.);
        menu.paint(
            b,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        assert!(
            nodes
                .iter()
                .any(|n| n.role == AccessibilityRole::Button && n.label.as_deref() == Some("More"))
        );
        assert!(
            !list
                .commands()
                .iter()
                .any(|c| matches!(c, DrawCommand::DrawText { .. }))
        );
        assert_eq!(
            list.commands()
                .iter()
                .filter(|c| matches!(c, DrawCommand::DrawSvg { .. }))
                .count(),
            1
        );
    }
    #[test]
    fn keyboard_menu_dispatch_rejects_disabled_stale_and_repeated_results() {
        let count = Rc::new(Cell::new(0));
        let callback = count.clone();
        let menu = MenuButton::new("More", SymbolName::More)
            .disabled_option("Unavailable")
            .option("Open", move || callback.set(callback.get() + 1));
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut c = EventContext::new(&theme, &theme.typography, &mut text);
        let b = Rect::new(0., 0., 24., 24.);
        menu.handle_event(
            b,
            &ViewEvent::KeyboardFocusRequested { bounds: Some(b) },
            &mut c,
        );
        menu.handle_event(
            b,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut c,
        );
        let request = c
            .take_context_menu_request()
            .expect("keyboard activation opens native menu");
        menu.handle_event(
            b,
            &ViewEvent::ContextMenuResult {
                request_id: request.request_id + 1,
                command_id: Some(2),
            },
            &mut c,
        );
        assert_eq!(count.get(), 0);
        menu.handle_event(
            b,
            &ViewEvent::ContextMenuResult {
                request_id: request.request_id,
                command_id: Some(1),
            },
            &mut c,
        );
        assert_eq!(count.get(), 0);
        menu.handle_event(
            b,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut c,
        );
        let request = c.take_context_menu_request().unwrap();
        let result = ViewEvent::ContextMenuResult {
            request_id: request.request_id,
            command_id: Some(2),
        };
        menu.handle_event(b, &result, &mut c);
        menu.handle_event(b, &result, &mut c);
        assert_eq!(count.get(), 1);
    }
}

#[cfg(test)]
mod rebuild_tests {
    use super::*;
    use crate::{
        platform::{Key, KeyModifiers},
        theme::Theme,
        typography::TextMeasurer,
    };
    #[test]
    fn a_rebuilt_menu_dispatches_the_action_actually_shown_to_the_user() {
        let first = Rc::new(Cell::new(0));
        let replacement = Rc::new(Cell::new(0));
        let base = MenuButton::new("Window", SymbolName::More);
        let calls = first.clone();
        let shown = base
            .clone()
            .option("Original", move || calls.set(calls.get() + 1));
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let b = Rect::new(0.0, 0.0, 24.0, 24.0);
        shown.handle_event(
            b,
            &ViewEvent::KeyboardFocusRequested { bounds: Some(b) },
            &mut cx,
        );
        shown.handle_event(
            b,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut cx,
        );
        let request = cx.take_context_menu_request().unwrap();
        let calls = replacement.clone();
        let rebuilt = base
            .clone()
            .option("Replacement", move || calls.set(calls.get() + 1));
        let result = ViewEvent::ContextMenuResult {
            request_id: request.request_id,
            command_id: Some(1),
        };
        rebuilt.handle_event(b, &result, &mut cx);
        rebuilt.handle_event(b, &result, &mut cx);
        assert_eq!(first.get(), 1);
        assert_eq!(replacement.get(), 0);
    }
}

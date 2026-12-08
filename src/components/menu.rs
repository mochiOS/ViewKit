use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::layout::{IntoStackChild, StackAlignment, StackGap, ViewExt};
use crate::platform::Key;
use crate::theme::{Color, ShadowStyle, Theme};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{
    Button, ButtonInteractionState, ButtonStyle, Divider, HStack, Padding, Spacer, Surface, Text,
    Icon, Scroll, ScrollState, SymbolName, VStack, ZStackAlignment,
};

type Callback = Rc<RefCell<Box<dyn FnMut()>>>;

struct ViewRef<'a, V>
where
    V: View + ?Sized,
{
    view: &'a V,
}

impl<'a, V> ViewRef<'a, V>
where
    V: View + ?Sized,
{
    fn new(view: &'a V) -> Self {
        Self { view }
    }
}

impl<V> View for ViewRef<'_, V>
where
    V: View + ?Sized,
{
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.view.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.view.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.view.handle_event(bounds, event, context)
    }
}

pub struct MenuItem {
    compact: bool,
    label: String,
    shortcut: Option<String>,

    enabled: bool,
    danger: bool,
    checked: bool,
    frame: Option<Rc<Cell<Rect>>>,

    interaction: ButtonInteractionState,
    on_select: Option<Callback>,
}

impl MenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self::with_interaction(label, ButtonInteractionState::new())
    }

    /// Reuses the item's focus and pointer state across view rebuilds.
    pub fn with_interaction(label: impl Into<String>, interaction: ButtonInteractionState) -> Self {
        Self {
            compact: false,
            label: label.into(),
            shortcut: None,

            enabled: true,
            danger: false,
            checked: false,
            frame: None,

            interaction,
            on_select: None,
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn on_select(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_select = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn interaction(&self) -> &ButtonInteractionState {
        &self.interaction
    }

    fn minimum_height(&self, theme: &Theme) -> f32 {
        if self.compact {
            theme.menu.compact_row_height
        } else {
            theme.layout.compact_control_height
        }
    }

    fn button(&self, theme: &Theme) -> Button {
        let foreground = if !self.enabled {
            theme.menu.disabled_foreground
        } else if self.danger {
            theme.menu.danger_foreground
        } else {
            theme.menu.foreground
        };

        let shortcut_color = if self.enabled {
            theme.menu.secondary_foreground
        } else {
            theme.menu.disabled_foreground
        };

        let label = Text::label(self.label.clone())
            .accessibility_hidden(true)
            .color(foreground);
        let label = if self.compact {
            label
                .font_size(theme.menu.compact_font_size)
                .line_height(theme.menu.compact_row_height)
        } else {
            label
        };
        let mut content = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::Medium);
        if self.checked {
            content = content.child(
                Icon::new(SymbolName::Checkmark)
                    .size(theme.layout.compact_icon_size)
                    .color(foreground),
            );
        }
        content = content.child(label.layout().flex_grow(1.0));

        if let Some(shortcut) = self.shortcut.as_ref() {
            content = content.child(
                Text::caption(shortcut.clone())
                    .accessibility_hidden(true)
                    .color(shortcut_color),
            );
        }

        let style = if self.danger {
            ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground: theme.menu.danger_foreground,
            }
        } else {
            ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground: theme.menu.foreground,
            }
        };

        let mut button = Button::with_interaction(self.interaction.clone())
            .content_padding(false)
            .style(style)
            .radius(theme.menu.item_radius)
            .shadow(ShadowStyle::None)
            .alignment(ZStackAlignment::Leading)
            .enabled(self.enabled)
            .accessibility_role(AccessibilityRole::MenuItem)
            .accessibility_label(self.label.clone())
            .accessibility_value_option(self.shortcut.clone())
            .content(
                Padding::symmetric(
                    if self.compact {
                        0.0
                    } else {
                        theme.menu.item_horizontal_padding
                    },
                    if self.compact {
                        0.0
                    } else {
                        theme.menu.item_vertical_padding
                    },
                )
                .content(content),
            );

        if self.checked {
            button = button.accessibility_checked(true);
        }

        if let Some(on_select) = self.on_select.as_ref() {
            let on_select = Rc::clone(on_select);

            button = button.on_click(move || {
                (on_select.borrow_mut())();
            });
        }

        button
    }
}

impl View for MenuItem {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let minimum_height = self.minimum_height(context.theme);
        let measured = self.button(context.theme).measure(constraints, context);
        constraints.constrain(Size::new(measured.width, measured.height.max(minimum_height)))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if let Some(frame) = self.frame.as_ref() {
            frame.set(bounds);
        }
        self.button(context.theme).paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if self.frame.is_some()
            && matches!(event, ViewEvent::KeyboardFocusRequested { .. })
            && context.keyboard_focus_identity() == Some(self.interaction.identity())
        {
            // The dispatcher identifies the visible slice of a tall item.
            // Route focus to the same button using its full layout bounds.
            return self.button(context.theme).handle_event(
                bounds,
                &ViewEvent::KeyboardFocusRequested { bounds: Some(bounds) },
                context,
            );
        }
        self.button(context.theme)
            .handle_event(bounds, event, context)
    }
}

struct MenuFocus {
    interaction: ButtonInteractionState,
    frame: Option<Rc<Cell<Rect>>>,
}

impl MenuFocus {
    fn visible_in(&self, viewport: Rect) -> bool {
        self.frame.as_ref().is_none_or(|frame| {
            PaintContext::visible_accessibility_bounds(viewport, frame.get()).is_some()
        })
    }
}

pub struct Menu {
    content: Rc<VStack>,
    compact: bool,
    scroll: Option<ScrollState>,
    enabled_items: Vec<MenuFocus>,
    height: f32,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            compact: false,
            scroll: None,
            enabled_items: Vec::new(),
            height: 0.0,
            content: Rc::new(VStack::new()
                .alignment(StackAlignment::Stretch)
                .gap(StackGap::None)),
        }
    }
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects compact desktop presentation before adding items; other menus retain their defaults.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Fits the menu in a short viewport and reveals the keyboard-focused choice.
    /// Configure this before adding items so their geometry can be tracked.
    pub fn scrollable(mut self) -> Self {
        self.scroll = Some(ScrollState::new());
        self
    }

    /// Separates semantic groups with whitespace.
    pub fn group(mut self) -> Self {
        self.height += Theme::current().menu.compact_group_gap;
        let content = Rc::get_mut(&mut self.content).expect("layout is not retained while adding menu items");
        *content = std::mem::take(content).child(
            Spacer::new()
                .into_stack_child()
                .height(Theme::current().menu.compact_group_gap),
        );
        self
    }

    pub fn item(mut self, mut item: MenuItem) -> Self {
        item.compact = self.compact;
        self.height += item.minimum_height(&Theme::current());
        if item.enabled {
            if self.scroll.is_some() {
                item.frame = Some(Rc::new(Cell::new(Rect::new(0.0, 0.0, 0.0, 0.0))));
            }
            self.enabled_items.push(MenuFocus {
                interaction: item.interaction.clone(),
                frame: item.frame.clone(),
            });
        }
        let content = Rc::get_mut(&mut self.content).expect("layout is not retained while adding menu items");
        *content = std::mem::take(content).child(item);
        self
    }

    pub fn separator(mut self) -> Self {
        let spacing = Theme::current().spacing.extra_small;
        self.height += spacing * 2.0 + Theme::current().divider.thickness;
        let content = Rc::get_mut(&mut self.content).expect("layout is not retained while adding menu items");
        *content = std::mem::take(content)
            .child(Spacer::new().into_stack_child().height(spacing))
            .child(Divider::new())
            .child(Spacer::new().into_stack_child().height(spacing));

        self
    }

    /// Baseline height before wrapped labels and accessibility font scaling.
    /// Measure the view at its final width to lay out a popup.
    pub fn preferred_height(&self, theme: &Theme) -> f32 {
        self.height
            + 2.0
                * if self.compact {
                    theme.menu.compact_padding
                } else {
                    theme.card.compact_padding
                }
    }

    /// Hit-test the visible menu surface using the same continuous corners.
    pub fn contains(&self, bounds: Rect, point: crate::geometry::Point, theme: &Theme) -> bool {
        let radius = if self.compact {
            crate::theme::CornerRadius::Custom(theme.menu.compact_radius)
        } else {
            theme.menu.surface_radius
        };
        bounds.contains_rounded(
            radius.resolve(&theme.radius, bounds.size.width, bounds.size.height),
            point,
        )
    }

    fn scrolled_card(&self, state: &ScrollState, theme: &Theme) -> Surface<Scroll> {
        let (radius, padding) = if self.compact {
            (crate::theme::CornerRadius::Custom(theme.menu.compact_radius), theme.menu.compact_padding)
        } else {
            (theme.menu.surface_radius, theme.card.compact_padding)
        };
        Surface::floating().radius(radius).content(
            Scroll::new(state.clone()).content(
                Padding::all(padding).content(self.content.clone()),
            ),
        )
    }

    fn card(&self, theme: &Theme) -> Surface<Padding<ViewRef<'_, VStack>>> {
        Surface::floating()
            .radius(theme.menu.surface_radius)
            .content(Padding::all(theme.card.compact_padding).content(ViewRef::new(self.content.as_ref())))
    }
}

impl View for Menu {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        if self.compact {
            Padding::all(context.theme.menu.compact_padding)
                .content(ViewRef::new(self.content.as_ref()))
                .measure(constraints, context)
        } else {
            self.card(context.theme).measure(constraints, context)
        }
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::Menu, bounds);
        node.focus_scope = self.compact;
        context.record_accessibility(node);
        if let Some(scroll) = self.scroll.as_ref() {
            let card = self.scrolled_card(scroll, context.theme);
            context.with_accessibility_clip(bounds, |context| card.paint(bounds, context));
        } else if self.compact {
            Surface::floating()
                .radius(crate::theme::CornerRadius::Custom(
                    context.theme.menu.compact_radius,
                ))
                .paint(bounds, context);
            Padding::all(context.theme.menu.compact_padding)
                .content(ViewRef::new(self.content.as_ref()))
                .paint(bounds, context);
        } else {
            self.card(context.theme).paint(bounds, context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let enabled = &self.enabled_items;
        if let ViewEvent::KeyPressed {
            key: key @ (Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End),
            modifiers,
        } = event
            && modifiers.bits() == 0
            && !enabled.is_empty()
        {
            let count = enabled.len();
            let current = enabled.iter().position(|item| {
                item.interaction.is_focused() && item.visible_in(bounds)
            });
            let next = match key {
                Key::ArrowDown => current.map_or(0, |index| (index + 1) % count),
                Key::ArrowUp => current.map_or(count - 1, |index| (index + count - 1) % count),
                Key::Home => 0,
                Key::End => count - 1,
                _ => unreachable!("only menu navigation keys reach this branch"),
            };
            let item = &enabled[next];
            if let (Some(scroll), Some(frame)) = (self.scroll.as_ref(), item.frame.as_ref()) {
                let frame = frame.get();
                let top = frame.origin.y - bounds.origin.y;
                let bottom = top + frame.size.height - bounds.size.height;
                let advance = if top < 0.0 || frame.size.height > bounds.size.height {
                    top
                } else {
                    bottom.max(0.0)
                };
                scroll.scroll_by(0.0, advance);
            }
            context.request_keyboard_focus_after_layout(item.interaction.identity());
            return EventResult::Consumed;
        }
        if let Some(scroll) = self.scroll.as_ref() {
            if matches!(event, ViewEvent::KeyPressed { key: Key::Enter | Key::Space, .. })
                && !enabled.iter().any(|item| item.interaction.is_focused() && item.visible_in(bounds))
            {
                return EventResult::Ignored;
            }
            self.scrolled_card(scroll, context.theme).handle_event(bounds, event, context)
        } else if self.compact {
            Padding::all(context.theme.menu.compact_padding)
                .content(ViewRef::new(self.content.as_ref()))
                .handle_event(bounds, event, context)
        } else {
            self.card(context.theme())
                .handle_event(bounds, event, context)
        }
    }
}

#[cfg(test)]
mod compact_tests {
    use super::*;
    use crate::{
        platform::{Key, KeyModifiers},
        typography::TextMeasurer,
    };
    use std::cell::Cell;
    #[test]
    fn compact_menu_measures_scaled_labels_and_draws_separate_hit_targets() {
        use crate::draw_command::DisplayList;

        let menu = Menu::new().compact()
            .item(MenuItem::new("このシステムについての詳細情報"))
            .group()
            .item(MenuItem::new("設定"));
        let theme = Theme::current();
        let mut measurer = TextMeasurer::new();
        let mut size_at = |scale| {
            measurer.set_font_scale(scale);
            menu.measure(Constraints::loose(Size::new(200.0, 600.0)), &mut MeasureContext {
                theme: &theme, typography: &theme.typography, text_measurer: &mut measurer,
            })
        };
        let normal = size_at(1.0);
        let large = size_at(24.0 / 13.0);
        assert!(large.height > normal.height + theme.menu.compact_row_height);

        let mut nodes = Vec::new();
        let mut list = DisplayList::new();
        let bounds = Rect::new(0.0, 0.0, large.width, large.height);
        menu.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut measurer)
            .with_accessibility_nodes(&mut nodes));
        let rows: Vec<_> = nodes.iter().filter(|node| node.role == AccessibilityRole::MenuItem).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label.as_deref(), Some("このシステムについての詳細情報"));
        assert!(rows[0].bounds.size.height > rows[1].bounds.size.height);
        assert!(rows[0].bounds.origin.y + rows[0].bounds.size.height < rows[1].bounds.origin.y);
        assert!(rows[1].bounds.origin.y + rows[1].bounds.size.height <= large.height);
    }

    #[test]
    fn menu_keyboard_traverses_enabled_actions_at_both_densities() {
        use crate::draw_command::DisplayList;
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;

        for compact in [false, true] {
            for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
                let first = ButtonInteractionState::new();
                let last = ButtonInteractionState::new();
                let activated = Rc::new(Cell::new(false));
                let activated_by_last = Rc::clone(&activated);
                let menu = if compact {
                    Menu::new().compact()
                } else {
                    Menu::new()
                }
                    .item(MenuItem::with_interaction("Open", first.clone()))
                    .item(MenuItem::new("Unavailable").enabled(false).on_select(|| {
                        panic!("A disabled menu action received keyboard activation");
                    }))
                    .separator()
                    .item(MenuItem::with_interaction("保存", last.clone()).on_select(move || {
                        activated_by_last.set(true);
                    }));
                let mut text = TextMeasurer::new();
                let size = menu.measure(
                    Constraints::loose(Size::new(260.0, 400.0)),
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text,
                    },
                );
                let bounds = Rect::new(0.0, 0.0, size.width, size.height);
                let mut nodes = Vec::new();
                menu.paint(
                    bounds,
                    &mut PaintContext::new(
                        &mut DisplayList::new(), &theme, &theme.typography, &mut text,
                    ).with_accessibility_nodes(&mut nodes),
                );
                let mut dispatcher = EventDispatcher::new();
                let mut event = EventContext::new(&theme, &theme.typography, &mut text);
                dispatcher.dispatch(&menu, bounds, &PlatformEvent::Focused(true), &mut event);
                dispatcher.set_accessibility_nodes(&nodes);
                let pressed = |key| PlatformEvent::KeyPressed {
                    key,
                    modifiers: KeyModifiers::default(),
                };
                // Compact menus already focus the first item when their focus scope opens.
                let first_key = if compact { Key::Home } else { Key::ArrowDown };
                for (key, first_expected) in [
                    (first_key, true),
                    (Key::ArrowDown, false),
                    (Key::ArrowDown, true),
                    (Key::ArrowUp, false),
                    (Key::Home, true),
                    (Key::End, false),
                ] {
                    dispatcher.dispatch(&menu, bounds, &pressed(key), &mut event);
                    dispatcher.set_accessibility_nodes(&nodes);
                    dispatcher.deliver_pending_keyboard_focus(&menu, bounds, &mut event);
                    assert_eq!(
                        (first.is_focused(), last.is_focused()),
                        (first_expected, !first_expected),
                        "menu keyboard focus failed for {key:?}, compact={compact}"
                    );
                }
                assert!(!activated.get());
                dispatcher.dispatch(&menu, bounds, &pressed(Key::Enter), &mut event);
                assert!(activated.get());
            }
        }
    }

    #[test]
    fn scrollable_menu_reveals_the_last_keyboard_target_and_keeps_its_check_state() {
        use crate::draw_command::DisplayList;
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;

        let theme = Theme::MATERIAL_LIGHT;
        let mut menu = Menu::new().scrollable();
        let selected = Rc::new(Cell::new(None));
        for number in 1..=14 {
            let selected = selected.clone();
            menu = menu.item(MenuItem::new(format!("Item {number}"))
                .checked(number == 14)
                .on_select(move || selected.set(Some(number))));
        }
        let bounds = Rect::new(20.0, 20.0, 280.0, 160.0);
        let mut text = TextMeasurer::new();
        let paint = || {
            let mut display = DisplayList::new();
            let mut text = TextMeasurer::new();
            text.set_font_scale(24.0 / 13.0);
            let mut nodes = Vec::new();
            menu.paint(bounds, &mut PaintContext::new(
                &mut display, &theme, &theme.typography, &mut text,
            ).with_accessibility_nodes(&mut nodes));
            nodes
        };
        let nodes = paint();
        assert!(nodes.iter().any(|node| node.label.as_deref() == Some("Item 1")));
        assert!(!nodes.iter().any(|node| node.label.as_deref() == Some("Item 14")));
        text.set_font_scale(24.0 / 13.0);
        let mut input = EventContext::new(&theme, &theme.typography, &mut text);
        let mut dispatcher = EventDispatcher::new();
        let key = |key| PlatformEvent::KeyPressed { key, modifiers: KeyModifiers::default() };
        dispatcher.dispatch(&menu, bounds, &PlatformEvent::Focused(true), &mut input);
        dispatcher.set_accessibility_nodes(&nodes);
        dispatcher.dispatch(&menu, bounds, &key(Key::End), &mut input);
        let nodes = paint();
        let last = nodes.iter().find(|node| node.label.as_deref() == Some("Item 14")).unwrap();
        assert_eq!(last.checked, Some(true));
        assert_eq!(bounds.intersection(last.bounds), Some(last.bounds));
        dispatcher.set_accessibility_nodes(&nodes);
        dispatcher.dispatch(&menu, bounds, &key(Key::Enter), &mut input);
        assert_eq!(selected.get(), Some(14));
        dispatcher.dispatch(&menu, bounds, &PlatformEvent::PointerMoved { x: 100.0, y: 80.0 }, &mut input);
        dispatcher.dispatch(&menu, bounds, &PlatformEvent::Scroll { delta_x: 0.0, delta_y: -5000.0 }, &mut input);
        assert!(paint().iter().any(|node| node.label.as_deref() == Some("Item 1")));
    }

    #[test]
    fn oversized_zoomed_item_can_be_focused_and_activated() {
        use crate::draw_command::DisplayList;
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for compact in [false, true] {
                let first = ButtonInteractionState::new();
                let long = ButtonInteractionState::new();
                let label = "アプリケーションの詳細な設定を確認してから開きます。".repeat(12);
                let selected = Rc::new(Cell::new(false));
                let target = Rc::clone(&selected);
                let menu = Menu::new().scrollable();
                let menu = if compact { menu.compact() } else { menu };
                let menu = menu
                    .item(MenuItem::with_interaction("Back", first.clone()))
                    .item(MenuItem::new("利用不可").enabled(false))
                    .item(MenuItem::with_interaction(&label, long.clone())
                        .on_select(move || target.set(true)));
                let bounds = Rect::new(20.0, 20.0, 220.0, 135.0);
                let paint = || {
                    let mut display = DisplayList::new();
                    let mut text = TextMeasurer::new();
                    text.set_font_scale(24.0 / 13.0);
                    let mut nodes = Vec::new();
                    menu.paint(bounds, &mut PaintContext::new(
                        &mut display, &theme, &theme.typography, &mut text,
                    ).with_accessibility_nodes(&mut nodes));
                    nodes
                };
                let mut text = TextMeasurer::new();
                text.set_font_scale(24.0 / 13.0);
                let mut context = EventContext::new(&theme, &theme.typography, &mut text);
                let mut dispatcher = EventDispatcher::new();
                let press = |key| PlatformEvent::KeyPressed { key, modifiers: KeyModifiers::default() };
                dispatcher.dispatch(&menu, bounds, &PlatformEvent::Focused(true), &mut context);
                let nodes = paint();
                dispatcher.set_accessibility_nodes(&nodes);
                assert!(menu.enabled_items.last().unwrap().frame.as_ref().unwrap().get().size.height
                    > bounds.size.height, "fixture menu item must be taller than its viewport");
                assert!(!nodes.iter().any(|node| node.identity == Some(long.identity())));

                for (key, expect_long) in [(Key::End, true), (Key::ArrowUp, false), (Key::ArrowDown, true)] {
                    assert!(dispatcher.dispatch(&menu, bounds, &press(key), &mut context).is_consumed());
                    let nodes = paint();
                    dispatcher.set_accessibility_nodes(&nodes);
                    dispatcher.deliver_pending_keyboard_focus(&menu, bounds, &mut context);
                    if expect_long {
                        let node = nodes.iter().find(|node| node.identity == Some(long.identity()))
                            .expect("oversized visible menu item was dropped from the keyboard focus order");
                        assert_eq!(node.bounds.size.height, bounds.size.height);
                        assert_eq!(bounds.intersection(node.bounds), Some(node.bounds));
                        assert_eq!(node.label.as_deref(), Some(label.as_str()));
                        assert!(long.is_focused());
                    } else {
                        assert!(first.is_focused());
                        assert!(!long.is_focused());
                    }
                }
                assert!(dispatcher.dispatch(&menu, bounds, &press(Key::Enter), &mut context).is_consumed());
                assert!(selected.get());
            }
        }
    }

    #[test]
    fn compact_items_activate_by_keyboard_but_disabled_user_label_does_not() {
        let calls = Rc::new(Cell::new(0));
        let callback_calls = Rc::clone(&calls);
        let menu = Menu::new()
            .compact()
            .item(
                MenuItem::new("User")
                    .enabled(false)
                    .on_select(|| panic!("disabled item activated")),
            )
            .item(
                MenuItem::new("Settings")
                    .on_select(move || callback_calls.set(callback_calls.get() + 1)),
            );
        let theme = Theme::current();
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
        let bounds = Rect::new(15.0, 47.0, 150.0, menu.preferred_height(&theme));
        let item_bounds = |index: f32| {
            Rect::new(
                bounds.origin.x + theme.menu.compact_padding,
                bounds.origin.y
                    + theme.menu.compact_padding
                    + theme.menu.compact_row_height * index,
                bounds.size.width - theme.menu.compact_padding * 2.0,
                theme.menu.compact_row_height,
            )
        };
        menu.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(item_bounds(0.0)),
            },
            &mut context,
        );
        menu.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut context,
        );
        assert_eq!(calls.get(), 0);
        menu.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(item_bounds(1.0)),
            },
            &mut context,
        );
        menu.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut context,
        );
        assert_eq!(calls.get(), 1);
    }
}

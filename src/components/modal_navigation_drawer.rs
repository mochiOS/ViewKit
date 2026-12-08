//! Layered primary navigation for applications with a leading-edge menu.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    animation::VisibilityTransition,
    draw_command::DrawCommand,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Point, Rect, Size},
    platform::{Key, PointerButton, TouchPhase},
    state::State,
    theme::{Color, CornerRadius, ModalDrawerTokens, ModalRailTokens, NavigationTokens},
    view::{Constraints, MeasureContext, PaintContext, View},
};

use super::{
    ButtonSize, IconButton, IconButtonInteractionState, NavigationDestinations,
    NavigationPresentation, Rectangle, RectangleColor, SymbolName,
};

const EDGE_GESTURE_WIDTH: f32 = 24.0;
const TOUCH_SLOP: f32 = 12.0;
const SWIPE_VELOCITY: f32 = 400.0;
const VELOCITY_WINDOW: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScrimPress {
    Pointer,
    Touch(u64),
}

#[derive(Default)]
struct DrawerInteraction {
    transition: VisibilityTransition,
    progress: f32,
    scrim_press: Option<ScrimPress>,
    drag: Option<DrawerDrag>,
    rail_width: Option<f32>,
}

struct DrawerDrag {
    id: u64,
    origin: Point,
    initial_progress: f32,
    progress: Option<f32>,
    last_x: f32,
    last_move: Instant,
    velocity: f32,
}

impl DrawerDrag {
    fn update(&mut self, position: Point, width: f32, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last_move);
        if !elapsed.is_zero() {
            self.velocity = (position.x - self.last_x) / elapsed.as_secs_f32();
        }
        self.last_x = position.x;
        self.last_move = now;
        self.progress =
            Some((self.initial_progress + (position.x - self.origin.x) / width).clamp(0.0, 1.0));
    }

    fn settle_open(&self, progress: f32, now: Instant) -> bool {
        if now.saturating_duration_since(self.last_move) <= VELOCITY_WINDOW
            && self.velocity.abs() >= SWIPE_VELOCITY
        {
            self.velocity > 0.0
        } else {
            progress >= 0.5
        }
    }
}

/// Retain this state across view rebuilds to preserve an ongoing open or close transition.
#[derive(Clone)]
pub struct NavigationDrawerState {
    open: State<bool>,
    interaction: Rc<RefCell<DrawerInteraction>>,
}

impl NavigationDrawerState {
    pub fn new(open: bool) -> Self {
        Self {
            open: State::new(open),
            interaction: Rc::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn set_open(&self, open: bool) {
        if self.open.set_if_changed(open) {
            let mut interaction = self.interaction.borrow_mut();
            interaction.scrim_press = None;
            interaction.drag = None;
        }
    }
}

impl Default for NavigationDrawerState {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Covers the content with a scrim while presenting destinations in a drawer.
/// Activate a destination, press Escape, tap outside, or swipe left to close it.
/// A touch swipe from the leading edge opens it when gestures are enabled.
pub struct ModalNavigationDrawer<Content> {
    state: NavigationDrawerState,
    destinations: NavigationDestinations,
    content: Content,
    label: Option<String>,
    gestures_enabled: bool,
    rail: Option<WideRail>,
}

struct WideRail {
    collapsed_destinations: NavigationDestinations,
    hide_on_collapse: bool,
    toggle: IconButtonInteractionState,
    expand_label: String,
    collapse_label: String,
}

struct ModalNavigationLayout {
    panel: ModalDrawerTokens,
    rail: Option<ModalRailTokens>,
    collapsed: Option<NavigationTokens>,
}

impl ModalNavigationLayout {
    fn collapsed_bounds(&self, bounds: Rect) -> Rect {
        let width = self.collapsed.as_ref().map_or(0.0, |tokens| tokens.width);
        Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            width.min(bounds.size.width),
            bounds.size.height,
        )
    }

    fn content_bounds(&self, bounds: Rect) -> Rect {
        let inset = self.collapsed_bounds(bounds).size.width;
        Rect::new(
            bounds.origin.x + inset,
            bounds.origin.y,
            bounds.size.width - inset,
            bounds.size.height,
        )
    }

    fn panel_bounds(&self, bounds: Rect, progress: f32) -> Rect {
        if self.collapsed.is_some() {
            let width = self.collapsed_bounds(bounds).size.width;
            Rect::new(
                bounds.origin.x,
                bounds.origin.y,
                width + (self.panel.navigation.width - width) * progress,
                bounds.size.height,
            )
        } else {
            drawer_bounds(bounds, self.panel.navigation.width, progress)
        }
    }
}

impl<Content> ModalNavigationDrawer<Content> {
    pub fn new(
        state: NavigationDrawerState,
        destinations: NavigationDestinations,
        content: Content,
    ) -> Self {
        let destinations = destinations
            .presentation(NavigationPresentation::Drawer)
            .dismiss_after_selection(state.open.clone());
        Self {
            state,
            destinations,
            content,
            label: None,
            gestures_enabled: true,
            rail: None,
        }
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn gestures_enabled(mut self, enabled: bool) -> Self {
        self.gestures_enabled = enabled;
        self
    }

    fn layout(
        &self,
        bounds: Rect,
        context: &mut MeasureContext<'_>,
        measure_width: bool,
    ) -> ModalNavigationLayout {
        let theme = context.theme;
        let Some(rail) = &self.rail else {
            return ModalNavigationLayout {
                panel: theme.design_system.modal_navigation_drawer(theme),
                rail: None,
                collapsed: None,
            };
        };
        let mut tokens = theme.design_system.modal_wide_navigation_rail(theme);
        let limit = bounds.size.width.min(tokens.maximum_width);
        let mut interaction = self.state.interaction.borrow_mut();
        if measure_width {
            interaction.rail_width = Some(self.destinations.preferred_rail_width(
                &tokens.panel.navigation,
                limit,
                context,
            ));
        }
        tokens.panel.navigation.width = interaction
            .rail_width
            .unwrap_or(tokens.panel.navigation.width)
            .min(limit);
        let collapsed = (!rail.hide_on_collapse).then(|| {
            theme
                .design_system
                .navigation(theme, NavigationPresentation::CollapsedRail)
        });
        ModalNavigationLayout {
            panel: tokens.panel,
            rail: Some(tokens),
            collapsed,
        }
    }

    fn rail_toggle(&self, expanding: bool, foreground: Color) -> IconButton {
        let rail = self.rail.as_ref().expect("wide rail toggle");
        let state = self.state.clone();
        let (symbol, label) = if expanding {
            (SymbolName::Menu, &rail.expand_label)
        } else {
            (SymbolName::MenuOpen, &rail.collapse_label)
        };
        IconButton::with_interaction(symbol, rail.toggle.clone())
            .size(ButtonSize::Large)
            .foreground(foreground)
            .accessibility_label(label.clone())
            .on_click(move || state.set_open(expanding))
    }

    fn rail_header(
        &self,
        panel: Rect,
        navigation: &mut NavigationTokens,
        tokens: &ModalRailTokens,
    ) -> Rect {
        let size = tokens.toggle_size.min(panel.size.width);
        let left = tokens.toggle_inset.min((panel.size.width - size) * 0.5);
        let header = Rect::new(
            panel.origin.x + left,
            panel.origin.y + navigation.top,
            size,
            size.min((panel.size.height - navigation.top).max(0.0)),
        );
        navigation.top += tokens.toggle_size + tokens.header_gap;
        header
    }

    fn paint_rail(
        &self,
        panel: Rect,
        header: Rect,
        destinations: &NavigationDestinations,
        navigation: &NavigationTokens,
        expanding: bool,
        context: &mut PaintContext<'_>,
    ) {
        destinations.paint_with_header(panel, navigation, context, |context| {
            self.rail_toggle(expanding, navigation.inactive)
                .paint(header, context);
        });
    }

    fn handle_drag(
        &self,
        bounds: Rect,
        width: f32,
        tokens: &ModalDrawerTokens,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> bool {
        if !self.gestures_enabled || width <= 0.0 {
            return false;
        }
        let open = self.state.is_open();
        let now = Instant::now();
        let mut interaction = self.state.interaction.borrow_mut();
        let (id, phase, position) = match *event {
            ViewEvent::Touch {
                id,
                phase,
                position,
            } => (id, phase, position),
            ViewEvent::FocusChanged { focused: false }
            | ViewEvent::KeyPressed {
                key: Key::Escape, ..
            } if interaction.drag.is_some() => {
                let drag = interaction.drag.take().expect("active drag");
                if let Some(progress) = drag.progress {
                    let motion = if open { tokens.open } else { tokens.close };
                    interaction
                        .transition
                        .settle_from(progress, open, motion, now);
                    context.request_redraw_in(bounds);
                }
                return false;
            }
            _ => return false,
        };
        if phase == TouchPhase::Started {
            if interaction.drag.is_none()
                && bounds.contains(position)
                && (open || position.x - bounds.origin.x <= EDGE_GESTURE_WIDTH)
            {
                interaction.drag = Some(DrawerDrag {
                    id,
                    origin: position,
                    initial_progress: interaction.progress,
                    progress: None,
                    last_x: position.x,
                    last_move: now,
                    velocity: 0.0,
                });
            }
            return false;
        }
        let Some(drag) = interaction.drag.as_mut().filter(|drag| drag.id == id) else {
            return false;
        };
        if phase == TouchPhase::Moved {
            if drag.progress.is_none() {
                let dx = position.x - drag.origin.x;
                let dy = (position.y - drag.origin.y).abs();
                if dy >= TOUCH_SLOP && dy > dx.abs() {
                    interaction.drag = None;
                    interaction.scrim_press = None;
                    return false;
                }
                if dx.abs() < TOUCH_SLOP || dx.abs() < dy || open == (dx > 0.0) {
                    return false;
                }
            }
            drag.update(position, width, now);
            interaction.scrim_press = None;
            context.request_redraw_in(bounds);
            return true;
        }
        let drag = interaction.drag.take().expect("matched drawer gesture");
        let Some(progress) = drag.progress else {
            return false;
        };
        let target = if phase == TouchPhase::Cancelled {
            open
        } else {
            drag.settle_open(progress, now)
        };
        let motion = if target { tokens.open } else { tokens.close };
        interaction
            .transition
            .settle_from(progress, target, motion, now);
        drop(interaction);
        self.state.set_open(target);
        context.request_redraw_in(bounds);
        true
    }
}

fn drawer_bounds(bounds: Rect, width: f32, progress: f32) -> Rect {
    let width = width.min(bounds.size.width);
    Rect::new(
        bounds.origin.x - width * (1.0 - progress),
        bounds.origin.y,
        width,
        bounds.size.height,
    )
}

impl<Content: View> View for ModalNavigationDrawer<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        if !self
            .rail
            .as_ref()
            .is_some_and(|rail| !rail.hide_on_collapse)
        {
            return self.content.measure(constraints, context);
        }
        let collapsed = context
            .theme
            .design_system
            .navigation(context.theme, NavigationPresentation::CollapsedRail);
        let width = collapsed.width.min(constraints.maximum.width);
        let body = self.content.measure(
            Constraints::new(
                Size::new(
                    (constraints.minimum.width - width).max(0.0),
                    constraints.minimum.height,
                ),
                Size::new(
                    (constraints.maximum.width - width).max(0.0),
                    constraints.maximum.height,
                ),
            ),
            context,
        );
        constraints.constrain(Size::new(body.width + width, body.height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let theme = context.theme;
        let layout = self.layout(
            bounds,
            &mut MeasureContext {
                theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
            true,
        );
        let tokens = &layout.panel;
        let open = self.state.is_open();
        let motion = if open { tokens.open } else { tokens.close };
        let progress = {
            let mut interaction = self.state.interaction.borrow_mut();
            let (progress, redraw) = match interaction.drag.as_ref().and_then(|drag| drag.progress)
            {
                Some(progress) => (progress, None),
                None => interaction.transition.sample(open, motion, Instant::now()),
            };
            if let Some(redraw) = redraw {
                context.request_redraw_in_at(bounds, redraw);
            }
            interaction.progress = progress.clamp(0.0, 1.0);
            interaction.progress
        };
        let content = layout.content_bounds(bounds);
        if !open && progress == 0.0 {
            if let (Some(options), Some(tokens), Some(mut navigation)) =
                (&self.rail, &layout.rail, layout.collapsed)
            {
                let rail = layout.collapsed_bounds(bounds);
                let header = self.rail_header(rail, &mut navigation, tokens);
                self.paint_rail(
                    rail,
                    header,
                    &options.collapsed_destinations,
                    &navigation,
                    true,
                    context,
                );
            }
            self.content.paint(content, context);
            return;
        }

        context.without_accessibility(|context| self.content.paint(content, context));
        if progress == 0.0 || bounds.is_empty() {
            return;
        }
        let mut node = AccessibilityNode::new(AccessibilityRole::Dialog, bounds);
        node.label = self.label.clone();
        node.focus_scope = true;
        context.record_accessibility(node);
        context.display_list.push(DrawCommand::FillRect {
            rect: bounds,
            color: tokens
                .scrim
                .with_alpha((f32::from(tokens.scrim.alpha) * progress).round() as u8),
        });
        context
            .display_list
            .push(DrawCommand::PushClip { rect: bounds });
        let panel = layout.panel_bounds(bounds, progress);
        if let (Some(options), Some(rail)) = (&self.rail, &layout.rail) {
            let mut navigation = tokens.navigation;
            let mut destinations = &self.destinations;
            if let Some(collapsed) = layout.collapsed
                && progress < rail.label_transition
            {
                navigation = NavigationTokens {
                    surface: navigation.surface,
                    container_radii: navigation.container_radii,
                    ..collapsed
                };
                destinations = &options.collapsed_destinations;
            }
            let header = self.rail_header(panel, &mut navigation, rail);
            Rectangle::new()
                .color(RectangleColor::Custom(Color::TRANSPARENT))
                .radius(CornerRadius::Custom(navigation.container_radii[0]))
                .shadow(rail.shadow)
                .paint(panel, context);
            if progress >= 1.0 {
                self.paint_rail(panel, header, destinations, &navigation, false, context);
            } else {
                context.without_accessibility(|context| {
                    self.paint_rail(panel, header, destinations, &navigation, false, context);
                });
            }
        } else {
            self.destinations
                .paint_with_tokens(panel, &tokens.navigation, context);
        }
        context.display_list.push(DrawCommand::PopClip);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let layout = self.layout(bounds, &mut context.measure_context(), false);
        let tokens = &layout.panel;
        if self.handle_drag(
            bounds,
            tokens.navigation.width.min(bounds.size.width),
            tokens,
            event,
            context,
        ) {
            return EventResult::Consumed;
        }
        let open = self.state.is_open();
        let progress = self.state.interaction.borrow().progress;
        let content = layout.content_bounds(bounds);
        if !open && progress == 0.0 {
            let mut result = EventResult::Ignored;
            if let (Some(options), Some(tokens), Some(mut navigation)) =
                (&self.rail, &layout.rail, layout.collapsed)
            {
                let rail = layout.collapsed_bounds(bounds);
                let header = self.rail_header(rail, &mut navigation, tokens);
                result = self
                    .rail_toggle(true, navigation.inactive)
                    .handle_event(header, event, context)
                    .merge(options.collapsed_destinations.handle_event_with_tokens(
                        rail,
                        &navigation,
                        event,
                        context,
                    ));
                if event.position().is_some_and(|point| rail.contains(point))
                    && matches!(
                        event,
                        ViewEvent::PointerPressed { .. } | ViewEvent::PointerFocusRequested { .. }
                    )
                {
                    return result;
                }
            }
            return result.merge(self.content.handle_event(content, event, context));
        }
        if matches!(event, ViewEvent::ReconcileComponents { .. }) {
            self.content.handle_event(content, event, context);
        }
        if !open {
            return EventResult::Consumed;
        }

        let panel = layout.panel_bounds(bounds, progress);
        let outside = event
            .position()
            .is_some_and(|point| bounds.contains(point) && !panel.contains(point));
        let dismiss = {
            let mut interaction = self.state.interaction.borrow_mut();
            match event {
                ViewEvent::KeyPressed {
                    key: Key::Escape, ..
                } => true,
                ViewEvent::PointerPressed {
                    button: PointerButton::Primary,
                    ..
                } if outside => {
                    interaction.scrim_press = Some(ScrimPress::Pointer);
                    return EventResult::Consumed;
                }
                ViewEvent::Touch {
                    id,
                    phase: TouchPhase::Started,
                    ..
                } if outside => {
                    interaction.scrim_press = Some(ScrimPress::Touch(*id));
                    return EventResult::Consumed;
                }
                ViewEvent::PointerReleased {
                    button: PointerButton::Primary,
                    ..
                } if interaction.scrim_press == Some(ScrimPress::Pointer) => {
                    interaction.scrim_press = None;
                    if !outside {
                        return EventResult::Consumed;
                    }
                    true
                }
                ViewEvent::Touch {
                    id,
                    phase: TouchPhase::Ended | TouchPhase::Cancelled,
                    ..
                } if interaction.scrim_press == Some(ScrimPress::Touch(*id)) => {
                    interaction.scrim_press = None;
                    if !outside
                        || matches!(
                            event,
                            ViewEvent::Touch {
                                phase: TouchPhase::Cancelled,
                                ..
                            }
                        )
                    {
                        return EventResult::Consumed;
                    }
                    true
                }
                ViewEvent::FocusChanged { focused: false } | ViewEvent::PointerLeft => {
                    interaction.scrim_press = None;
                    false
                }
                _ => false,
            }
        };
        if dismiss {
            self.state.set_open(false);
            context.request_redraw();
        } else if progress > 0.0 {
            let result = if let Some(rail) = &layout.rail {
                if progress < 1.0 {
                    return EventResult::Consumed;
                }
                let mut navigation = tokens.navigation;
                let header = self.rail_header(panel, &mut navigation, rail);
                self.rail_toggle(false, navigation.inactive)
                    .handle_event(header, event, context)
                    .merge(self.destinations.handle_event_with_tokens(
                        panel,
                        &navigation,
                        event,
                        context,
                    ))
            } else {
                self.destinations.handle_event_with_tokens(
                    panel,
                    &tokens.navigation,
                    event,
                    context,
                )
            };
            if matches!(event, ViewEvent::KeyPressed { key: Key::Tab, .. }) {
                // Let the dispatcher traverse the focus scope instead of swallowing Tab.
                return result;
            }
            if let ViewEvent::Touch { id, position, .. } = event
                && panel.contains(*position)
                && self.state.interaction.borrow().scrim_press != Some(ScrimPress::Touch(*id))
            {
                // The dispatcher turns unclaimed touch events into pointer input for buttons.
                return result;
            }
        }
        EventResult::Consumed
    }
}

/// Retain across view rebuilds so the rail keeps its transition and keyboard focus.
#[derive(Clone, Default)]
pub struct WideNavigationRailState {
    overlay: NavigationDrawerState,
    toggle: IconButtonInteractionState,
}

impl WideNavigationRailState {
    pub fn new(expanded: bool) -> Self {
        Self {
            overlay: NavigationDrawerState::new(expanded),
            toggle: IconButtonInteractionState::new(),
        }
    }

    pub fn is_expanded(&self) -> bool {
        self.overlay.is_open()
    }

    pub fn set_expanded(&self, expanded: bool) {
        self.overlay.set_open(expanded);
    }
}

/// The collapsed rail reserves a fixed column. The expanded rail overlays
/// content and restricts focus until dismissed. A standalone rail can slide offscreen.
pub struct ModalWideNavigationRail<Content> {
    overlay: ModalNavigationDrawer<Content>,
}

impl<Content> ModalWideNavigationRail<Content> {
    pub fn new(
        state: WideNavigationRailState,
        destinations: NavigationDestinations,
        content: Content,
    ) -> Self {
        let collapsed_destinations = destinations
            .clone()
            .presentation(NavigationPresentation::CollapsedRail);
        let destinations = destinations
            .presentation(NavigationPresentation::ExpandedRail)
            .dismiss_after_selection(state.overlay.open.clone());
        Self {
            overlay: ModalNavigationDrawer {
                state: state.overlay,
                destinations,
                content,
                label: None,
                gestures_enabled: false,
                rail: Some(WideRail {
                    collapsed_destinations,
                    hide_on_collapse: false,
                    toggle: state.toggle,
                    expand_label: "Expand navigation".to_owned(),
                    collapse_label: "Collapse navigation".to_owned(),
                }),
            },
        }
    }

    /// A standalone rail leaves the entire viewport to the application while
    /// collapsed and supports touch swipes from the leading edge.
    pub fn hide_on_collapse(mut self, hide: bool) -> Self {
        self.overlay
            .rail
            .as_mut()
            .expect("wide rail options")
            .hide_on_collapse = hide;
        self.overlay.gestures_enabled = hide;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.overlay.label = Some(label.into());
        self
    }

    pub fn toggle_labels(mut self, expand: impl Into<String>, collapse: impl Into<String>) -> Self {
        let rail = self.overlay.rail.as_mut().expect("wide rail options");
        rail.expand_label = expand.into();
        rail.collapse_label = collapse.into();
        self
    }
}

impl<Content: View> View for ModalWideNavigationRail<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.overlay.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.overlay.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.overlay.handle_event(bounds, event, context)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        draw_command::DisplayList,
        event::EventDispatcher,
        geometry::Point,
        platform::{KeyModifiers, PlatformEvent},
        theme::{Color, Theme},
        typography::TextMeasurer,
        view::RedrawSchedule,
    };

    use crate::components::{Button, SymbolName};

    struct RailBody {
        button: Button,
        painted: Rc<RefCell<Option<Rect>>>,
    }

    impl View for RailBody {
        fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
            self.button.measure(constraints, context)
        }

        fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
            *self.painted.borrow_mut() = Some(bounds);
            self.button.paint(bounds, context);
        }

        fn handle_event(
            &self,
            bounds: Rect,
            event: &ViewEvent,
            context: &mut EventContext<'_>,
        ) -> EventResult {
            self.button.handle_event(bounds, event, context)
        }
    }

    fn capture_rail(
        view: &impl View,
        bounds: Rect,
        theme: &Theme,
        text: &mut TextMeasurer,
    ) -> (DisplayList, Vec<AccessibilityNode>) {
        let mut display = DisplayList::new();
        let mut nodes = Vec::new();
        view.paint(
            bounds,
            &mut PaintContext::new(&mut display, theme, &theme.typography, text)
                .with_accessibility_nodes(&mut nodes),
        );
        (display, nodes)
    }

    #[test]
    fn modal_wide_rail_keeps_body_geometry_and_restricts_focus() {
        let bounds = Rect::new(10.0, 12.0, 650.0, 420.0);
        let body_bounds = Rect::new(106.0, 12.0, 554.0, 420.0);
        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            theme.motion = theme.motion.reduced();
            let state = WideNavigationRailState::default();
            let selection = State::new(0);
            let painted = Rc::new(RefCell::new(None));
            let body_clicks = State::new(0);
            let clicks = body_clicks.clone();
            let rail = ModalWideNavigationRail::new(
                state.clone(),
                NavigationDestinations::new(selection.binding())
                    .item(0, "General", SymbolName::Settings, true)
                    .item(1, "Files", SymbolName::Folder, true)
                    .item(2, "システム情報", SymbolName::Info, true),
                RailBody {
                    button: Button::new("Editor")
                        .on_click(move || clicks.update(|count| *count += 1)),
                    painted: painted.clone(),
                },
            )
            .accessibility_label("Sections")
            .toggle_labels("Expand sections", "Collapse sections");

            let mut text = TextMeasurer::new();
            let (collapsed, nodes) = capture_rail(&rail, bounds, &theme, &mut text);
            assert_eq!(*painted.borrow(), Some(body_bounds));
            assert!(collapsed.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedCornersRect { rect, radii, .. } if rect.size.width == 96.0 && *radii == [0.0; 4])));
            assert!(
                nodes
                    .iter()
                    .any(|node| node.label.as_deref() == Some("Editor"))
            );
            let toggle = nodes
                .iter()
                .find(|node| node.label.as_deref() == Some("Expand sections"))
                .unwrap();
            assert_eq!(toggle.bounds, Rect::new(34.0, 56.0, 48.0, 48.0));
            assert!(collapsed.commands().iter().any(|command| matches!(command,
                DrawCommand::DrawText { command } if command.text == "システム情報")));
            let menu_symbol = theme.symbols.resolve(SymbolName::Menu).unwrap();
            assert!(collapsed.commands().iter().any(|command| matches!(command,
                DrawCommand::DrawSvg { command }
                    if command.svg == menu_symbol && command.tint == Some(theme.colors.text_secondary))));

            let mut dispatch = EventDispatcher::new();
            let keyboard = |key| PlatformEvent::KeyPressed {
                key,
                modifiers: KeyModifiers::default(),
            };
            let release = |key| PlatformEvent::KeyReleased {
                key,
                modifiers: KeyModifiers::default(),
            };
            {
                let mut events = EventContext::new(&theme, &theme.typography, &mut text);
                dispatch.dispatch(&rail, bounds, &PlatformEvent::Focused(true), &mut events);
                dispatch.set_accessibility_nodes(&nodes);
                dispatch.dispatch(&rail, bounds, &keyboard(Key::Tab), &mut events);
                dispatch.dispatch(&rail, bounds, &release(Key::Tab), &mut events);
                dispatch.dispatch(&rail, bounds, &keyboard(Key::Enter), &mut events);
            }
            assert!(state.is_expanded());
            let (expanded, nodes) = capture_rail(&rail, bounds, &theme, &mut text);
            assert_eq!(*painted.borrow(), Some(body_bounds));
            assert!(
                nodes
                    .iter()
                    .any(|node| node.focus_scope && node.label.as_deref() == Some("Sections"))
            );
            assert!(
                nodes
                    .iter()
                    .all(|node| node.label.as_deref() != Some("Editor"))
            );
            assert!(
                nodes
                    .iter()
                    .any(|node| node.label.as_deref() == Some("Collapse sections"))
            );
            assert!(expanded.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedCornersRect { rect, radii, .. } if rect.size.width == 220.0 && *radii == [16.0; 4])));
            assert!(expanded.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRect { rect, color } if *rect == bounds && *color == Color::BLACK.with_alpha(82))));
            dispatch.set_accessibility_nodes(&nodes);
            let mut events = EventContext::new(&theme, &theme.typography, &mut text);
            for _ in 0..2 {
                dispatch.dispatch(&rail, bounds, &keyboard(Key::Tab), &mut events);
                dispatch.dispatch(&rail, bounds, &release(Key::Tab), &mut events);
            }
            dispatch.dispatch(&rail, bounds, &keyboard(Key::Enter), &mut events);
            assert_eq!(selection.get(), 0, "held Enter must not activate the newly focused destination");
            assert!(state.is_expanded());
            dispatch.dispatch(&rail, bounds, &release(Key::Enter), &mut events);
            dispatch.dispatch(&rail, bounds, &keyboard(Key::Enter), &mut events);
            dispatch.dispatch(&rail, bounds, &release(Key::Enter), &mut events);
            assert_eq!(selection.get(), 1);
            assert!(!state.is_expanded());
            assert_eq!(body_clicks.get(), 0);

            let (_, closed_nodes) = capture_rail(&rail, bounds, &theme, &mut text);
            dispatch.set_accessibility_nodes(&closed_nodes);
            dispatch.dispatch(
                &rail,
                bounds,
                &keyboard(Key::Enter),
                &mut EventContext::new(&theme, &theme.typography, &mut text),
            );
            assert!(
                state.is_expanded(),
                "closing restores focus to the rail toggle"
            );
        }
    }

    #[test]
    fn standalone_wide_rail_slides_with_touch_and_clamps_expanded_width() {
        let mut theme = Theme::MATERIAL_DARK;
        theme.motion = theme.motion.reduced();
        let state = WideNavigationRailState::default();
        let selection = State::new(0);
        let rail = ModalWideNavigationRail::new(
            state.clone(),
            NavigationDestinations::new(selection.binding()).item(
                0,
                "Accessibility and display preferences".repeat(5),
                SymbolName::Settings,
                true,
            ),
            Button::new("Workspace"),
        )
        .hide_on_collapse(true);
        let bounds = Rect::new(20.0, 0.0, 280.0, 320.0);
        let mut text = TextMeasurer::new();
        let (_, nodes) = capture_rail(&rail, bounds, &theme, &mut text);
        assert!(
            nodes
                .iter()
                .all(|node| node.role != AccessibilityRole::Navigation)
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.label.as_deref() == Some("Workspace"))
        );
        let mut dispatcher = EventDispatcher::new();
        let touch = |phase, x| PlatformEvent::Touch {
            id: 1,
            phase,
            x,
            y: 120.0,
        };
        for event in [
            touch(TouchPhase::Started, 25.0),
            touch(TouchPhase::Moved, 240.0),
        ] {
            dispatcher.dispatch(
                &rail,
                bounds,
                &event,
                &mut EventContext::new(&theme, &theme.typography, &mut text),
            );
        }
        let (partial, nodes) = capture_rail(&rail, bounds, &theme, &mut text);
        assert!(partial.commands().iter().any(|command| matches!(command,
            DrawCommand::FillRoundedCornersRect { rect, radii, .. }
                if rect.origin.x < bounds.origin.x && rect.size.width == bounds.size.width && *radii == [16.0; 4])));
        assert!(nodes.iter().all(|node| !node.focusable));
        dispatcher.dispatch(
            &rail,
            bounds,
            &touch(TouchPhase::Ended, 240.0),
            &mut EventContext::new(&theme, &theme.typography, &mut text),
        );
        assert!(state.is_expanded());
        let (_, nodes) = capture_rail(&rail, bounds, &theme, &mut text);
        assert!(
            nodes
                .iter()
                .any(|node| node.role == AccessibilityRole::Navigation && node.bounds == bounds)
        );
        for event in [
            touch(TouchPhase::Started, 244.0),
            touch(TouchPhase::Moved, 42.0),
            touch(TouchPhase::Ended, 42.0),
        ] {
            dispatcher.dispatch(
                &rail,
                bounds,
                &event,
                &mut EventContext::new(&theme, &theme.typography, &mut text),
            );
        }
        assert!(!state.is_expanded());
    }

    #[test]
    fn modal_drawer_touch_swipes_are_reversible_and_do_not_activate_items() {
        let state = NavigationDrawerState::default();
        let selection = State::new(0);
        let activates = State::new(0);
        let clicks = activates.clone();
        let drawer = ModalNavigationDrawer::new(
            state.clone(),
            NavigationDestinations::new(selection.binding())
                .item(0, "General", SymbolName::Settings, true)
                .item(1, "Files", SymbolName::Folder, true),
            Button::new("Content").on_click(move || clicks.update(|count| *count += 1)),
        );
        let bounds = Rect::new(20.0, 0.0, 570.0, 300.0);
        let mut theme = Theme::MATERIAL_LIGHT;
        theme.motion = theme.motion.reduced();
        let mut text = TextMeasurer::new();
        let mut display = DisplayList::new();
        let mut dispatcher = EventDispatcher::new();
        let mut input = |phase, x, y| {
            dispatcher.dispatch(
                &drawer,
                bounds,
                &PlatformEvent::Touch { id: 1, phase, x, y },
                &mut EventContext::new(&theme, &theme.typography, &mut text),
            );
            drawer.paint(
                bounds,
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
            );
        };

        input(TouchPhase::Started, 26.0, 40.0);
        input(TouchPhase::Moved, 236.0, 40.0);
        assert!(state.interaction.borrow().progress > 0.5);
        assert!(!state.is_open());
        input(TouchPhase::Cancelled, 236.0, 40.0);
        assert_eq!(state.interaction.borrow().progress, 0.0);

        input(TouchPhase::Started, 26.0, 40.0);
        input(TouchPhase::Moved, 236.0, 40.0);
        input(TouchPhase::Ended, 236.0, 40.0);
        assert!(state.is_open());
        assert_eq!(state.interaction.borrow().progress, 1.0);

        input(TouchPhase::Started, 260.0, 95.0);
        input(TouchPhase::Moved, 48.0, 95.0);
        assert!(state.interaction.borrow().progress < 0.5);
        input(TouchPhase::Ended, 48.0, 95.0);
        assert!(!state.is_open());
        assert_eq!(selection.get(), 0);
        assert_eq!(activates.get(), 0);

        input(TouchPhase::Started, 26.0, 40.0);
        input(TouchPhase::Moved, 31.0, 120.0);
        input(TouchPhase::Moved, 236.0, 120.0);
        input(TouchPhase::Ended, 236.0, 120.0);
        assert!(!state.is_open());
    }

    #[test]
    fn modal_drawer_uses_position_or_release_velocity_to_select_an_anchor() {
        let now = Instant::now();
        let drag = DrawerDrag {
            id: 1,
            origin: Point::new(0.0, 0.0),
            initial_progress: 0.0,
            progress: Some(0.22),
            last_x: 80.0,
            last_move: now,
            velocity: 650.0,
        };
        assert!(drag.settle_open(0.22, now));
        assert!(!drag.settle_open(0.22, now + Duration::from_millis(140)));
        let closing = DrawerDrag {
            velocity: -650.0,
            ..drag
        };
        assert!(!closing.settle_open(0.78, now));
        assert!(closing.settle_open(0.78, now + Duration::from_millis(140)));

        let theme = Theme::MATERIAL_LIGHT;
        let motion = theme.motion.menu;
        let mut transition = VisibilityTransition::default();
        transition.settle_from(0.22, false, motion, now);
        assert!((transition.sample(false, motion, now).0 - 0.22).abs() < 0.001);
        assert_eq!(
            transition.sample(false, motion, now + motion.duration),
            (0.0, None)
        );
    }

    #[test]
    fn modal_drawer_uses_material_tokens_and_isolates_pointer_touch_and_focus() {
        let state = NavigationDrawerState::new(true);
        let selection = State::new(0);
        let background_activations = State::new(0);
        let activations = background_activations.clone();
        let drawer = ModalNavigationDrawer::new(
            state.clone(),
            NavigationDestinations::new(selection.binding())
                .item(0, "General", SymbolName::Settings, true)
                .item(1, "Files", SymbolName::Folder, true),
            Button::new("Behind the drawer")
                .on_click(move || activations.update(|count| *count += 1)),
        )
        .accessibility_label("Navigate");
        let bounds = Rect::new(20.0, 12.0, 570.0, 300.0);

        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            theme.motion = theme.motion.reduced();
            state.set_open(true);
            selection.set(0);
            let mut text = TextMeasurer::new();
            let mut display = DisplayList::new();
            let mut nodes = Vec::new();
            let mut schedule = RedrawSchedule::default();
            drawer.paint(
                bounds,
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes)
                    .with_redraw_schedule(&mut schedule),
            );
            assert!(schedule.deadline().is_none());
            assert!(matches!(nodes.first(), Some(node)
                if node.role == AccessibilityRole::Dialog && node.focus_scope && node.label.as_deref() == Some("Navigate")));
            assert!(
                !nodes
                    .iter()
                    .any(|node| node.label.as_deref() == Some("Behind the drawer"))
            );
            assert!(display.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRect { rect, color } if *rect == bounds && *color == Color::BLACK.with_alpha(82))));
            assert!(display.commands().iter().any(|command| matches!(command,
                DrawCommand::FillRoundedCornersRect { rect, radii, color }
                if rect.size.width == 360.0 && rect.size.height == bounds.size.height
                    && *radii == [0.0, 16.0, 16.0, 0.0] && *color == theme.colors.surface_subtle)));

            let files = nodes
                .iter()
                .find(|node| node.label.as_deref() == Some("Files"))
                .unwrap()
                .bounds;
            let mut events = EventContext::new(&theme, &theme.typography, &mut text);
            let mut dispatcher = EventDispatcher::new();
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                dispatcher.dispatch(
                    &drawer,
                    bounds,
                    &PlatformEvent::Touch {
                        id: 4,
                        phase,
                        x: files.origin.x + 24.0,
                        y: files.origin.y + 24.0,
                    },
                    &mut events,
                );
            }
            assert_eq!(selection.get(), 1);
            assert!(!state.is_open());
            state.set_open(true);
            selection.set(0);
            let mut keyboard = EventDispatcher::new();
            keyboard.dispatch(&drawer, bounds, &PlatformEvent::Focused(true), &mut events);
            keyboard.set_accessibility_nodes(&nodes);
            for key in [Key::Tab, Key::Enter] {
                keyboard.dispatch(
                    &drawer,
                    bounds,
                    &PlatformEvent::KeyPressed {
                        key,
                        modifiers: KeyModifiers::default(),
                    },
                    &mut events,
                );
            }
            assert_eq!(selection.get(), 1);
            assert!(!state.is_open());
            state.set_open(true);
            drawer.handle_event(
                bounds,
                &ViewEvent::KeyPressed {
                    key: Key::Escape,
                    modifiers: KeyModifiers::default(),
                },
                &mut events,
            );
            assert!(!state.is_open());
            state.set_open(true);
            let position = Point::new(450.0, 100.0);
            for event in [
                ViewEvent::PointerPressed {
                    position,
                    button: PointerButton::Primary,
                },
                ViewEvent::PointerReleased {
                    position,
                    button: PointerButton::Primary,
                },
            ] {
                assert!(
                    drawer
                        .handle_event(bounds, &event, &mut events)
                        .is_consumed()
                );
            }
            assert!(!state.is_open());
            assert_eq!(background_activations.get(), 0);
            nodes.clear();
            drawer.paint(
                bounds,
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            assert!(
                nodes
                    .iter()
                    .any(|node| node.label.as_deref() == Some("Behind the drawer"))
            );
        }
    }

    #[test]
    fn modal_drawer_motion_reverses_at_the_same_position() {
        let theme = Theme::MATERIAL_LIGHT;
        let tokens = theme.design_system.modal_navigation_drawer(&theme);
        let mut transition = VisibilityTransition::default();
        let now = Instant::now();
        assert_eq!(transition.sample(true, tokens.open, now).0, 0.0);
        let reversing = now + Duration::from_millis(70);
        let opening_progress = transition.sample(true, tokens.open, reversing).0;
        assert!(opening_progress > 0.0 && opening_progress < 1.0);
        assert_eq!(
            transition.sample(false, tokens.close, reversing).0,
            opening_progress
        );
        assert_eq!(
            transition.sample(false, tokens.close, reversing + Duration::from_secs(1)),
            (0.0, None)
        );
    }
}

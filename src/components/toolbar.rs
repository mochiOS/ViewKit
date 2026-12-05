use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::theme::Theme;
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Rectangle, RectangleColor};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarPlacement {
    #[default]
    Top,
    Bottom,
    Docked,
}

pub struct Toolbar<Content> {
    placement: ToolbarPlacement,
    content: Content,
}

impl<Content> Toolbar<Content> {
    pub fn new(content: Content) -> Self {
        Self {
            placement: ToolbarPlacement::Top,
            content,
        }
    }

    pub fn bottom(content: Content) -> Self {
        Self {
            placement: ToolbarPlacement::Bottom,
            content,
        }
    }

    pub(crate) fn docked(content: Content) -> Self {
        Self { placement: ToolbarPlacement::Docked, content }
    }

    fn target_height(&self, context: &MeasureContext<'_>) -> f32 {
        let theme = context.theme;
        match self.placement {
            ToolbarPlacement::Top => theme.layout.top_bar_height,
            ToolbarPlacement::Bottom => theme.layout.bottom_bar_height,
            ToolbarPlacement::Docked => theme.design_system.docked_toolbar(theme).height,
        }
    }

    fn padding(&self, theme: &Theme) -> (f32, f32) {
        match self.placement {
            ToolbarPlacement::Top => (theme.spacing.extra_large, theme.spacing.small),
            ToolbarPlacement::Bottom => (theme.spacing.extra_large, theme.spacing.medium),
            ToolbarPlacement::Docked => (theme.design_system.docked_toolbar(theme).inset, 0.0),
        }
    }

    fn content_bounds(
        &self,
        bounds: Rect,
        horizontal: f32,
        vertical: f32,
        context: &mut MeasureContext<'_>,
    ) -> Rect
    where
        Content: View,
    {
        if self.content.owns_toolbar_insets() {
            return bounds;
        }
        let horizontal = horizontal.min(bounds.size.width.max(0.0) / 2.0);
        let vertical = vertical.min(bounds.size.height.max(0.0) / 2.0);
        let slot = Rect::new(
            bounds.origin.x + horizontal,
            bounds.origin.y + vertical,
            (bounds.size.width - horizontal * 2.0).max(0.0),
            (bounds.size.height - vertical * 2.0).max(0.0),
        );
        let measured = self.content.measure(Constraints::loose(slot.size), context);
        centered_content_bounds(slot, measured.height)
    }
}

impl<Content: View> View for Toolbar<Content> {
    fn owns_toolbar_insets(&self) -> bool {
        true
    }

    fn stack_flex_shrink(&self) -> f32 {
        0.0
    }

    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        if self.content.owns_toolbar_insets() {
            let size = self.content.measure(constraints, context);
            return constraints.constrain(Size::new(
                size.width,
                size.height.max(self.target_height(context)),
            ));
        }
        let (horizontal, vertical) = self.padding(context.theme);
        let child_constraints = Constraints::loose(Size::new(
            (constraints.maximum.width - horizontal * 2.0).max(0.0),
            (constraints.maximum.height - vertical * 2.0).max(0.0),
        ));
        let content = self.content.measure(child_constraints, context);

        constraints.constrain(Size::new(
            content.width + horizontal * 2.0,
            self.target_height(context)
                .max(content.height + vertical * 2.0),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        context.record_accessibility(AccessibilityNode::new(AccessibilityRole::Toolbar, bounds));
        let theme = context.theme;
        let color = if self.placement == ToolbarPlacement::Docked {
            RectangleColor::Custom(theme.design_system.docked_toolbar(theme).surface)
        } else {
            RectangleColor::SubtleSurface
        };
        Rectangle::new()
            .color(color)
            .paint(bounds, context);
        let (horizontal, vertical) = self.padding(theme);
        let content = self.content_bounds(
            bounds,
            horizontal,
            vertical,
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            },
        );
        context.with_control_surface(color.resolve(context), |context| {
            self.content.paint(content, context);
        });
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let (horizontal, vertical) = self.padding(context.theme());
        let content =
            self.content_bounds(bounds, horizontal, vertical, &mut context.measure_context());
        self.content.handle_event(content, event, context)
    }
}

/// Center intrinsic content without narrowing its horizontal layout region.
/// A zero intrinsic height is the legacy contract for custom views that draw
/// directly into their slot; those continue to receive the full slot.
pub(crate) fn centered_content_bounds(slot: Rect, measured_height: f32) -> Rect {
    let height = if measured_height.is_finite() && measured_height > 0.0 {
        measured_height.min(slot.size.height)
    } else {
        slot.size.height
    };
    Rect::new(
        slot.origin.x,
        slot.origin.y + (slot.size.height - height) * 0.5,
        slot.size.width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn system_integrated_and_toolbar_chrome_share_the_existing_surface_color() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            assert_eq!(
                theme.shell.title_bar_background,
                theme.colors.surface_subtle
            );
            assert_eq!(
                super::super::TitleBar::new().config(&theme).background,
                theme.shell.title_bar_background
            );
            let mut list = DisplayList::new();
            let mut text = TextMeasurer::new();
            Toolbar::new(Recorder(Rc::new(Cell::new(None)))).paint(
                Rect::new(0., 0., 640., theme.layout.top_bar_height),
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
            );
            assert!(list.commands().iter().any(|command| matches!(command,
                crate::draw_command::DrawCommand::FillRect { color, .. }
                    if *color == theme.shell.title_bar_background)));
        }
    }

    struct Recorder(Rc<Cell<Option<Rect>>>);

    #[test]
    fn material_docked_toolbar_keeps_navigation_available_when_actions_overflow() {
        use crate::{
            components::{ActionToolbar, ActionToolbarState, Button},
            draw_command::DrawCommand,
            geometry::Point,
            platform::PointerButton,
            theme::Color,
        };
        for (theme, surface) in [(Theme::MATERIAL_LIGHT, 0xeeeeee), (Theme::MATERIAL_DARK, 0x1f1f1f)] {
            let toolbar = ActionToolbar::new(ActionToolbarState::new())
                .leading(0, Button::new("Back"))
                .trailing(1, Button::new("Export"))
                .trailing(2, Button::new("Preferences"))
                .docked();
            let mut text = TextMeasurer::new();
            let height = toolbar.measure(Constraints::loose(Size::new(400.0, 200.0)), &mut MeasureContext {
                theme: &theme,
                typography: &theme.typography,
                text_measurer: &mut text,
            }).height;
            assert_eq!(height, 64.0);
            let bounds = Rect::new(10.0, 20.0, 148.0, height);
            let mut display = DisplayList::new();
            let mut nodes = Vec::new();
            toolbar.paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes));
            assert!(matches!(display.commands().first(), Some(DrawCommand::FillRect { rect, color })
                if *rect == bounds && *color == Color::from_rgb_hex(surface)));
            assert_eq!(nodes.iter().filter(|node| node.role == AccessibilityRole::Toolbar).count(), 1);
            let back = nodes.iter().find(|node| node.label.as_deref() == Some("Back")).unwrap().bounds;
            assert_eq!(back.origin.x - bounds.origin.x, 16.0);
            assert_eq!(back.origin.y + back.size.height * 0.5, bounds.origin.y + height * 0.5);
            let more = nodes.iter().find(|node| node.label.as_deref() == Some("More actions")).unwrap().bounds;
            let position = Point::new(more.origin.x + more.size.width * 0.5, more.origin.y + more.size.height * 0.5);
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            toolbar.handle_event(bounds, &ViewEvent::PointerPressed { position, button: PointerButton::Primary }, &mut context);
            toolbar.handle_event(bounds, &ViewEvent::PointerReleased { position, button: PointerButton::Primary }, &mut context);
            let menu = context.take_context_menu_request().expect("Docked toolbar overflow");
            assert_eq!(menu.items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>(), ["Export", "Preferences"]);
        }
    }

    impl View for Recorder {
        fn paint(&self, bounds: Rect, _context: &mut PaintContext<'_>) {
            self.0.set(Some(bounds));
        }
    }

    #[test]
    fn toolbar_insets_match_the_chat_screen() {
        let top = Rc::new(Cell::new(None));
        let bottom = Rc::new(Cell::new(None));
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );

        Toolbar::new(Recorder(top.clone())).paint(Rect::new(0.0, 0.0, 859.0, 48.0), &mut context);
        Toolbar::bottom(Recorder(bottom.clone()))
            .paint(Rect::new(0.0, 0.0, 859.0, 56.0), &mut context);

        assert_eq!(top.get(), Some(Rect::new(24.0, 8.0, 811.0, 32.0)));
        assert_eq!(bottom.get(), Some(Rect::new(24.0, 12.0, 811.0, 32.0)));
    }
    struct Intrinsic {
        height: f32,
        painted: Rc<Cell<Option<Rect>>>,
        dispatched: Rc<Cell<Option<Rect>>>,
    }
    impl View for Intrinsic {
        fn measure(&self, constraints: Constraints, _: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(80.0, self.height))
        }
        fn paint(&self, bounds: Rect, _: &mut PaintContext<'_>) {
            self.painted.set(Some(bounds));
        }
        fn handle_event(
            &self,
            bounds: Rect,
            _: &ViewEvent,
            _: &mut EventContext<'_>,
        ) -> EventResult {
            self.dispatched.set(Some(bounds));
            EventResult::Consumed
        }
    }

    #[test]
    fn intrinsic_toolbar_content_is_centered_with_matching_event_geometry() {
        for (placement, bounds) in [
            (ToolbarPlacement::Top, Rect::new(10.0, 20.0, 800.0, 48.0)),
            (ToolbarPlacement::Bottom, Rect::new(10.0, 20.0, 800.0, 56.0)),
            (ToolbarPlacement::Top, Rect::new(10.0, 20.0, 20.0, 10.0)),
        ] {
            let painted = Rc::new(Cell::new(None));
            let dispatched = Rc::new(Cell::new(None));
            let toolbar = Toolbar {
                placement,
                content: Intrinsic {
                    height: 20.0,
                    painted: painted.clone(),
                    dispatched: dispatched.clone(),
                },
            };
            let mut list = DisplayList::new();
            let mut text = TextMeasurer::new();
            toolbar.paint(
                bounds,
                &mut PaintContext::new(&mut list, &Theme::LIGHT, &Typography::DEFAULT, &mut text),
            );
            toolbar.handle_event(
                bounds,
                &ViewEvent::PointerLeft,
                &mut EventContext::new(&Theme::LIGHT, &Typography::DEFAULT, &mut text),
            );
            let actual = painted.get().unwrap();
            assert_eq!(actual, dispatched.get().unwrap());
            assert_eq!(
                actual.origin.y + actual.size.height * 0.5,
                bounds.origin.y + bounds.size.height * 0.5
            );
            assert!(actual.origin.x >= bounds.origin.x);
            assert!(actual.origin.x + actual.size.width <= bounds.origin.x + bounds.size.width);
        }
    }

    #[test]
    fn action_toolbar_keeps_one_inset_when_composed_in_a_toolbar() {
        use super::super::{ActionToolbar, ActionToolbarState, Background, Surface, Text};
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = DisplayList::new();
        let bounds = Rect::new(10.0, 20.0, 800.0, 48.0);
        let actions: Box<dyn View> = Box::new(
            Surface::app().content(
                Background::new()
                    .content(ActionToolbar::<u8>::new(ActionToolbarState::new()).title("Title")),
            ),
        );
        let toolbar = Toolbar::new(actions);
        assert_eq!(
            toolbar
                .measure(
                    Constraints::loose(bounds.size),
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text
                    }
                )
                .height,
            48.0
        );
        toolbar.paint(
            bounds,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        let frame = list
            .commands()
            .iter()
            .find_map(|command| match command {
                crate::draw_command::DrawCommand::DrawText { command }
                    if command.text == "Title" =>
                {
                    Some(command.bounds)
                }
                _ => None,
            })
            .unwrap();
        let measured = Text::label("Title").measure(
            Constraints::loose(bounds.size),
            &mut MeasureContext {
                theme: &theme,
                typography: &theme.typography,
                text_measurer: &mut text,
            },
        );
        assert_eq!(frame.origin.x, bounds.origin.x + theme.spacing.extra_large);
        assert_eq!(
            frame.origin.y + measured.height * 0.5,
            bounds.origin.y + bounds.size.height * 0.5
        );
    }
}

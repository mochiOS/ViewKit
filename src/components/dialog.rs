use std::cell::RefCell;
use std::rc::Rc;

use crate::accessibility::{AccessibilityIdentity, AccessibilityNode, AccessibilityRole};
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::platform::Key;
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::background::EmptyView;
use super::{BorderStyle, Rectangle, RectangleColor};

pub struct Dialog<Content = EmptyView> {
    content: Content,
    accessibility_label: Option<String>,
    scope_identity: Option<AccessibilityIdentity>,
    focus_scope: bool,
    use_window_surface: bool,
    on_dismiss: Option<Rc<RefCell<Box<dyn FnMut()>>>>,
}

impl Dialog<EmptyView> {
    pub const fn new() -> Self {
        Self {
            content: EmptyView,
            accessibility_label: None,
            scope_identity: None,
            focus_scope: true,
            use_window_surface: false,
            on_dismiss: None,
        }
    }
}

impl Default for Dialog<EmptyView> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Content> Dialog<Content> {
    pub fn content<NewContent: View>(self, content: NewContent) -> Dialog<NewContent> {
        Dialog {
            content,
            accessibility_label: self.accessibility_label,
            scope_identity: self.scope_identity,
            focus_scope: self.focus_scope,
            use_window_surface: self.use_window_surface,
            on_dismiss: self.on_dismiss,
        }
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Use the host window's surface while retaining dialog padding,
    /// focus, accessibility and dismissal behavior.
    pub fn in_window(mut self) -> Self {
        self.use_window_surface = true;
        self
    }

    /// Keep this identity across redraws and change it when replacing a dialog page.
    pub fn scope_identity(mut self, identity: AccessibilityIdentity) -> Self {
        self.scope_identity = Some(identity);
        self
    }

    pub fn focus_scope(mut self, focus_scope: bool) -> Self {
        self.focus_scope = focus_scope;
        self
    }

    pub fn on_dismiss(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }
}

impl<Content: View> View for Dialog<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let inset = context.theme.dialog.padding;
        let child = self.content.measure(
            Constraints::loose(Size::new(
                (constraints.maximum.width - inset * 2.0).max(0.0),
                (constraints.maximum.height - inset * 2.0).max(0.0),
            )),
            context,
        );
        constraints.constrain(Size::new(
            (child.width + inset * 2.0).max(context.theme.layout.dialog_width),
            (child.height + inset * 2.0).max(context.theme.layout.dialog_height),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::Dialog, bounds);
        node.label = self.accessibility_label.clone();
        node.identity = self.scope_identity;
        node.focus_scope = self.focus_scope;
        context.record_accessibility(node);
        if !self.use_window_surface && !context.is_window_content(bounds) {
            Rectangle::new()
                .color(RectangleColor::Custom(context.theme.dialog.background))
                .radius(context.theme.dialog.radius)
                .shadow(context.theme.dialog.shadow)
                .border(BorderStyle::custom(
                    context.theme.dialog.border,
                    context.theme.dialog.stroke_width,
                ))
                .paint(bounds, context);
        }
        context
            .display_list
            .push(DrawCommand::PushClip { rect: bounds });
        self.content
            .paint(inset_rect(bounds, context.theme.dialog.padding), context);
        context.display_list.push(DrawCommand::PopClip);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let result = self.content.handle_event(
            inset_rect(bounds, context.theme.dialog.padding),
            event,
            context,
        );
        if result.is_consumed() {
            return result;
        }
        if matches!(
            event,
            ViewEvent::KeyPressed {
                key: Key::Escape,
                ..
            }
        ) && let Some(callback) = self.on_dismiss.as_ref()
        {
            (callback.borrow_mut())();
            context.request_redraw();
            return EventResult::Consumed;
        }
        result
    }
}

fn inset_rect(bounds: Rect, inset: f32) -> Rect {
    Rect::new(
        bounds.origin.x + inset,
        bounds.origin.y + inset,
        (bounds.size.width - inset * 2.0).max(0.0),
        (bounds.size.height - inset * 2.0).max(0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn window_hosted_dialog_only_clips_its_content() {
        use crate::draw_command::DisplayList;
        for theme in [Theme::LIGHT, Theme::DARK] {
            let mut text = TextMeasurer::new();
            let mut list = DisplayList::new();
            let bounds = Rect::new(0.0, 0.0, 420.0, 216.0);
            let mut context = PaintContext::new(&mut list, &theme, &theme.typography, &mut text);
            context.paint_window_content(bounds, &Dialog::new());
            assert!(matches!(
                list.commands(),
                [DrawCommand::PushClip { rect }, DrawCommand::PopClip] if *rect == bounds
            ));
        }
    }

    #[test]
    fn overlay_keeps_surface_even_when_it_fills_the_window() {
        struct Page;
        impl View for Page {
            fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
                assert!(context.is_window_content(bounds));
                assert!(!context.is_window_content(inset_rect(bounds, 8.0)));
                Rectangle::new().paint(bounds, context);
                let start = context.display_list.commands().len();
                Dialog::new().paint(bounds, context);
                assert!(context.display_list.commands().len() > start + 2);
            }
        }
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = crate::draw_command::DisplayList::new();
        let mut context = PaintContext::new(&mut list, &theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 420.0, 216.0);
        context.paint_window_content(bounds, &Page);
        assert!(!context.is_window_content(bounds));
    }

    #[test]
    fn empty_dialog_uses_foundation_size() {
        let mut text_measurer = TextMeasurer::new();
        let mut context = MeasureContext {
            theme: &Theme::LIGHT,
            typography: &Typography::DEFAULT,
            text_measurer: &mut text_measurer,
        };
        assert_eq!(
            Dialog::new().measure(
                Constraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
                &mut context,
            ),
            Size::new(392.0, 200.0),
        );
    }
}

//! A filled vertical level control. Standard horizontal sliders are unaffected.
use super::*;
use crate::draw_command::DrawCommand;

impl Slider {
    pub(super) fn paint_level(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        self.interaction.set_enabled(self.enabled);
        let mut node = AccessibilityNode::new(AccessibilityRole::Slider, bounds);
        node.label = self
            .accessibility_label
            .clone()
            .or_else(|| self.label.clone());
        node.identity = Some(self.interaction.identity);
        node.numeric_value = Some(self.current_value());
        node.numeric_minimum = Some(self.minimum);
        node.numeric_maximum = Some(self.maximum);
        node.enabled = self.enabled;
        node.focusable = self.enabled;
        node.focused = self.interaction.inner.borrow().focused;
        context.record_accessibility(node);
        let radius = bounds.size.width.min(bounds.size.height) * 0.5;
        let track = context.theme.slider.level_track;
        let fill = context.theme.slider.level_fill;
        let opacity = if self.enabled {
            1.0
        } else {
            context.theme.slider.disabled_opacity
        };
        context.display_list.push(DrawCommand::PushRoundedClip {
            rect: bounds,
            radius,
        });
        Rectangle::new()
            .color(RectangleColor::Custom(with_opacity(track, opacity)))
            .paint(bounds, context);
        let height = if self.horizontal_level {
            bounds.size.height
        } else {
            bounds.size.height * self.progress()
        };
        let width = if self.horizontal_level {
            bounds.size.width * self.progress()
        } else {
            bounds.size.width
        };
        Rectangle::new()
            .color(RectangleColor::Custom(with_opacity(fill, opacity)))
            .paint(
                Rect::new(
                    bounds.origin.x,
                    bounds.origin.y + bounds.size.height - height,
                    width,
                    height,
                ),
                context,
            );
        context.display_list.push(DrawCommand::PopClip);
        let interaction = self.interaction.inner.borrow();
        if interaction.focused && interaction.focus_visible && !interaction.dragging {
            let inset = context.theme.slider.focus_ring_width;
            context.display_list.push(DrawCommand::StrokeRoundedRect {
                rect: Rect::new(
                    bounds.origin.x + inset,
                    bounds.origin.y + inset,
                    (bounds.size.width - inset * 2.0).max(0.0),
                    (bounds.size.height - inset * 2.0).max(0.0),
                ),
                radius: (radius - inset).max(0.0),
                color: context.theme.slider.focus_ring,
                width: inset,
            });
        }
    }

    fn update_level(&self, bounds: Rect, position: crate::geometry::Point) {
        if bounds.size.height <= 0.0 || bounds.size.width <= 0.0 {
            return;
        }
        let progress = if self.horizontal_level {
            (position.x - bounds.origin.x) / bounds.size.width
        } else {
            1.0 - (position.y - bounds.origin.y) / bounds.size.height
        }
        .clamp(0.0, 1.0);
        self.value.set_without_notification(
            self.sanitize_value(self.minimum + progress * (self.maximum - self.minimum)),
        );
    }

    pub(super) fn handle_level_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.interaction.set_enabled(self.enabled);
        if !self.enabled {
            return EventResult::Ignored;
        }
        match event {
            ViewEvent::KeyboardFocusRequested { bounds: target } => {
                self.interaction.inner.borrow_mut().focused = *target == Some(bounds);
                context.request_redraw_in(bounds);
                EventResult::Ignored
            }
            ViewEvent::FocusVisibilityChanged { visible } => {
                let mut interaction = self.interaction.inner.borrow_mut();
                if interaction.focus_visible != *visible {
                    interaction.focus_visible = *visible;
                    context.request_redraw_in(bounds);
                }
                EventResult::Ignored
            }
            ViewEvent::KeyPressed { key, .. } => self.handle_keyboard(*key, bounds, context),
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if bounds
                .contains_rounded(bounds.size.width.min(bounds.size.height) * 0.5, *position) =>
            {
                self.interaction.inner.borrow_mut().dragging = true;
                self.update_level(bounds, *position);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerMoved { position } if self.interaction.is_dragging() => {
                self.update_level(bounds, *position);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } if self.interaction.is_dragging() => {
                self.update_level(bounds, *position);
                self.interaction.inner.borrow_mut().dragging = false;
                self.value.commit();
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::FocusChanged { focused: false } => {
                if self.interaction.is_dragging() {
                    self.value.commit();
                }
                self.interaction.reset();
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::Key;
    use crate::{state::State, theme::Theme, typography::TextMeasurer};
    #[test]
    fn horizontal_level_uses_the_full_width_and_clamps() {
        let value = State::new(0.);
        let slider = Slider::new(value.binding())
            .horizontal_level()
            .range(0.0..=100.);
        let bounds = Rect::new(10., 20., 200., 60.);
        for (x, expected) in [(0., 0.), (60., 25.), (110., 50.), (240., 100.)] {
            slider.update_level(bounds, crate::geometry::Point::new(x, 40.));
            assert_eq!(value.get(), expected);
        }
    }

    #[test]
    fn vertical_level_tracks_drag_clamps_and_obeys_disabled_and_focus() {
        let state = State::new(50.0);
        let interaction = SliderInteractionState::new();
        let slider = Slider::with_interaction(state.binding(), interaction.clone())
            .style(SliderStyle::VerticalLevel)
            .range(0.0..=100.0)
            .step(1.0);
        let theme = Theme::current();
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
        let bounds = Rect::new(20.0, 10.0, 60.0, 130.0);
        let point = |y| crate::geometry::Point::new(40.0, y);
        slider.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: point(75.0),
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(state.get(), 50.0);
        assert!(interaction.is_dragging());
        slider.handle_event(
            bounds,
            &ViewEvent::PointerMoved {
                position: point(-20.0),
            },
            &mut context,
        );
        assert_eq!(state.get(), 100.0);
        slider.handle_event(
            bounds,
            &ViewEvent::PointerReleased {
                position: point(200.0),
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(state.get(), 0.0);
        assert!(!interaction.is_dragging());
        slider.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(bounds),
            },
            &mut context,
        );
        slider.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::ArrowUp,
                modifiers: Default::default(),
            },
            &mut context,
        );
        assert_eq!(state.get(), 1.0);
        let slider = slider.enabled(false);
        slider.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: point(10.0),
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(state.get(), 1.0);
        assert!(!interaction.is_dragging());
    }
}

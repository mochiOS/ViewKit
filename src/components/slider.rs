mod level;

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::platform::PointerButton;
use crate::state::Binding;
use crate::theme::{Color, CornerRadius, ShadowStyle};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::omochi_shape::{OmochiPreset, OmochiShape};
use super::{Rectangle, RectangleColor, Text};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SliderInteractionInner {
    hovered: bool,
    dragging: bool,
    focused: bool,
    focus_visible: bool,
    enabled: bool,
    drag_offset_x: f32,
}

#[derive(Clone, Copy)]
struct SliderMetrics {
    label_height: f32,
    label_spacing: f32,
    thumb_width: f32,
    thumb_height: f32,
    track_height: f32,
    hit_padding: f32,
}
#[derive(Clone)]
pub struct SliderInteractionState {
    identity: crate::accessibility::AccessibilityIdentity,
    inner: Rc<RefCell<SliderInteractionInner>>,
    thumb_shape: OmochiShape,
}

impl Default for SliderInteractionState {
    fn default() -> Self {
        Self {
            identity: crate::accessibility::next_interaction_identity(),
            inner: Rc::new(RefCell::new(SliderInteractionInner {
                enabled: true,

                ..SliderInteractionInner::default()
            })),
            thumb_shape: OmochiShape::velocity(OmochiPreset::Thumb),
        }
    }
}

impl SliderInteractionState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_hovered(&self) -> bool {
        self.inner.borrow().hovered
    }

    pub fn is_dragging(&self) -> bool {
        self.inner.borrow().dragging
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.borrow().enabled
    }

    pub fn reset(&self) {
        let mut inner = self.inner.borrow_mut();

        inner.hovered = false;
        inner.dragging = false;
        inner.focused = false;
        inner.focus_visible = false;
        inner.drag_offset_x = 0.0;
        drop(inner);
        self.thumb_shape.reset();
    }

    fn set_enabled(&self, enabled: bool) -> bool {
        let mut inner = self.inner.borrow_mut();

        let changed = inner.enabled != enabled;

        inner.enabled = enabled;

        if !enabled {
            inner.hovered = false;
            inner.dragging = false;
            inner.focused = false;
            inner.focus_visible = false;
            inner.drag_offset_x = 0.0;
        }

        changed
    }
}

/// Explicit slider presentations. Standard sliders keep their existing layout and colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderStyle {
    #[default]
    Standard,
    VerticalLevel,
}

pub struct Slider {
    style: SliderStyle,
    horizontal_level: bool,
    value: Binding<f32>,

    minimum: f32,
    maximum: f32,
    step: Option<f32>,

    label: Option<String>,
    accessibility_label: Option<String>,
    enabled: bool,

    interaction: SliderInteractionState,
}

impl Slider {
    pub fn new(value: Binding<f32>) -> Self {
        Self::with_interaction(value, SliderInteractionState::new())
    }

    pub fn with_interaction(value: Binding<f32>, interaction: SliderInteractionState) -> Self {
        Self {
            style: SliderStyle::Standard,
            horizontal_level: false,
            value,

            minimum: 0.0,
            maximum: 1.0,
            step: None,

            label: None,
            accessibility_label: None,
            enabled: true,

            interaction,
        }
    }

    /// Fill from the leading edge using the same interaction as a vertical level.
    pub fn horizontal_level(mut self) -> Self {
        self.style = SliderStyle::VerticalLevel;
        self.horizontal_level = true;
        self
    }

    pub fn style(mut self, style: SliderStyle) -> Self {
        self.horizontal_level = false;
        self.style = style;
        self
    }

    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        let start = *range.start();
        let end = *range.end();

        if !start.is_finite() || !end.is_finite() {
            return self;
        }

        let minimum = start.min(end);
        let maximum = start.max(end);

        if minimum == maximum {
            self.minimum = minimum;
            self.maximum = minimum + 1.0;
        } else {
            self.minimum = minimum;
            self.maximum = maximum;
        }

        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = if step.is_finite() && step > 0.0 {
            Some(step)
        } else {
            None
        };

        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());

        self
    }

    /// Supplies a name when the slider's visible label is provided by its parent.
    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;

        self
    }

    pub fn current_value(&self) -> f32 {
        self.sanitize_value(self.value.get())
    }

    pub fn interaction(&self) -> &SliderInteractionState {
        &self.interaction
    }

    fn sanitize_value(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.minimum;
        }

        let value = value.clamp(self.minimum, self.maximum);
        if value == self.minimum || value == self.maximum {
            return value;
        }

        let Some(step) = self.step else {
            return value;
        };

        let stepped = ((value - self.minimum) / step).round() * step + self.minimum;

        stepped.clamp(self.minimum, self.maximum)
    }

    fn progress(&self) -> f32 {
        let range = self.maximum - self.minimum;

        if range <= 0.0 || !range.is_finite() {
            return 0.0;
        }

        ((self.current_value() - self.minimum) / range).clamp(0.0, 1.0)
    }

    fn slider_bounds(&self, bounds: Rect, label_height: f32, label_spacing: f32) -> Rect {
        if self.label.is_some() {
            Rect::new(
                bounds.origin.x,
                bounds.origin.y + label_height + label_spacing,
                bounds.size.width,
                (bounds.size.height - label_height - label_spacing).max(0.0),
            )
        } else {
            bounds
        }
    }

    fn track_bounds(&self, bounds: Rect, thumb_width: f32, track_height: f32) -> Rect {
        let thumb_radius = thumb_width / 2.0;

        let width = (bounds.size.width - thumb_width).max(0.0);

        Rect::new(
            bounds.origin.x + thumb_radius,
            bounds.origin.y + (bounds.size.height - track_height) / 2.0,
            width,
            track_height,
        )
    }

    fn hit_bounds(
        &self,
        bounds: Rect,
        label_height: f32,
        label_spacing: f32,
        padding: f32,
    ) -> Rect {
        self.slider_bounds(bounds, label_height, label_spacing)
            .expanded(padding)
    }

    fn knob_center_x(
        &self,
        bounds: Rect,
        label_height: f32,
        label_spacing: f32,
        thumb_width: f32,
        track_height: f32,
    ) -> f32 {
        let track = self.track_bounds(
            self.slider_bounds(bounds, label_height, label_spacing),
            thumb_width,
            track_height,
        );

        track.origin.x + track.size.width * self.progress()
    }

    fn knob_bounds(
        &self,
        bounds: Rect,
        label_height: f32,
        label_spacing: f32,
        thumb_width: f32,
        thumb_height: f32,
        track_height: f32,
    ) -> Rect {
        let slider_bounds = self.slider_bounds(bounds, label_height, label_spacing);

        let center_x = self.knob_center_x(
            bounds,
            label_height,
            label_spacing,
            thumb_width,
            track_height,
        );

        Rect::new(
            center_x - thumb_width / 2.0,
            slider_bounds.origin.y + (slider_bounds.size.height - thumb_height) / 2.0,
            thumb_width,
            thumb_height,
        )
    }

    fn value_from_pointer(&self, bounds: Rect, pointer_x: f32, metrics: SliderMetrics) -> f32 {
        let track = self.track_bounds(
            self.slider_bounds(bounds, metrics.label_height, metrics.label_spacing),
            metrics.thumb_width,
            metrics.track_height,
        );

        if track.size.width <= 0.0 {
            return self.minimum;
        }

        let progress = ((pointer_x - track.origin.x) / track.size.width).clamp(0.0, 1.0);

        self.sanitize_value(self.minimum + (self.maximum - self.minimum) * progress)
    }

    fn update_from_pointer(
        &self,
        bounds: Rect,
        pointer_x: f32,
        drag_offset_x: f32,
        metrics: SliderMetrics,
    ) -> bool {
        let value = self.value_from_pointer(bounds, pointer_x - drag_offset_x, metrics);

        let current = self.current_value();

        if values_equal(current, value) {
            return false;
        }

        self.value.set_without_notification(value);

        true
    }

    fn thumb_is_at_wall(&self) -> bool {
        let value = self.current_value();
        values_equal(value, self.minimum) || values_equal(value, self.maximum)
    }

    fn update_thumb_shape_for_drag(&self, position: crate::geometry::Point) {
        if self.thumb_is_at_wall() {
            if self.interaction.thumb_shape.is_active() {
                // Stop accepting pointer velocity at the end stop, but let the
                // existing strain relax instead of snapping to the base shape.
                self.interaction.thumb_shape.end();
            }
        } else if self.interaction.thumb_shape.is_active() {
            self.interaction.thumb_shape.moved(position);
        } else {
            // Re-entering the movable range starts a fresh velocity sample so
            // pointer travel accumulated against an end stop cannot become pull.
            self.interaction.thumb_shape.begin(position);
        }
    }

    fn end_thumb_shape_drag(&self, position: crate::geometry::Point) {
        self.update_thumb_shape_for_drag(position);
        if self.interaction.thumb_shape.is_active() {
            self.interaction.thumb_shape.end();
        }
    }
}

impl View for Slider {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        if self.style == SliderStyle::VerticalLevel {
            return constraints.constrain(if self.horizontal_level { Size::new(130.0, 60.0) } else { Size::new(60.0, 130.0) });
        }

        let label_height = context.typography.label.line_height;
        let label_spacing = context.theme.spacing.extra_small;
        let slider_height = context.theme.layout.range_control_height;
        let height = if self.label.is_some() {
            label_height + label_spacing + slider_height
        } else {
            slider_height
        };

        constraints.constrain(Size::new(context.theme.layout.range_control_width, height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if self.style == SliderStyle::VerticalLevel {
            self.paint_level(bounds, context);
            return;
        }

        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        self.interaction.set_enabled(self.enabled);
        if !self.enabled && self.interaction.thumb_shape.is_animating() {
            self.interaction.thumb_shape.reset();
        }

        let mut accessibility = AccessibilityNode::new(AccessibilityRole::Slider, bounds);
        accessibility.label = self.accessibility_label.clone().or_else(|| self.label.clone());
        accessibility.numeric_value = Some(self.current_value());
        accessibility.numeric_minimum = Some(self.minimum);
        accessibility.numeric_maximum = Some(self.maximum);
        accessibility.enabled = self.enabled;
        accessibility.focusable = self.enabled;
        accessibility.focused = self.interaction.inner.borrow().focused;
        accessibility.identity = Some(self.interaction.identity);
        context.record_accessibility(accessibility);

        if let Some(label) = self.label.as_ref() {
            Text::label(label.as_str())
                .accessibility_hidden(true)
                .color(if self.enabled {
                    context.theme.slider.label
                } else {
                    context.theme.slider.disabled_label
                })
                .paint(
                    Rect::new(
                        bounds.origin.x,
                        bounds.origin.y,
                        bounds.size.width,
                        context.typography.label.line_height,
                    ),
                    context,
                );
        }

        let label_height = context.typography.label.line_height;
        let label_spacing = context.theme.spacing.extra_small;
        let thumb = context.theme.layout.control_thumb_size(false);
        let track_height = context.theme.layout.range_track_height;
        let slider_bounds = self.slider_bounds(bounds, label_height, label_spacing);

        let track_bounds = self.track_bounds(slider_bounds, thumb.width, track_height);

        let progress = self.progress();

        let hovered = self.interaction.is_hovered();

        let dragging = self.interaction.is_dragging();

        let background_color = if self.enabled {
            context.theme.slider.track
        } else {
            with_opacity(
                context.theme.slider.track,
                context.theme.slider.disabled_opacity,
            )
        };

        let accent_color = if !self.enabled {
            with_opacity(
                context.theme.slider.fill,
                context.theme.slider.disabled_opacity,
            )
        } else if dragging {
            context.theme.slider.pressed_fill
        } else if hovered {
            context.theme.slider.hovered_fill
        } else {
            context.theme.slider.fill
        };

        Rectangle::new()
            .color(RectangleColor::Custom(background_color))
            .radius(CornerRadius::Full)
            .shadow(ShadowStyle::None)
            .paint(track_bounds, context);

        let filled_width = track_bounds.size.width * progress;

        if filled_width > 0.0 {
            Rectangle::new()
                .color(RectangleColor::Custom(accent_color))
                .radius(CornerRadius::Full)
                .shadow(ShadowStyle::None)
                .paint(
                    Rect::new(
                        track_bounds.origin.x,
                        track_bounds.origin.y,
                        filled_width,
                        track_bounds.size.height,
                    ),
                    context,
                );
        }

        let knob_center_x = track_bounds.origin.x + track_bounds.size.width * progress;

        let visible_thumb = if dragging {
            context.theme.layout.control_thumb_size(true)
        } else {
            thumb
        };

        let knob_bounds = Rect::new(
            knob_center_x - visible_thumb.width / 2.0,
            slider_bounds.origin.y + (slider_bounds.size.height - visible_thumb.height) / 2.0,
            visible_thumb.width,
            visible_thumb.height,
        );

        let knob_color = if !self.enabled {
            context.theme.slider.disabled_knob
        } else if dragging || hovered {
            context.theme.slider.hovered_knob
        } else {
            context.theme.slider.knob
        };

        let knob_shadow = context.theme.slider.knob_shadow;
        let knob_radius = context.theme.slider.knob_radius.resolve(
            &context.theme.radius,
            knob_bounds.size.width,
            knob_bounds.size.height,
        );

        let interaction = self.interaction.inner.borrow();
        if interaction.focused && interaction.focus_visible && !interaction.dragging {
            Rectangle::new()
                .color(RectangleColor::Custom(context.theme.slider.focus_ring))
                .radius(CornerRadius::Custom(
                    knob_radius + context.theme.slider.focus_ring_width,
                ))
                .shadow(ShadowStyle::None)
                .paint(
                    knob_bounds.expanded(context.theme.slider.focus_ring_width),
                    context,
                );
        }
        drop(interaction);

        if self.interaction.thumb_shape.is_animating() {
            self.interaction.thumb_shape.paint_styled(
                knob_bounds,
                knob_radius,
                knob_color,
                if hovered {
                    context.theme.slider.hovered_knob_border
                } else {
                    context.theme.slider.knob_border
                },
                context.theme.slider.stroke_width,
                knob_shadow,
                context,
            );
        } else {
            Rectangle::new()
                .color(RectangleColor::Custom(knob_color))
                .radius(context.theme.slider.knob_radius)
                .border(super::BorderStyle::custom(
                    if hovered {
                        context.theme.slider.hovered_knob_border
                    } else {
                        context.theme.slider.knob_border
                    },
                    context.theme.slider.stroke_width,
                ))
                .shadow(knob_shadow)
                .paint(knob_bounds, context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if let ViewEvent::ReconcileComponents { retained } = event {
            if !retained.contains(&self.interaction.identity) {
                self.handle_event(bounds, &ViewEvent::PointerLeft, context);
                self.handle_event(bounds, &ViewEvent::FocusChanged { focused: false }, context);
            }
            return EventResult::Ignored;
        }

        if self.style == SliderStyle::VerticalLevel {
            return self.handle_level_event(bounds, event, context);
        }

        let enabled_changed = self.interaction.set_enabled(self.enabled);

        if enabled_changed {
            context.request_redraw_in(bounds.expanded(16.0));
        }

        if !self.enabled {
            return EventResult::Ignored;
        }

        let thumb = context.theme().layout.control_thumb_size(false);
        let metrics = SliderMetrics {
            label_height: context.typography().label.line_height,
            label_spacing: context.theme().spacing.extra_small,
            thumb_width: thumb.width,
            thumb_height: thumb.height,
            track_height: context.theme().layout.range_track_height,
            hit_padding: context.theme().layout.range_hit_padding,
        };
        let hit_bounds = self.hit_bounds(
            bounds,
            metrics.label_height,
            metrics.label_spacing,
            metrics.hit_padding,
        );

        match event {
            ViewEvent::FocusVisibilityChanged { visible } => {
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.focus_visible != *visible;
                inner.focus_visible = *visible;
                drop(inner);
                if changed {
                    context.request_redraw_in(bounds.expanded(16.0));
                }
                EventResult::Ignored
            }
            ViewEvent::KeyboardFocusRequested { bounds: target } => {
                let focused = target.is_some_and(|target| target == bounds);
                let mut inner = self.interaction.inner.borrow_mut();
                let changed = inner.focused != focused;
                inner.focused = focused;
                drop(inner);
                if changed {
                    context.request_redraw_in(bounds.expanded(16.0));
                }
                EventResult::Ignored
            }

            ViewEvent::ArrowLeft => self.adjust_from_keyboard(-1.0, bounds, context),
            ViewEvent::ArrowRight => self.adjust_from_keyboard(1.0, bounds, context),

            ViewEvent::KeyPressed { key, .. } => self.handle_keyboard(*key, bounds, context),

            ViewEvent::PointerMoved { position } => {
                let (state_changed, dragging, drag_offset_x) = {
                    let mut inner = self.interaction.inner.borrow_mut();

                    let hovered = hit_bounds.contains(*position);

                    let state_changed = inner.hovered != hovered;

                    inner.hovered = hovered;

                    (state_changed, inner.dragging, inner.drag_offset_x)
                };

                let value_changed = if dragging {
                    let value_changed =
                        self.update_from_pointer(bounds, position.x, drag_offset_x, metrics);
                    self.update_thumb_shape_for_drag(*position);
                    value_changed
                } else {
                    false
                };

                if state_changed || value_changed || dragging {
                    context.request_redraw_in(bounds.expanded(16.0));
                }

                if dragging {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }

            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } => {
                if !hit_bounds.contains(*position) {
                    return EventResult::Ignored;
                }

                let knob_bounds = self.knob_bounds(
                    bounds,
                    metrics.label_height,
                    metrics.label_spacing,
                    metrics.thumb_width,
                    metrics.thumb_height,
                    metrics.track_height,
                );

                let pressed_inside_knob = knob_bounds.contains(*position);

                let drag_offset_x = if pressed_inside_knob {
                    position.x
                        - self.knob_center_x(
                            bounds,
                            metrics.label_height,
                            metrics.label_spacing,
                            metrics.thumb_width,
                            metrics.track_height,
                        )
                } else {
                    0.0
                };

                {
                    let mut inner = self.interaction.inner.borrow_mut();

                    inner.hovered = true;
                    inner.dragging = true;
                    inner.drag_offset_x = drag_offset_x;
                }

                if !pressed_inside_knob {
                    self.update_from_pointer(bounds, position.x, 0.0, metrics);
                }
                self.update_thumb_shape_for_drag(*position);

                context.request_redraw_in(bounds.expanded(16.0));

                EventResult::Consumed
            }

            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } => {
                let (was_dragging, drag_offset_x) = {
                    let mut inner = self.interaction.inner.borrow_mut();

                    let was_dragging = inner.dragging;

                    let drag_offset_x = inner.drag_offset_x;

                    inner.dragging = false;
                    inner.drag_offset_x = 0.0;
                    inner.hovered = hit_bounds.contains(*position);

                    (was_dragging, drag_offset_x)
                };

                if !was_dragging {
                    return EventResult::Ignored;
                }

                self.update_from_pointer(bounds, position.x, drag_offset_x, metrics);
                self.end_thumb_shape_drag(*position);
                self.value.commit();

                context.request_redraw_in(bounds.expanded(16.0));

                EventResult::Consumed
            }

            ViewEvent::PointerLeft => {
                let changed = {
                    let mut inner = self.interaction.inner.borrow_mut();

                    let changed = inner.hovered;

                    inner.hovered = false;

                    changed
                };

                if changed {
                    context.request_redraw_in(bounds.expanded(16.0));
                }

                EventResult::Ignored
            }

            ViewEvent::FocusChanged { focused: false } => {
                let was_dragging = {
                    let mut inner = self.interaction.inner.borrow_mut();

                    let was_dragging = inner.dragging;

                    inner.hovered = false;
                    inner.dragging = false;
                    inner.focused = false;

                    was_dragging
                };

                if was_dragging {
                    self.interaction.thumb_shape.end();
                    self.value.commit();
                }

                context.request_redraw_in(bounds.expanded(16.0));

                EventResult::Ignored
            }

            _ => EventResult::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::geometry::Point;
    use crate::state::State;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn keyboard_focus_remains_visible_away_from_the_pointer_and_reaches_both_ends() {
        use crate::platform::Key;
        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let focus_ring = Color::rgb(199, 40, 169);
            theme.slider.focus_ring = focus_ring;
            for style in [SliderStyle::Standard, SliderStyle::VerticalLevel] {
                let value = State::new(14.0_f32);
                let interaction = SliderInteractionState::new();
                let slider = Slider::with_interaction(value.binding(), interaction.clone())
                    .style(style)
                    .accessibility_label("Text Size")
                    .range(10.0..=24.0)
                    .step(4.0);
                let bounds = Rect::new(21.0, 43.0, 120.0, 100.0);
                let mut text = TextMeasurer::new();
                let mut event = EventContext::new(&theme, &theme.typography, &mut text);
                let key = |key| ViewEvent::KeyPressed { key, modifiers: Default::default() };
                assert_eq!(slider.handle_event(bounds, &key(Key::End), &mut event), EventResult::Ignored);
                assert_eq!(value.get(), 14.0);
                slider.handle_event(
                    bounds, &ViewEvent::KeyboardFocusRequested { bounds: Some(bounds) }, &mut event,
                );
                slider.handle_event(bounds, &ViewEvent::FocusVisibilityChanged { visible: true }, &mut event);
                for (key_code, expected) in [(Key::End, 24.0), (Key::ArrowLeft, 22.0), (Key::Home, 10.0)] {
                    assert_eq!(slider.handle_event(bounds, &key(key_code), &mut event), EventResult::Consumed);
                    assert_eq!(value.get(), expected);
                    assert_eq!(slider.current_value(), expected);
                }
                assert!(!interaction.is_hovered());
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                slider.paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes));
                assert!(display.commands().iter().any(|command| matches!(command,
                    DrawCommand::FillRoundedRect { color, .. } | DrawCommand::StrokeRoundedRect { color, .. }
                    if *color == focus_ring
                )));
                assert_eq!(nodes[0].label.as_deref(), Some("Text Size"));
                assert!(nodes[0].focused);
                assert_eq!(nodes[0].numeric_value, Some(10.0));
            }
        }
    }

    #[test]
    fn drag_updates_value_immediately_and_retains_thumb_physics() {
        let value = State::new(0.25_f32);
        let interaction = SliderInteractionState::new();
        let slider = Slider::with_interaction(value.binding(), interaction.clone());
        let bounds = Rect::new(24.0, 40.0, 200.0, 28.0);
        let mut text_measurer = TextMeasurer::new();
        let mut event_context =
            EventContext::new(&Theme::LIGHT, &Typography::DEFAULT, &mut text_measurer);

        let press = Point::new(75.0, 54.0);
        assert_eq!(
            slider.handle_event(
                bounds,
                &ViewEvent::PointerPressed {
                    position: press,
                    button: PointerButton::Primary,
                },
                &mut event_context,
            ),
            EventResult::Consumed
        );
        assert_eq!(
            slider.handle_event(
                bounds,
                &ViewEvent::PointerMoved {
                    position: Point::new(170.0, 54.0),
                },
                &mut event_context,
            ),
            EventResult::Consumed
        );
        assert!(value.get() > 0.65, "logical value must not lag the pointer");

        let rebuilt = Slider::with_interaction(value.binding(), interaction);
        let mut display_list = DisplayList::new();
        let mut paint_context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        rebuilt.paint(bounds, &mut paint_context);

        assert!(
            display_list
                .commands()
                .iter()
                .any(|command| matches!(command, DrawCommand::FillPolygon { .. }))
        );
    }

    #[test]
    fn end_stop_discards_pointer_velocity_until_thumb_moves_inward() {
        let value = State::new(0.5_f32);
        let interaction = SliderInteractionState::new();
        let slider = Slider::with_interaction(value.binding(), interaction.clone());
        let bounds = Rect::new(24.0, 40.0, 200.0, 28.0);
        let mut text_measurer = TextMeasurer::new();
        let mut context =
            EventContext::new(&Theme::LIGHT, &Typography::DEFAULT, &mut text_measurer);

        let center = Point::new(124.0, 54.0);
        slider.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: center,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        slider.handle_event(
            bounds,
            &ViewEvent::PointerMoved {
                position: Point::new(400.0, 54.0),
            },
            &mut context,
        );
        assert_eq!(value.get(), 1.0);
        assert!(!interaction.thumb_shape.is_active());
        assert!(
            interaction.thumb_shape.is_animating(),
            "strain should recover at the wall instead of snapping"
        );

        slider.handle_event(
            bounds,
            &ViewEvent::PointerMoved {
                position: Point::new(180.0, 54.0),
            },
            &mut context,
        );
        assert!(value.get() < 1.0);
        assert!(interaction.thumb_shape.is_active());
    }
}

impl Slider {
    fn handle_keyboard(
        &self,
        key: crate::platform::Key,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        use crate::platform::Key;
        match key {
            Key::Home => self.select_from_keyboard(self.minimum, bounds, context),
            Key::End => self.select_from_keyboard(self.maximum, bounds, context),
            Key::ArrowLeft | Key::ArrowDown => self.adjust_from_keyboard(-1.0, bounds, context),
            Key::ArrowRight | Key::ArrowUp => self.adjust_from_keyboard(1.0, bounds, context),
            _ => EventResult::Ignored,
        }
    }

    fn adjust_from_keyboard(
        &self,
        direction: f32,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let increment = self
            .step
            .unwrap_or_else(|| ((self.maximum - self.minimum) / 100.0).max(f32::EPSILON));
        let current = self.current_value();
        let value = if direction < 0.0 {
            previous_slider_value(
                current, self.minimum, self.maximum, increment, self.step.is_some(),
            )
        } else {
            current + increment
        };
        self.select_from_keyboard(value, bounds, context)
    }

    fn select_from_keyboard(
        &self,
        value: f32,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if !self.interaction.inner.borrow().focused {
            return EventResult::Ignored;
        }
        let value = self.sanitize_value(value);
        if !values_equal(value, self.current_value()) {
            self.value.set_without_notification(value);
            self.value.commit();
            context.request_redraw_in(bounds.expanded(16.0));
        }
        context.request_keyboard_focus_by_identity(self.interaction.identity);
        EventResult::Consumed
    }
}

pub(super) fn previous_slider_value(
    current: f32,
    minimum: f32,
    maximum: f32,
    increment: f32,
    discrete: bool,
) -> f32 {
    if !discrete || current != maximum {
        return current - increment;
    }
    // The final interval can be shorter than an ordinary step.
    let last_step = (((maximum - minimum) / increment).ceil() - 1.0).max(0.0);
    let previous = minimum + last_step * increment;
    if values_equal(previous, maximum) {
        previous - increment
    } else {
        previous
    }
}

fn values_equal(first: f32, second: f32) -> bool {
    let scale = first.abs().max(second.abs()).max(1.0);

    (first - second).abs() <= f32::EPSILON * scale * 4.0
}

fn with_opacity(color: Color, opacity: f32) -> Color {
    let opacity = if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };

    color.with_alpha((color.alpha as f32 * opacity).round() as u8)
}

#[cfg(test)]
mod reconciliation_tests {
    use super::*;
    use crate::{state::State, theme::Theme, typography::TextMeasurer};
    #[test]
    fn removing_a_slider_releases_its_drag_but_an_ordinary_rebuild_does_not() {
        let value = State::new(0.5);
        let interaction = SliderInteractionState::new();
        interaction.inner.borrow_mut().dragging = true;
        let slider = Slider::with_interaction(value.binding(), interaction.clone());
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 300.0, 40.0);
        slider.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: vec![interaction.identity],
            },
            &mut cx,
        );
        assert!(interaction.is_dragging());
        slider.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: Vec::new(),
            },
            &mut cx,
        );
        assert!(!interaction.is_dragging());
    }
}

use super::omochi_shape::{MagneticSelectionMotion, OmochiPreset, OmochiShape};
use super::{
    BorderStyle, Button, ButtonInteractionState, ButtonStyle, HStack, Icon, Rectangle,
    RectangleColor, Text, ZStackAlignment,
};
use crate::accessibility::{AccessibilityIdentity, AccessibilityNode, AccessibilityRole};
use crate::animation::Animation;
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Point, Rect, Size};
use crate::layout::{IntoStackChild, StackAlignment, StackDistribution, StackGap, ViewExt};
use crate::platform::{Key, PointerButton};
use crate::state::Binding;
use crate::theme::{Color, ConnectedSelectionTokens, CornerRadius, ShadowStyle};
use crate::view::{Constraints, MeasureContext, PaintContext, View};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

struct SegmentedItem {
    value: usize,
    label: String,
    enabled: bool,
    interaction: ButtonInteractionState,
}

#[derive(Clone)]
pub struct SegmentedControlInteractionState {
    identity: AccessibilityIdentity,
    indicator_shape: OmochiShape,
    selection_motion: MagneticSelectionMotion,
    items: Rc<RefCell<Vec<ButtonInteractionState>>>,
}

impl SegmentedControlInteractionState {
    pub fn new() -> Self {
        Self {
            identity: AccessibilityIdentity::default(),
            indicator_shape: OmochiShape::displacement(OmochiPreset::SelectionIndicator),
            selection_motion: MagneticSelectionMotion::default(),
            items: Rc::new(RefCell::new(Vec::new())),
        }
    }
    fn item(&self, index: usize) -> ButtonInteractionState {
        let mut items = self.items.borrow_mut();
        if index >= items.len() {
            items.resize_with(index + 1, ButtonInteractionState::new);
        }
        items[index].clone()
    }
}

impl Default for SegmentedControlInteractionState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SegmentedControl {
    selection: Binding<usize>,
    items: Vec<SegmentedItem>,
    enabled: bool,
    accessibility_label: Option<String>,
    on_change: Option<Rc<RefCell<Box<dyn FnMut(usize)>>>>,
    interaction_state: SegmentedControlInteractionState,
}

impl SegmentedControl {
    pub fn new(selection: Binding<usize>) -> Self {
        Self::with_interaction(selection, SegmentedControlInteractionState::new())
    }

    pub fn with_interaction(
        selection: Binding<usize>,
        interaction_state: SegmentedControlInteractionState,
    ) -> Self {
        Self {
            selection,
            items: Vec::new(),
            enabled: true,
            accessibility_label: None,
            on_change: None,
            interaction_state,
        }
    }

    pub fn item(mut self, value: usize, label: impl Into<String>) -> Self {
        let interaction = self.interaction_state.item(self.items.len());
        self.items.push(SegmentedItem {
            value,
            label: label.into(),
            enabled: true,
            interaction,
        });

        self
    }

    pub fn disabled_item(mut self, value: usize, label: impl Into<String>) -> Self {
        let interaction = self.interaction_state.item(self.items.len());
        self.items.push(SegmentedItem {
            value,
            label: label.into(),
            enabled: false,
            interaction,
        });

        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_change(mut self, callback: impl FnMut(usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn selected_value(&self) -> usize {
        self.selection.get()
    }

    fn item_button(&self, item: &SegmentedItem, theme: &crate::theme::Theme) -> Button {
        let enabled = self.enabled && item.enabled;
        let selected = self.selection.get() == item.value;
        let foreground = if !enabled {
            theme.segmented_control.disabled_foreground
        } else if selected {
            theme.segmented_control.selected_foreground
        } else {
            theme.segmented_control.foreground
        };

        let label = Text::label(item.label.clone())
            .accessibility_hidden(true)
            .alignment(crate::typography::TextAlignment::Center)
            .color(foreground);
        let content = if let Some(group) = theme.segmented_control.connected {
            let mut line = HStack::new()
                .alignment(StackAlignment::Center)
                .distribution(StackDistribution::Center)
                .gap(StackGap::ExtraSmall);
            if selected {
                line = line.child(Icon::new(group.selected_symbol).size(14.0).color(foreground));
            }
            line.child(label.single_line(true)).into_stack_child()
        } else {
            label.font_size(13.0)
                .weight(if selected { 600 } else { 500 })
                .height(18.0)
        };
        Button::with_interaction(item.interaction.clone())
            .content_padding(false)
            .style(ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground,
            })
            .radius(CornerRadius::Full)
            .shadow(ShadowStyle::None)
            .focus_ring(false)
            .omochi(false)
            .alignment(ZStackAlignment::Center)
            .enabled(enabled)
            .accessibility_role(AccessibilityRole::RadioButton)
            .accessibility_label(item.label.clone())
            .accessibility_checked(selected)
            .accessibility_selected(selected)
            .content(content)
    }

    fn selected_index(&self, value: usize) -> Option<usize> {
        self.items.iter().position(|item| item.value == value)
    }

    fn segment_bounds(&self, bounds: Rect, inset: f32) -> Vec<Rect> {
        if self.items.is_empty() {
            return Vec::new();
        }

        let inner_bounds = Rect::new(
            bounds.origin.x + inset,
            bounds.origin.y + inset,
            (bounds.size.width - inset * 2.0).max(0.0),
            (bounds.size.height - inset * 2.0).max(0.0),
        );

        let segment_width = inner_bounds.size.width / self.items.len() as f32;

        self.items
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Rect::new(
                    inner_bounds.origin.x + segment_width * index as f32,
                    inner_bounds.origin.y,
                    segment_width,
                    inner_bounds.size.height,
                )
            })
            .collect()
    }

    fn paint_connected(
        &self,
        bounds: Rect,
        group: ConnectedSelectionTokens,
        context: &mut PaintContext<'_>,
    ) {
        let segments = self.segment_bounds(bounds, context.theme.layout.segmented_control_inset);
        if segments.is_empty() {
            return;
        }
        let press = self.interaction_state.selection_motion.drag_position();
        let pressed = press.map(|x| {
            MagneticSelectionMotion::nearest_index(&self.segment_centers(&segments), x)
        });
        let motion = context.theme.motion.selection;
        let transition = self.selection.transition().map(|change| {
            let sample = Animation::new(change.started_at, motion.duration)
                .easing(motion.easing)
                .sample(Instant::now());
            if let Some(next) = sample.next_redraw_at {
                context.request_redraw_in_at(bounds, next);
            }
            (change.from, sample.progress.clamp(0.0, 1.0))
        });
        let tokens = context.theme.segmented_control;
        for (index, (item, target)) in self.items.iter().zip(segments).enumerate() {
            let first = index == 0;
            let last = index + 1 == self.items.len();
            let gap = (group.spacing * 0.5).min(target.size.width * 0.25);
            let leading_inset = if first { 0.0 } else { gap };
            let trailing_inset = if last { 0.0 } else { gap };
            let frame = Rect::new(
                target.origin.x + leading_inset,
                target.origin.y,
                target.size.width - leading_inset - trailing_inset,
                target.size.height,
            );
            let enabled = self.enabled && item.enabled;
            let is_pressed = enabled && pressed == Some(index);
            let checked = item.value == self.selection.get();
            let full_radius = frame.size.width.min(frame.size.height) * 0.5;
            let inner_radius = if is_pressed { group.pressed_inner_radius } else { group.inner_radius };
            let resting = [
                if first { full_radius } else { inner_radius },
                if last { full_radius } else { inner_radius },
                if last { full_radius } else { inner_radius },
                if first { full_radius } else { inner_radius },
            ];
            let selected_amount = transition.map_or(f32::from(checked), |(previous, progress)| {
                let from = f32::from(previous == item.value);
                from + (f32::from(checked) - from) * progress
            });
            let radii = resting.map(|radius| {
                if is_pressed { radius } else { radius + (full_radius - radius) * selected_amount }
            });
            let background = if !enabled {
                context.theme.colors.text_primary.with_alpha(31)
            } else {
                let base = if checked { tokens.indicator_background } else { tokens.background };
                let state_alpha = if is_pressed { 26 } else if item.interaction.is_hovered() { 20 } else { 0 };
                tokens.foreground.with_alpha(state_alpha).over(base)
            };
            context.display_list.push(DrawCommand::FillRoundedCornersRect {
                rect: frame, radii, color: background,
            });
            let focused = enabled && item.interaction.is_focus_visible();
            let resting_outline = enabled && context.theme.show_button_boundaries;
            if focused || resting_outline {
                let (color, width) = if focused {
                    (tokens.focus_ring, tokens.focus_ring_width)
                } else {
                    let color = context.theme.colors.text_secondary.contrasting_outline_on(background);
                    (color, 2.0)
                };
                context.display_list.push(DrawCommand::StrokeInsideRoundedCornersRect {
                    rect: frame, radii, color, width,
                });
            }
            self.item_button(item, context.theme).paint(target, context);
        }
    }

    fn segment_centers(&self, segment_bounds: &[Rect]) -> Vec<f32> {
        segment_bounds
            .iter()
            .map(|segment| segment.origin.x + segment.size.width / 2.0)
            .collect()
    }

    fn keyboard_target(&self, event: &ViewEvent) -> Option<usize> {
        if !self.enabled || self.items.is_empty() {
            return None;
        }
        let current = self
            .items
            .iter()
            .position(|item| item.interaction.is_focused())?;
        let direction = match event {
            ViewEvent::KeyPressed {
                key: Key::ArrowRight | Key::ArrowDown,
                ..
            } => 1,
            ViewEvent::KeyPressed {
                key: Key::ArrowLeft | Key::ArrowUp,
                ..
            } => -1,
            ViewEvent::KeyPressed { key: Key::Home, .. } => {
                return self.items.iter().position(|item| item.enabled);
            }
            ViewEvent::KeyPressed { key: Key::End, .. } => {
                return self.items.iter().rposition(|item| item.enabled);
            }
            _ => return None,
        };
        let mut index = current;
        for _ in 0..self.items.len() {
            index = if direction > 0 {
                (index + 1) % self.items.len()
            } else {
                (index + self.items.len() - 1) % self.items.len()
            };
            if self.items[index].enabled {
                return Some(index);
            }
        }
        None
    }
}

impl View for SegmentedControl {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        if self.items.is_empty() {
            return constraints.constrain(Size::ZERO);
        }

        let inset = context.theme.layout.segmented_control_inset;
        let segment_height = context.theme.layout.segmented_control_height;
        let mut maximum_width = context.theme.layout.segmented_item_min_width;

        for item in &self.items {
            let measured = self.item_button(item, context.theme).measure(
                Constraints::loose(Size::new(f32::INFINITY, segment_height)),
                context,
            );

            maximum_width = maximum_width.max(measured.width);
        }

        constraints.constrain(Size::new(
            maximum_width * self.items.len() as f32 + inset * 2.0,
            segment_height + inset * 2.0,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }
        if !self.enabled && self.interaction_state.indicator_shape.is_animating() {
            self.interaction_state.indicator_shape.reset();
        }

        let mut node = AccessibilityNode::new(AccessibilityRole::RadioGroup, bounds);
        node.identity = Some(self.interaction_state.identity);
        node.label = self.accessibility_label.clone();
        node.enabled = self.enabled;
        context.record_accessibility(node);

        if let Some(group) = context.theme.segmented_control.connected {
            self.paint_connected(bounds, group, context);
            return;
        }
        Rectangle::new()
            .color(RectangleColor::Custom(
                context.theme.segmented_control.background,
            ))
            .radius(context.theme.segmented_control.radius)
            .shadow(ShadowStyle::None)
            .border(BorderStyle::custom(
                context.theme.segmented_control.border,
                context.theme.segmented_control.stroke_width,
            ))
            .paint(bounds, context);

        if self
            .items
            .iter()
            .any(|item| item.interaction.is_focus_visible())
        {
            Rectangle::new()
                .color(RectangleColor::Custom(crate::theme::Color::TRANSPARENT))
                .radius(context.theme.segmented_control.radius)
                .border(BorderStyle::custom(
                    context.theme.segmented_control.focus_ring,
                    context.theme.segmented_control.focus_ring_width,
                ))
                .paint(bounds, context);
        }

        let inset = context.theme.layout.segmented_control_inset;
        let segment_bounds = self.segment_bounds(bounds, inset);

        if segment_bounds.is_empty() {
            return;
        }

        if let Some(selected_index) = self.selected_index(self.selection.get()) {
            let segment_width = segment_bounds[0].size.width;
            let fallback_center = segment_bounds[selected_index].origin.x + segment_width / 2.0;
            let sample = self
                .interaction_state
                .selection_motion
                .sample_for_motion(fallback_center, context.theme.motion.omochi.enabled);
            let previous_direction = self.interaction_state.selection_motion.surface_direction();

            if sample.direction != 0.0 && sample.pull_distance > 0.0 {
                if previous_direction != 0.0 && previous_direction != sample.direction {
                    self.interaction_state.indicator_shape.end();
                }
                if previous_direction != sample.direction
                    || !self.interaction_state.indicator_shape.is_active()
                {
                    let edge = sample.direction * segment_width / 2.0;
                    self.interaction_state
                        .indicator_shape
                        .begin(Point::new(edge, 0.0));
                    self.interaction_state
                        .selection_motion
                        .set_surface_direction(sample.direction);
                }
                let edge = sample.direction * segment_width / 2.0;
                self.interaction_state.indicator_shape.moved(Point::new(
                    edge + sample.direction * sample.pull_distance,
                    0.0,
                ));
            }
            if sample.completed {
                self.interaction_state.indicator_shape.end();
                self.interaction_state
                    .selection_motion
                    .set_surface_direction(0.0);
                self.selection.commit();
            }
            if sample.animating || self.interaction_state.indicator_shape.is_animating() {
                context.request_redraw_in_at(
                    bounds.expanded(20.0),
                    Instant::now() + Duration::from_millis(8),
                );
            }

            let indicator_bounds = Rect::new(
                sample.center - segment_width / 2.0,
                segment_bounds[0].origin.y,
                segment_width,
                segment_bounds[0].size.height,
            );

            let outer_radius = context.theme.segmented_control.radius.resolve(
                &context.theme.radius,
                bounds.size.width,
                bounds.size.height,
            );

            let indicator_radius = (outer_radius - inset).max(0.0);

            context.display_list.push(DrawCommand::PushRoundedClip {
                rect: bounds,
                radius: outer_radius,
            });
            self.interaction_state.indicator_shape.paint_styled(
                indicator_bounds,
                indicator_radius,
                context.theme.segmented_control.indicator_background,
                context.theme.segmented_control.indicator_border,
                context.theme.segmented_control.stroke_width,
                context.theme.segmented_control.indicator_shadow,
                context,
            );
            context.display_list.push(DrawCommand::PopClip);
        }

        for (item, item_bounds) in self.items.iter().zip(segment_bounds) {
            self.item_button(item, context.theme)
                .paint(item_bounds, context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if let ViewEvent::ReconcileComponents { retained } = event {
            if !retained.contains(&self.interaction_state.identity) {
                self.interaction_state
                    .selection_motion
                    .cancel(bounds.origin.x);
                self.interaction_state.indicator_shape.reset();
            }
        }
        let inset = context.theme().layout.segmented_control_inset;
        let defer_selection = context.theme().motion.omochi.enabled
            && context.theme().segmented_control.connected.is_none();
        let segment_bounds = self.segment_bounds(bounds, inset);
        let centers = self.segment_centers(&segment_bounds);
        let selected_index = self.selected_index(self.selection.get()).unwrap_or(0);
        let current_center = centers
            .get(selected_index)
            .copied()
            .unwrap_or(bounds.origin.x);

        match event {
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if self.enabled && bounds.contains(*position) && !centers.is_empty() => {
                self.interaction_state.selection_motion.begin_drag(
                    position.x,
                    current_center,
                    &centers,
                );
                context.request_redraw_in(bounds.expanded(20.0));
                return EventResult::Consumed;
            }
            ViewEvent::PointerMoved { position }
                if self.interaction_state.selection_motion.is_dragging() =>
            {
                self.interaction_state
                    .selection_motion
                    .move_drag(position.x, &centers);
                context.request_redraw_in(bounds.expanded(20.0));
                return EventResult::Consumed;
            }
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } if self.interaction_state.selection_motion.is_dragging() => {
                let mut index = self
                    .interaction_state
                    .selection_motion
                    .end_drag(position.x, &centers);
                if !self.items.get(index).is_some_and(|item| item.enabled) {
                    index = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| item.enabled)
                        .min_by(|(lhs, _), (rhs, _)| {
                            (centers[*lhs] - position.x)
                                .abs()
                                .total_cmp(&(centers[*rhs] - position.x).abs())
                        })
                        .map(|(index, _)| index)
                        .unwrap_or(selected_index);
                    self.interaction_state
                        .selection_motion
                        .select(current_center, centers[index]);
                }
                let value = self.items[index].value;
                if self.selection.get() != value {
                    self.interaction_state.selection_motion.publish_selection(
                        &self.selection, value, defer_selection,
                    );
                    if let Some(on_change) = self.on_change.as_ref() {
                        (on_change.borrow_mut())(value);
                    }
                }
                context.request_keyboard_focus(segment_bounds[index]);
                context.request_redraw_in(bounds.expanded(20.0));
                return EventResult::Consumed;
            }
            ViewEvent::FocusChanged { focused: false }
                if self.interaction_state.selection_motion.is_dragging() =>
            {
                self.interaction_state
                    .selection_motion
                    .cancel(current_center);
                self.interaction_state.indicator_shape.end();
            }
            _ => {}
        }

        if let Some(index) = self.keyboard_target(event)
            && let Some(target_bounds) = segment_bounds.get(index).copied()
        {
            let from_center = centers
                .get(selected_index)
                .copied()
                .unwrap_or(current_center);
            self.interaction_state
                .selection_motion
                .select(from_center, centers[index]);
            self.interaction_state.selection_motion.publish_selection(
                &self.selection, self.items[index].value, defer_selection,
            );
            if let Some(on_change) = self.on_change.as_ref() {
                (on_change.borrow_mut())(self.items[index].value);
            }
            context.request_keyboard_focus(target_bounds);
            context.request_redraw_in(bounds.expanded(16.0));
            return EventResult::Consumed;
        }

        let broadcast = event.requires_broadcast();
        let mut result = EventResult::Ignored;

        for (item, item_bounds) in self.items.iter().zip(segment_bounds) {
            if !broadcast && !event.is_inside(item_bounds) {
                continue;
            }

            let item_result =
                self.item_button(item, context.theme())
                    .handle_event(item_bounds, event, context);

            result = result.merge(item_result);

            if !broadcast && item_result.is_consumed() {
                break;
            }
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::{MagneticSelectionMotion, SegmentedControl, SegmentedControlInteractionState};
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::event::{EventContext, ViewEvent};
    use crate::geometry::Rect;
    use crate::platform::Key;
    use crate::state::State;
    use crate::theme::Theme;
    use crate::typography::{TextAlignment, TextMeasurer, Typography};
    use crate::view::{PaintContext, View};
    use std::rc::Rc;

    #[test]
    fn rebuild_retains_segment_focus_and_keyboard_skips_disabled_items() {
        let value = State::new(10);
        let state = SegmentedControlInteractionState::new();
        let build = || {
            SegmentedControl::with_interaction(value.binding(), state.clone())
                .item(10, "First")
                .disabled_item(20, "Unavailable")
                .item(30, "Last")
        };
        let original = build();
        let bounds = Rect::new(0.0, 0.0, 300.0, 30.0);
        let theme = crate::theme::Theme::LIGHT;
        let regions = original.segment_bounds(bounds, theme.layout.segmented_control_inset);
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        original.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(regions[0]),
            },
            &mut context,
        );
        assert!(original.items[0].interaction.is_focused());
        let rebuilt = build();
        assert!(rebuilt.items[0].interaction.is_focused());
        assert!(Rc::ptr_eq(
            &original.interaction_state.items,
            &rebuilt.interaction_state.items
        ));
        rebuilt.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::ArrowRight,
                modifiers: Default::default(),
            },
            &mut context,
        );
        assert_eq!(value.get(), 30);
        let disabled = build().enabled(false);
        disabled.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Home,
                modifiers: Default::default(),
            },
            &mut context,
        );
        assert_eq!(value.get(), 30);
        let mut reduced = Theme::LIGHT;
        reduced.motion = reduced.motion.reduced();
        let mut list = crate::draw_command::DisplayList::new();
        rebuilt.paint(
            bounds,
            &mut PaintContext::new(&mut list, &reduced, &reduced.typography, &mut text),
        );
        assert!(
            !list
                .commands()
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::DrawContour { .. }))
        );
        let expected = regions[2];
        assert!(list.commands().iter().any(|cmd| matches!(cmd,
            DrawCommand::FillRoundedRect { rect, .. } if *rect == expected)));
    }

    #[test]
    fn connected_selection_paints_individual_shapes_a_check_and_a_gap() {
        let selection = State::new(1);
        let view = SegmentedControl::new(selection.binding())
            .item(0, "Light")
            .item(1, "Dark")
            .item(2, "System");
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = crate::draw_command::DisplayList::new();
        view.paint(
            Rect::new(0.0, 0.0, 300.0, 36.0),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        let surfaces: Vec<_> = list.commands().iter().filter_map(|command| match command {
            DrawCommand::FillRoundedCornersRect { rect, radii, color } => Some((rect, radii, color)),
            _ => None,
        }).collect();
        assert_eq!(surfaces.len(), 3);
        let (first, first_radii, _) = surfaces[0];
        let (middle, middle_radii, middle_color) = surfaces[1];
        assert!((middle.origin.x - first.origin.x - first.size.width - 2.0).abs() < 0.001);
        assert!(first_radii[0] > first_radii[1]);
        assert_eq!(*middle_radii, [middle.size.height / 2.0; 4]);
        assert_eq!(*middle_color, theme.segmented_control.indicator_background);
        assert_eq!(list.commands().iter().filter(|command| matches!(command, DrawCommand::DrawSvg { .. })).count(), 1);
    }

    #[test]
    fn connected_segments_have_contrasting_boundaries_at_rest_when_requested() {
        let selection = State::new(1);
        let view = SegmentedControl::new(selection.binding())
            .item(0, "Light")
            .item(1, "Dark")
            .disabled_item(2, "System");
        let bounds = Rect::new(0.0, 0.0, 300.0, 36.0);
        let mut text = TextMeasurer::new();

        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let mut list = DisplayList::new();
            view.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
            assert!(!list.commands().iter().any(|command| {
                matches!(command, DrawCommand::StrokeInsideRoundedCornersRect { .. })
            }));

            theme.show_button_boundaries = true;
            let mut list = DisplayList::new();
            view.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
            let strokes: Vec<_> = list.commands().iter().filter_map(|command| match command {
                DrawCommand::StrokeInsideRoundedCornersRect { rect, radii, color, width } => {
                    Some((rect, radii, color, width))
                }
                _ => None,
            }).collect();
            assert_eq!(strokes.len(), 2);
            let fills: Vec<_> = list.commands().iter().filter_map(|command| match command {
                DrawCommand::FillRoundedCornersRect { rect, radii, color } => Some((rect, radii, color)),
                _ => None,
            }).collect();
            assert_eq!(fills.len(), 3);
            for ((rect, radii, color), (stroke_rect, stroke_radii, stroke_color, width)) in fills.into_iter().zip(strokes) {
                assert_eq!((stroke_rect, stroke_radii, *width), (rect, radii, 2.0));
                assert!(stroke_color.contrast_ratio(*color) >= 3.0);
            }
        }
    }

    #[test]
    fn magnetic_center_clamps_to_reference_end_stops() {
        let centers = [70.0, 170.0, 270.0];
        assert_eq!(
            MagneticSelectionMotion::magnetic_center(&centers, -50.0, 0.0),
            70.0
        );
        assert_eq!(
            MagneticSelectionMotion::magnetic_center(&centers, 400.0, 0.0),
            270.0
        );
    }

    #[test]
    fn fast_drag_weakens_magnetic_capture() {
        let centers = [70.0, 170.0, 270.0];
        let slow = MagneticSelectionMotion::magnetic_center(&centers, 100.0, 0.0);
        let fast = MagneticSelectionMotion::magnetic_center(&centers, 100.0, 2_000.0);
        assert!(slow < fast);
        assert!((70.0..=100.0).contains(&slow));
        assert!((70.0..=100.0).contains(&fast));
    }

    #[test]
    fn labels_are_centered_in_each_segment() {
        let selection = State::new(0_usize);
        let control = SegmentedControl::new(selection.binding()).item(0, "Canvas");
        let theme = Theme::LIGHT;
        let bounds = Rect::new(20.0, 30.0, 104.0, 34.0);
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut paint_context = PaintContext::new(
            &mut display_list,
            &theme,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        control.paint(bounds, &mut paint_context);

        let command = display_list
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::DrawText { command } if command.text == "Canvas" => Some(command),
                _ => None,
            });
        let command = command.expect("segment label should be painted");
        assert_eq!(command.alignment, TextAlignment::Center);
        assert_eq!(command.bounds.origin.x, bounds.origin.x + 2.0);
        assert_eq!(command.bounds.size.width, 100.0);
        assert_eq!(command.bounds.size.height, 18.0);
        assert_eq!(command.bounds.origin.y, bounds.origin.y + 8.0);
    }
}

#[cfg(test)]
mod drag_lifecycle_tests {
    use super::*;
    use crate::{state::State, theme::Theme, typography::TextMeasurer};
    #[test]
    fn removal_cancels_drag_but_retained_identity_preserves_it() {
        let selection = State::new(0usize);
        let interaction = SegmentedControlInteractionState::new();
        let view = SegmentedControl::with_interaction(selection.binding(), interaction.clone())
            .item(0, "First")
            .item(1, "Second");
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 320.0, 44.0);
        view.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: Point::new(30.0, 12.0),
                button: PointerButton::Primary,
            },
            &mut cx,
        );
        assert!(interaction.selection_motion.is_dragging());
        view.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: vec![interaction.identity],
            },
            &mut cx,
        );
        assert!(interaction.selection_motion.is_dragging());
        view.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: Vec::new(),
            },
            &mut cx,
        );
        assert!(!interaction.selection_motion.is_dragging());
    }
}

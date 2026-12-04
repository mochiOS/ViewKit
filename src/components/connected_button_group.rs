use super::{
    Button, ButtonInteractionState, ButtonSize, ButtonStyle, HStack, Icon, SymbolName, Text,
};
use crate::{
    accessibility::{AccessibilityIdentity, AccessibilityNode, AccessibilityRole},
    animation::Animation,
    draw_command::DrawCommand,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Point, Rect, Size},
    layout::{StackAlignment, StackDistribution, StackGap},
    state::Binding,
    theme::{Color, ShadowStyle, Theme},
    view::{Constraints, MeasureContext, PaintContext, View},
};
use std::{collections::BTreeSet, time::Instant};

const TARGET: f32 = 48.0;
const FACE_HEIGHT: f32 = 40.0;

#[derive(Clone)]
struct Item {
    value: usize,
    label: String,
    enabled: bool,
    interaction: ButtonInteractionState,
}

/// A connected group of independent choices. Zero or more items can be selected.
/// Build it once and clone it into the view tree to retain focus across rebuilds.
#[derive(Clone)]
pub struct ConnectedButtonGroup {
    selection: Binding<BTreeSet<usize>>,
    items: Vec<Item>,
    identity: AccessibilityIdentity,
    label: String,
    selection_required: bool,
}

impl ConnectedButtonGroup {
    pub fn new(label: impl Into<String>, selection: Binding<BTreeSet<usize>>) -> Self {
        Self {
            selection,
            items: Vec::new(),
            identity: crate::accessibility::next_interaction_identity(),
            label: label.into(),
            selection_required: false,
        }
    }

    /// Keep at least one displayed choice selected when the user toggles an item.
    /// Supply an initial selection from the items in this group.
    pub fn selection_required(mut self) -> Self {
        self.selection_required = true;
        self
    }

    pub fn item(mut self, value: usize, label: impl Into<String>, enabled: bool) -> Self {
        self.items.push(Item {
            value,
            label: label.into(),
            enabled,
            interaction: ButtonInteractionState::new(),
        });
        self
    }

    fn button(&self, item: &Item, checked: bool, theme: &Theme) -> Button {
        let tokens = theme.segmented_control;
        let foreground = if !item.enabled {
            tokens.disabled_foreground
        } else if checked {
            tokens.selected_foreground
        } else {
            tokens.foreground
        };
        let symbol = tokens
            .connected
            .map_or(SymbolName::Checkmark, |group| group.selected_symbol);
        Button::with_interaction(item.interaction.clone())
            .size(ButtonSize::Large)
            .style(ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground,
            })
            .shadow(ShadowStyle::None)
            .focus_ring(false)
            .omochi(false)
            .enabled(item.enabled)
            .accessibility_role(AccessibilityRole::Checkbox)
            .accessibility_label(item.label.clone())
            .accessibility_checked(checked)
            .content(
                HStack::new()
                    .alignment(StackAlignment::Center)
                    .distribution(StackDistribution::Center)
                    .gap(StackGap::ExtraSmall)
                    .child(Icon::new(symbol).size(16.0).color(if checked {
                        foreground
                    } else {
                        Color::TRANSPARENT
                    }))
                    .child(
                        Text::label(item.label.clone())
                            .single_line(true)
                            .accessibility_hidden(true)
                            .color(foreground),
                    ),
            )
    }

    fn toggle(&self, value: usize) {
        let mut selected = self.selection.get();
        if selected.contains(&value) {
            if self.selection_required
                && !self.items.iter().any(|item| {
                    item.value != value && selected.contains(&item.value)
                })
            {
                return;
            }
            selected.remove(&value);
        } else {
            selected.insert(value);
        }
        self.selection.set_if_changed(selected);
    }

    fn layout(&self, origin: Point, available: Size, context: &mut MeasureContext<'_>) -> Vec<Rect> {
        let spacing = context
            .theme
            .segmented_control
            .connected
            .map_or(context.theme.spacing.extra_small, |group| group.spacing);
        let mut x = 0.0;
        let mut y = 0.0;
        let mut targets = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let intrinsic = self.button(item, false, context.theme).measure(
                Constraints::loose(Size::new(f32::INFINITY, TARGET)),
                context,
            );
            let width = intrinsic.width.max(TARGET).min(available.width);
            if width <= 0.0 {
                break;
            }
            if x > 0.0 && x + width > available.width {
                x = 0.0;
                y += TARGET;
            }
            if y + TARGET > available.height {
                break;
            }
            targets.push(Rect::new(origin.x + x, origin.y + y, width, TARGET));
            x += width + spacing;
        }
        targets
    }
}

impl View for ConnectedButtonGroup {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let targets = self.layout(
            Point::new(0.0, 0.0),
            Size::new(constraints.maximum.width, f32::INFINITY),
            context,
        );
        let width = targets
            .iter()
            .map(|target| target.origin.x + target.size.width)
            .fold(0.0, f32::max);
        let height = targets.last().map_or(0.0, |target| target.origin.y + TARGET);
        constraints.constrain(Size::new(width, height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let targets = self.layout(
            bounds.origin,
            bounds.size,
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
        );
        let mut group = AccessibilityNode::new(AccessibilityRole::Group, bounds);
        group.label = Some(self.label.clone());
        group.identity = Some(self.identity);
        context.record_accessibility(group);

        let tokens = context.theme.segmented_control;
        let selected = self.selection.get();
        let transition = self.selection.transition().map(|change| {
            let motion = context.theme.motion.selection;
            let sample = Animation::new(change.started_at, motion.duration)
                .easing(motion.easing)
                .sample(Instant::now());
            if let Some(next) = sample.next_redraw_at {
                context.request_redraw_in_at(bounds, next);
            }
            (change.from, sample.progress.clamp(0.0, 1.0))
        });
        for (index, (item, target)) in self.items.iter().zip(&targets).enumerate() {
            let checked = selected.contains(&item.value);
            let pressed = item.enabled && item.interaction.is_pressed();
            let first = index == 0 || targets[index - 1].origin.y != target.origin.y;
            let last = targets
                .get(index + 1)
                .is_none_or(|next| next.origin.y != target.origin.y);
            let face = Rect::new(
                target.origin.x,
                target.origin.y + (TARGET - FACE_HEIGHT) * 0.5,
                target.size.width,
                FACE_HEIGHT,
            );
            let outer = face.size.width.min(face.size.height) * 0.5;
            let radii = if let Some(group) = tokens.connected {
                let inner = if pressed {
                    group.pressed_inner_radius
                } else {
                    group.inner_radius
                };
                let resting = [
                    if first { outer } else { inner },
                    if last { outer } else { inner },
                    if last { outer } else { inner },
                    if first { outer } else { inner },
                ];
                let amount = transition.as_ref().map_or(f32::from(checked), |(previous, progress)| {
                    let from = f32::from(previous.contains(&item.value));
                    from + (f32::from(checked) - from) * progress
                });
                resting.map(|radius| {
                    if pressed { radius } else { radius + (outer - radius) * amount }
                })
            } else {
                [outer; 4]
            };
            let background = if item.enabled {
                let (base, foreground) = if checked {
                    (tokens.indicator_background, tokens.selected_foreground)
                } else {
                    (tokens.background, tokens.foreground)
                };
                let alpha = if pressed {
                    26
                } else if item.interaction.is_hovered() {
                    20
                } else {
                    0
                };
                foreground.with_alpha(alpha).over(base)
            } else {
                context.theme.colors.text_primary.with_alpha(31)
            };
            context.display_list.push(DrawCommand::FillRoundedCornersRect {
                rect: face,
                radii,
                color: background,
            });
            if item.enabled && item.interaction.is_focus_visible() {
                context.display_list.push(DrawCommand::StrokeInsideRoundedCornersRect {
                    rect: face,
                    radii,
                    color: tokens.focus_ring,
                    width: tokens.focus_ring_width,
                });
            }
            self.button(item, checked, context.theme).paint(*target, context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let targets = self.layout(bounds.origin, bounds.size, &mut context.measure_context());
        let selected = self.selection.get();
        let mut result = EventResult::Ignored;
        for (item, target) in self.items.iter().zip(targets) {
            let button = self.button(item, selected.contains(&item.value), context.theme());
            let item_result = button.handle_event(target, event, context);
            if item.interaction.take_clicked() {
                self.toggle(item.value);
            }
            result = result.merge(item_result);
            if item_result.is_consumed() && !event.requires_broadcast() {
                break;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::DisplayList,
        platform::{Key, KeyModifiers, PointerButton},
        state::State,
        typography::TextMeasurer,
    };

    fn filters(selection: &State<BTreeSet<usize>>) -> ConnectedButtonGroup {
        ConnectedButtonGroup::new("Verification", selection.binding())
            .item(0, "Build", true)
            .item(1, "Input", true)
            .item(2, "Manual", false)
    }

    #[test]
    fn wrapped_choices_keep_independent_pointer_and_keyboard_selection() {
        let selection = State::new(BTreeSet::new());
        let group = filters(&selection);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 120.0, TARGET * 3.0);
        let targets = group.layout(bounds.origin, bounds.size, &mut context.measure_context());
        assert_eq!(targets.len(), 3);
        assert!(targets[1].origin.y > targets[0].origin.y);
        assert_eq!(targets[2].size.height, TARGET);

        let click = |target: Rect, context: &mut EventContext<'_>| {
            // The target starts four pixels above the painted face.
            let position = Point::new(target.origin.x + target.size.width * 0.5, target.origin.y + 1.0);
            group.handle_event(bounds, &ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            }, context);
            group.handle_event(bounds, &ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            }, context);
        };
        click(targets[0], &mut context);
        click(targets[2], &mut context);
        assert_eq!(selection.get(), BTreeSet::from([0]));

        group.handle_event(bounds, &ViewEvent::KeyboardFocusRequested {
            bounds: Some(targets[1]),
        }, &mut context);
        group.clone().handle_event(bounds, &ViewEvent::KeyPressed {
            key: Key::Space,
            modifiers: KeyModifiers::default(),
        }, &mut context);
        assert_eq!(selection.get(), BTreeSet::from([0, 1]));
        click(targets[0], &mut context);
        click(targets[1], &mut context);
        assert!(selection.get().is_empty());
    }

    #[test]
    fn required_selection_keeps_the_last_checked_choice() {
        let selection = State::new(BTreeSet::from([0, 99]));
        let group = filters(&selection).selection_required();
        let theme = Theme::MATERIAL_DARK;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 360.0, TARGET);
        let targets = group.layout(bounds.origin, bounds.size, &mut context.measure_context());
        let press = |index: usize, context: &mut EventContext<'_>| {
            group.handle_event(
                bounds,
                &ViewEvent::KeyboardFocusRequested { bounds: Some(targets[index]) },
                context,
            );
            group.handle_event(
                bounds,
                &ViewEvent::KeyPressed { key: Key::Enter, modifiers: KeyModifiers::default() },
                context,
            );
        };
        press(0, &mut context);
        assert_eq!(selection.get(), BTreeSet::from([0, 99]));
        press(1, &mut context);
        assert_eq!(selection.get(), BTreeSet::from([0, 1, 99]));
        press(0, &mut context);
        assert_eq!(selection.get(), BTreeSet::from([1, 99]));
        press(1, &mut context);
        assert_eq!(selection.get(), BTreeSet::from([1, 99]));
    }

    #[test]
    fn material_group_paints_connected_rows_and_exposes_each_checked_state() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let selection = State::new(BTreeSet::from([0]));
            let group = filters(&selection);
            let mut text = TextMeasurer::new();
            let mut measure = MeasureContext {
                theme: &theme, typography: &theme.typography, text_measurer: &mut text,
            };
            let wide = group.layout(
                Point::new(0.0, 0.0), Size::new(600.0, TARGET), &mut measure,
            );
            let width = wide[1].origin.x + wide[1].size.width + 0.1;
            let bounds = Rect::new(0.0, 0.0, width, TARGET * 2.0);
            assert_eq!(
                group.measure(Constraints::loose(bounds.size), &mut measure).height,
                TARGET * 2.0,
            );
            let mut list = DisplayList::new();
            let mut nodes = Vec::new();
            group.paint(bounds, &mut PaintContext::new(
                &mut list, &theme, &theme.typography, &mut text,
            ).with_accessibility_nodes(&mut nodes));
            let faces = list.commands().iter().filter_map(|command| match command {
                DrawCommand::FillRoundedCornersRect { rect, radii, color }
                    if rect.size.height == FACE_HEIGHT => Some((*rect, *radii, *color)),
                _ => None,
            }).collect::<Vec<_>>();
            let connected = theme.segmented_control.connected.unwrap();
            assert_eq!(faces.len(), 3);
            assert_eq!(faces[0].1, [20.0; 4]);
            assert_eq!(faces[0].2, theme.segmented_control.indicator_background);
            assert_eq!(faces[1].1, [connected.inner_radius, 20.0, 20.0, connected.inner_radius]);
            assert_eq!(faces[1].0.origin.x - faces[0].0.size.width, connected.spacing);
            assert_eq!(faces[2].0.origin.y - faces[0].0.origin.y, TARGET);
            assert_eq!(faces[2].1, [20.0; 4]);

            let choices = nodes.iter().filter(|node| node.role == AccessibilityRole::Checkbox)
                .collect::<Vec<_>>();
            assert_eq!(choices.len(), 3);
            assert_eq!(choices[0].checked, Some(true));
            assert_eq!(choices[1].checked, Some(false));
            assert_eq!(choices[2].label.as_deref(), Some("Manual"));
            assert!(!choices[2].enabled);
            assert_ne!(choices[0].identity, choices[1].identity);
        }
    }
}

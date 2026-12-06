//! A single row of actions with coordinated press motion and a native overflow menu.
use std::{cell::RefCell, rc::Rc, time::Instant};

use super::{Button, ButtonSize, IconButtonTone, MenuButton, SymbolName};
use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    animation::Animation,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    theme::Motion,
    view::{Constraints, MeasureContext, PaintContext, View},
};

/// Horizontal actions. Retain and clone the group to preserve an open overflow menu.
#[derive(Clone)]
pub struct ButtonGroup {
    buttons: Vec<Rc<Button>>,
    overflow: MenuButton,
    state: Rc<RefCell<GroupState>>,
}

#[derive(Clone)]
struct Row {
    buttons: Vec<Rect>,
    overflow: Option<Rect>,
}

#[derive(Default)]
struct GroupState {
    painted: Option<(Rect, usize, Row)>,
    motion: Option<WidthMotion>,
}

struct WidthMotion {
    layout: Vec<f32>,
    from: Vec<f32>,
    target: Vec<f32>,
    animation: Animation,
}

impl WidthMotion {
    fn sample(&self, now: Instant) -> (Vec<f32>, Option<Instant>) {
        let frame = self.animation.sample(now);
        let progress = frame.progress.clamp(0.0, 1.0);
        (
            self.from
                .iter()
                .zip(&self.target)
                .map(|(from, to)| from + (to - from) * progress)
                .collect(),
            frame.next_redraw_at,
        )
    }
}

impl ButtonGroup {
    /// `overflow_label` names the menu for screen readers and keyboard users.
    pub fn new(overflow_label: impl Into<String>) -> Self {
        Self {
            buttons: Vec::new(),
            overflow: MenuButton::new(overflow_label, SymbolName::More).size(ButtonSize::Large),
            state: Rc::new(RefCell::new(GroupState::default())),
        }
    }

    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(Rc::new(button));
        self
    }

    fn button_sizes(&self, height: f32, context: &mut MeasureContext<'_>) -> Vec<Size> {
        self.buttons
            .iter()
            .map(|button| {
                button.measure(
                    Constraints::loose(Size::new(f32::INFINITY, height)),
                    context,
                )
            })
            .collect()
    }

    fn overflow_menu(&self, visible: usize, tone: IconButtonTone) -> MenuButton {
        let mut menu = self.overflow.clone().tone(tone);
        for button in &self.buttons[visible..] {
            menu = menu.button_action(Rc::clone(button));
        }
        menu
    }

    fn row(&self, bounds: Rect, context: &mut MeasureContext<'_>) -> Row {
        let gap = context.theme.button_design.standard_group(context.theme).gap;
        let height = bounds.size.height.max(0.0);
        let width = bounds.size.width.max(0.0);
        let sizes = self.button_sizes(height, context);
        let needs_menu = row_width(&sizes, gap) > width;
        let menu = self
            .overflow
            .measure(Constraints::loose(Size::new(width, height)), context);
        let limit = if needs_menu {
            width - menu.width - gap
        } else {
            width
        };
        let mut x = 0.0;
        let mut buttons = Vec::new();
        for size in sizes {
            if x + size.width > limit {
                break;
            }
            buttons.push(Rect::new(
                bounds.origin.x + x,
                bounds.origin.y,
                size.width,
                size.height,
            ));
            x += size.width + gap;
        }
        let overflow = needs_menu.then(|| {
            Rect::new(
                bounds.origin.x + x,
                bounds.origin.y,
                menu.width,
                menu.height,
            )
        });
        Row { buttons, overflow }
    }

    fn animated_widths(
        &self,
        base: Vec<f32>,
        target: Vec<f32>,
        motion: Motion,
        now: Instant,
    ) -> (Vec<f32>, Option<Instant>) {
        let mut state = self.state.borrow_mut();
        if motion.duration.is_zero() {
            state.motion = None;
            return (target, None);
        }
        if let Some(previous) = &state.motion {
            if previous.layout == base && previous.target == target {
                return previous.sample(now);
            }
        }
        let from = state
            .motion
            .as_ref()
            .filter(|previous| previous.layout == base)
            .map_or_else(|| base.clone(), |previous| previous.sample(now).0);
        let transition = WidthMotion {
            layout: base,
            animation: Animation::new(
                now,
                if from == target {
                    Default::default()
                } else {
                    motion.duration
                },
            )
            .easing(motion.easing),
            from,
            target,
        };
        let sample = transition.sample(now);
        state.motion = Some(transition);
        sample
    }
}

fn row_width(sizes: &[Size], gap: f32) -> f32 {
    sizes.iter().map(|size| size.width).sum::<f32>() + gap * sizes.len().saturating_sub(1) as f32
}

fn expand_active(widths: &mut [f32], padding: impl Fn(usize) -> f32, active: usize, ratio: f32) {
    let left = active.checked_sub(1);
    let right = (active + 1 < widths.len()).then_some(active + 1);
    let left_limit = left.map_or(0.0, &padding);
    let right_limit = right.map_or(0.0, &padding);
    let growth = (widths[active] * ratio).min(left_limit + right_limit);
    let left_loss = (growth * 0.5).max(growth - right_limit).min(left_limit);
    if let Some(index) = left {
        widths[index] -= left_loss;
    }
    if let Some(index) = right {
        widths[index] -= growth - left_loss;
    }
    widths[active] += growth;
}

impl View for ButtonGroup {
    fn measure(&self, limits: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let sizes = self.button_sizes(limits.maximum.height, context);
        let gap = context.theme.button_design.standard_group(context.theme).gap;
        let width = row_width(&sizes, gap);
        let mut height = sizes.iter().map(|size| size.height).fold(0.0, f32::max);
        if width > limits.maximum.width {
            let menu = self.overflow.measure(limits, context);
            height = height.max(menu.height);
        }
        limits.constrain(Size::new(width, height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let theme = context.theme;
        let mut row = self.row(
            bounds,
            &mut MeasureContext {
                theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            },
        );
        let tokens = theme.button_design.standard_group(theme);
        let base = row
            .buttons
            .iter()
            .map(|rect| rect.size.width)
            .collect::<Vec<_>>();
        let mut target = base.clone();
        if let Some(active) = self
            .buttons
            .iter()
            .take(target.len())
            .position(|b| b.interaction().is_pressed())
        {
            expand_active(
                &mut target,
                |i| (2.0 * self.buttons[i].compressible_horizontal_padding(theme)).min(base[i]),
                active,
                tokens.pressed_width_growth,
            );
        }
        let (widths, next) =
            self.animated_widths(base.clone(), target, theme.motion.fast, Instant::now());
        if let Some(next) = next {
            context.request_redraw_in_at(bounds, next);
        }
        let mut x = bounds.origin.x;
        context.record_accessibility(AccessibilityNode::new(AccessibilityRole::Group, bounds));
        for (rect, width) in row.buttons.iter_mut().zip(widths) {
            rect.origin.x = x;
            rect.size.width = width;
            x += width + tokens.gap;
        }
        for ((button, rect), base_width) in self.buttons.iter().zip(&row.buttons).zip(base) {
            let padding = button.horizontal_padding(theme) + (rect.size.width - base_width) / 2.0;
            button.paint_with_horizontal_padding(*rect, context, padding.max(0.0));
        }
        if let Some(rect) = row.overflow {
            self.overflow_menu(row.buttons.len(), tokens.overflow_tone)
                .paint(rect, context);
        }
        self.state.borrow_mut().painted = Some((bounds, self.buttons.len(), row));
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let row = self
            .state
            .borrow()
            .painted
            .as_ref()
            .filter(|(last, count, _)| *last == bounds && *count == self.buttons.len())
            .map(|(_, _, row)| row.clone())
            .unwrap_or_else(|| self.row(bounds, &mut context.measure_context()));
        let mut result = EventResult::Ignored;
        for (index, button) in self.buttons.iter().enumerate() {
            if let Some(rect) = row.buttons.get(index) {
                result = result.merge(button.handle_event(*rect, event, context));
            } else {
                button.cancel_tracking();
            }
        }
        if let Some(rect) = row.overflow {
            let theme = context.theme();
            let tokens = theme.button_design.standard_group(theme);
            result = result.merge(
                self.overflow_menu(row.buttons.len(), tokens.overflow_tone)
                    .handle_event(rect, event, context),
            );
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::{DisplayList, DrawCommand},
        geometry::Point,
        platform::{Key, KeyModifiers, PointerButton},
        theme::{ControlVisualState, Theme},
        typography::TextMeasurer,
    };
    use std::cell::Cell;

    #[test]
    fn standard_group_expands_the_pressed_action_and_caps_neighbor_compression() {
        let mut theme = Theme::MATERIAL_DARK;
        theme.motion = theme.motion.reduced();
        let group = ButtonGroup::new("More actions")
            .button(Button::new("Previous page"))
            .button(Button::new("Refresh document"))
            .button(Button::new("Next page"));
        let bounds = Rect::new(0.0, 0.0, 520.0, 48.0);
        let mut text = TextMeasurer::new();
        let mut list = DisplayList::new();
        group.paint(
            bounds,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        let before = group.state.borrow().painted.as_ref().unwrap().2.clone();
        let label_widths = |list: &DisplayList| {
            list.commands()
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::DrawText { command } => Some(command.bounds.size.width),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let before_labels = label_widths(&list);
        let center = before.buttons[1];
        let at = Point::new(
            center.origin.x + center.size.width / 2.0,
            center.size.height / 2.0,
        );
        group.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: at,
                button: PointerButton::Primary,
            },
            &mut EventContext::new(&theme, &theme.typography, &mut text),
        );
        let mut list = DisplayList::new();
        group.paint(
            bounds,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        let after = group.state.borrow().painted.as_ref().unwrap().2.clone();
        assert!((after.buttons[1].size.width / center.size.width - 1.15).abs() < 0.001);
        assert!(after.buttons[0].size.width < before.buttons[0].size.width);
        assert!(after.buttons[2].size.width < before.buttons[2].size.width);
        let after_labels = label_widths(&list);
        assert_eq!(before_labels.len(), 3);
        assert_eq!(after_labels.len(), 3);
        for (before, after) in before_labels.iter().zip(after_labels) {
            assert!((before - after).abs() < 0.001);
        }
        let end = |r: &Rect| r.origin.x + r.size.width;
        assert!(
            (end(before.buttons.last().unwrap()) - end(after.buttons.last().unwrap())).abs()
                < 0.001
        );
        let mut limited = [64.0, 200.0, 64.0];
        expand_active(
            &mut limited,
            |index| if index == 0 { 2.0 } else { 5.0 },
            1,
            0.15,
        );
        assert_eq!(limited, [62.0, 207.0, 59.0]);
    }

    #[test]
    fn standard_group_overflow_preserves_order_and_keyboard_access() {
        let calls = Rc::new(Cell::new(0));
        let called = Rc::clone(&calls);
        let group = ButtonGroup::new("More actions")
            .button(Button::new("Save"))
            .button(Button::new("Unavailable option").enabled(false))
            .button(Button::new("Export document").on_click(move || called.set(called.get() + 1)));
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let first = group.button_sizes(48.0, &mut context.measure_context())[0];
        let menu_size = group.overflow.measure(
            Constraints::loose(Size::new(f32::INFINITY, 48.0)),
            &mut context.measure_context(),
        );
        let bounds = Rect::new(0.0, 0.0, first.width + menu_size.width + 13.0, 48.0);
        let row = group.row(bounds, &mut context.measure_context());
        assert_eq!(row.buttons.len(), 1);
        let overflow = row.overflow.expect("The row has an overflow action");
        assert_eq!(overflow.origin.y, row.buttons[0].origin.y);
        assert_eq!(overflow.origin.x - row.buttons[0].size.width, 12.0);
        group.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(overflow),
            },
            &mut context,
        );
        group.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut context,
        );
        let menu = context
            .take_context_menu_request()
            .expect("Keyboard opens the overflow menu");
        assert_eq!(menu.items.len(), 2);
        assert_eq!(menu.items[0].label, "Unavailable option");
        assert!(!menu.items[0].enabled);
        assert_eq!(menu.items[1].label, "Export document");
        group.handle_event(
            bounds,
            &ViewEvent::ContextMenuResult {
                request_id: menu.request_id,
                command_id: Some(2),
            },
            &mut context,
        );
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn standard_group_paints_the_provider_overflow_background() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let group = ButtonGroup::new("More actions")
                .button(Button::new("A command that will be in the overflow menu"));
            let bounds = Rect::new(0.0, 0.0, 60.0, 48.0);
            let mut text = TextMeasurer::new();
            let mut list = DisplayList::new();
            group.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
            );
            let state = group.state.borrow();
            let row = &state.painted.as_ref().unwrap().2;
            let overflow = row.overflow.expect("A narrow group has an overflow menu");
            assert!(row.buttons.is_empty());
            let expected = theme.button_design.tokens(&theme).accent
                .resolve(ControlVisualState::Rest).background;
            assert!(list.commands().iter().any(|command| matches!(
                command,
                DrawCommand::FillRoundedRect { rect, color, .. }
                    if *rect == overflow && *color == expected
            )));
        }
    }

    #[test]
    fn standard_group_width_motion_reverses_with_constant_total_width() {
        let group = ButtonGroup::new("More actions");
        let base = vec![100.0, 100.0, 100.0];
        let pressed = vec![92.5, 115.0, 92.5];
        let now = Instant::now();
        let motion = Theme::MATERIAL_LIGHT.motion.fast;
        let (first, next) = group.animated_widths(base.clone(), pressed.clone(), motion, now);
        assert_eq!(first, base);
        assert!(next.is_some());
        let middle_time = now + motion.duration / 2;
        let (middle, _) = group.animated_widths(base.clone(), pressed, motion, middle_time);
        assert!(middle[1] > base[1]);
        assert!((middle.iter().sum::<f32>() - 300.0).abs() < 0.001);
        let (reversed, _) = group.animated_widths(base.clone(), base.clone(), motion, middle_time);
        assert_eq!(reversed, middle);
        let (final_widths, next) = group.animated_widths(
            base.clone(),
            base.clone(),
            motion,
            middle_time + motion.duration,
        );
        assert_eq!(final_widths, base);
        assert!(next.is_none());
    }
}

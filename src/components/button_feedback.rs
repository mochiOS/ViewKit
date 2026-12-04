use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
    time::Instant,
};

use crate::{
    animation::SpringAnimation,
    event::{EventContext, ViewEvent},
    geometry::{Point, Rect},
    platform::{Key, PointerButton},
    theme::{ControlAppearance, ShadowStyle},
    view::PaintContext,
};

use super::omochi_shape::{OmochiPreset, OmochiShape};

/// Retained visual feedback. It observes input; activation and focus are owned by Button.
#[derive(Clone, Default)]
pub(super) struct ButtonFeedback(Rc<VisualState>);

#[derive(Default)]
struct VisualState {
    contour: OnceCell<OmochiShape>,
    keyboard_pressure: Cell<bool>,
    radius: Cell<Option<(f32, SpringAnimation)>>,
}

impl ButtonFeedback {
    pub(super) fn reset(&self) {
        self.reset_contour();
        self.0.radius.set(None);
    }

    fn reset_contour(&self) {
        if let Some(contour) = self.0.contour.get().filter(|shape| shape.is_animating()) {
            contour.reset();
        }
        self.0.keyboard_pressure.set(false);
    }

    pub(super) fn animate_radius(
        &self,
        target: f32,
        motion: crate::theme::Motion,
        now: Instant,
    ) -> (f32, Option<Instant>) {
        if motion.duration.is_zero() {
            self.0.radius.set(None);
            return (target, None);
        }
        let spring = match self.0.radius.get() {
            Some((previous, spring)) if previous == target => spring,
            Some((_, spring)) => {
                let current = spring.sample(now);
                SpringAnimation::with_motion(current.value, target, current.velocity, now, motion)
            }
            None => SpringAnimation::with_motion(target, target, 0.0, now, motion),
        };
        self.0.radius.set(Some((target, spring)));
        let frame = spring.sample(now);
        (frame.value, frame.next_redraw_at)
    }

    pub(super) fn paint_contour(
        &self,
        bounds: Rect,
        radius: f32,
        appearance: ControlAppearance,
        stroke_width: f32,
        shadow: ShadowStyle,
        context: &mut PaintContext<'_>,
    ) -> bool {
        let Some(shape) = self.0.contour.get().filter(|shape| shape.is_animating()) else {
            return false;
        };
        shape.paint_styled(
            bounds,
            radius,
            appearance.background,
            appearance.border,
            stroke_width,
            shadow,
            context,
        );
        true
    }

    pub(super) fn observe_input(
        &self,
        deformable: bool,
        focused: bool,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) {
        if !deformable {
            self.reset_contour();
            return;
        }
        let contour = || {
            self.0
                .contour
                .get_or_init(|| OmochiShape::displacement(OmochiPreset::CompactControl))
        };
        let active = || self.0.contour.get().filter(|shape| shape.is_active());
        match event {
            ViewEvent::KeyPressed {
                key: Key::Enter | Key::Space,
                ..
            } if focused && !self.0.keyboard_pressure.get() => {
                contour().begin(Point::new(0.0, 0.0));
                self.0.keyboard_pressure.set(true);
            }
            ViewEvent::KeyReleased {
                key: Key::Enter | Key::Space,
                ..
            } if self.0.keyboard_pressure.replace(false) => {
                if let Some(shape) = self.0.contour.get() {
                    shape.end();
                }
            }
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if bounds.contains(*position) => {
                contour().begin(local_point(bounds, *position));
            }
            ViewEvent::PointerMoved { position } => {
                if let Some(shape) = active() {
                    shape.moved(local_point(bounds, *position));
                }
            }
            ViewEvent::PointerReleased {
                button: PointerButton::Primary,
                ..
            }
            | ViewEvent::PointerLeft
            | ViewEvent::FocusChanged { focused: false } => {
                if let Some(shape) = active() {
                    shape.end();
                }
            }
            _ => {}
        }
        if self.0.contour.get().is_some_and(OmochiShape::is_animating) {
            context.request_redraw_in(bounds.expanded(24.0));
        }
    }
}

fn local_point(bounds: Rect, point: Point) -> Point {
    Point::new(
        point.x - bounds.origin.x - bounds.size.width / 2.0,
        point.y - bounds.origin.y - bounds.size.height / 2.0,
    )
}

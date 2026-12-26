//! スクロール可能な表示領域を定義

use std::cell::RefCell;
use std::rc::Rc;

use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, TouchScrollAxes, ViewEvent, touch_drag_axis};
use crate::geometry::{Point, Rect, Size};
use crate::layout::{IntoStackChild, StackChild};
use crate::platform::{Key, PointerButton, TouchPhase};
use crate::theme::ScrollBarTokens;
use crate::view::{Constraints, MeasureContext, PaintContext, View};

const SCROLLBAR_POINTER_SLOP: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxis {
    Horizontal,

    #[default]
    Vertical,

    Both,
}

impl ScrollAxis {
    fn allows_horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }

    fn allows_vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollBarVisibility {
    Hidden,

    #[default]
    Automatic,

    Always,
}

impl ScrollBarVisibility {
    fn should_show(self, overflowing: bool) -> bool {
        match self {
            Self::Hidden => false,
            Self::Automatic => overflowing,
            Self::Always => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ScrollStateInner {
    // Bounds alone cannot distinguish offscreen controls in adjacent panes.
    child_nodes: (usize, usize),
    painted_offset: Point,
    offset_x: f32,
    offset_y: f32,

    has_cached_layout: bool,
    cached_axis: ScrollAxis,
    cached_viewport_size: Size,
    cached_content_size: Size,

    vertical_drag_offset: Option<f32>,
    touch: Option<ScrollTouch>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScrollTouch {
    id: u64,
    last_position: Point,
    scrolling: bool,
}

#[derive(Clone, Default)]
pub struct ScrollState {
    identity: crate::accessibility::AccessibilityIdentity,
    inner: Rc<RefCell<ScrollStateInner>>,
}

impl ScrollState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn offset(&self) -> Point {
        let inner = self.inner.borrow();

        Point::new(inner.offset_x, inner.offset_y)
    }

    pub fn offset_x(&self) -> f32 {
        self.inner.borrow().offset_x
    }

    pub fn offset_y(&self) -> f32 {
        self.inner.borrow().offset_y
    }

    pub fn set_offset(&self, offset_x: f32, offset_y: f32) {
        let mut inner = self.inner.borrow_mut();

        inner.offset_x = finite_non_negative(offset_x);
        inner.offset_y = finite_non_negative(offset_y);
    }

    pub fn scroll_by(&self, delta_x: f32, delta_y: f32) {
        let mut inner = self.inner.borrow_mut();

        if delta_x.is_finite() {
            inner.offset_x = (inner.offset_x + delta_x).max(0.0);
        }

        if delta_y.is_finite() {
            inner.offset_y = (inner.offset_y + delta_y).max(0.0);
        }
    }

    pub fn reset(&self) {
        self.set_offset(0.0, 0.0);
        self.inner.borrow_mut().touch = None;
    }

    fn remember_layout(&self, axis: ScrollAxis, viewport_size: Size, content_size: Size) {
        let mut inner = self.inner.borrow_mut();

        inner.has_cached_layout = true;
        inner.cached_axis = axis;
        inner.cached_viewport_size = viewport_size;
        inner.cached_content_size = content_size;
    }

    fn cached_content_size(&self, axis: ScrollAxis, viewport_size: Size) -> Option<Size> {
        let inner = self.inner.borrow();

        if !inner.has_cached_layout
            || inner.cached_axis != axis
            || inner.cached_viewport_size != viewport_size
        {
            return None;
        }

        Some(inner.cached_content_size)
    }

    fn clamp_offset(&self, axis: ScrollAxis, viewport_size: Size, content_size: Size) -> Point {
        let max_x = (content_size.width - viewport_size.width).max(0.0);

        let max_y = (content_size.height - viewport_size.height).max(0.0);

        let mut inner = self.inner.borrow_mut();

        match axis {
            ScrollAxis::Horizontal => {
                inner.offset_x = inner.offset_x.clamp(0.0, max_x);

                inner.offset_y = 0.0;
            }

            ScrollAxis::Vertical => {
                inner.offset_x = 0.0;

                inner.offset_y = inner.offset_y.clamp(0.0, max_y);
            }

            ScrollAxis::Both => {
                inner.offset_x = inner.offset_x.clamp(0.0, max_x);

                inner.offset_y = inner.offset_y.clamp(0.0, max_y);
            }
        }

        Point::new(inner.offset_x, inner.offset_y)
    }

    fn vertical_drag_offset(&self) -> Option<f32> {
        self.inner.borrow().vertical_drag_offset
    }

    fn begin_vertical_drag(&self, offset: f32) {
        self.inner.borrow_mut().vertical_drag_offset = Some(finite_non_negative(offset));
    }

    fn end_vertical_drag(&self) -> bool {
        self.inner
            .borrow_mut()
            .vertical_drag_offset
            .take()
            .is_some()
    }

    fn set_vertical_offset(&self, offset: f32) {
        self.inner.borrow_mut().offset_y = finite_non_negative(offset);
    }
}

pub struct Scroll {
    state: ScrollState,
    axis: ScrollAxis,
    scrollbar_visibility: ScrollBarVisibility,
    reserves_vertical_scrollbar_space: bool,
    content: Option<StackChild>,
}

impl Scroll {
    pub fn new(state: ScrollState) -> Self {
        Self {
            state,
            axis: ScrollAxis::Vertical,
            scrollbar_visibility: ScrollBarVisibility::Automatic,
            reserves_vertical_scrollbar_space: false,
            content: None,
        }
    }

    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;

        self
    }

    pub fn scrollbar(mut self, visibility: ScrollBarVisibility) -> Self {
        self.scrollbar_visibility = visibility;

        self
    }

    /// Keeps content clear of the vertical scrollbar, including its pointer target.
    /// An automatic scrollbar keeps its space even when the content fits.
    /// Explicitly hiding scrollbars removes the reserved space.
    pub fn reserve_vertical_scrollbar_space(mut self) -> Self {
        self.reserves_vertical_scrollbar_space = true;
        self
    }

    /// The width excluded from content when vertical scrollbar space is
    /// reserved. Layouts can add this fixed amount when sizing an outer pane.
    pub fn vertical_scrollbar_space(tokens: ScrollBarTokens) -> f32 {
        let thickness = finite_positive(tokens.thickness);
        if thickness == 0.0 {
            return 0.0;
        }
        thickness
            + finite_non_negative(tokens.inset)
            + finite_non_negative(tokens.horizontal_offset)
            + SCROLLBAR_POINTER_SLOP
    }

    pub fn content<C>(mut self, content: C) -> Self
    where
        C: IntoStackChild,
    {
        self.content = Some(content.into_stack_child());

        self
    }

    pub fn state(&self) -> &ScrollState {
        &self.state
    }

    #[must_use]
    pub fn vertical<C>(content: C) -> Self
    where
        C: IntoStackChild,
    {
        Self::new(ScrollState::new())
            .axis(ScrollAxis::Vertical)
            .content(content)
    }

    #[must_use]
    pub fn horizontal<C>(content: C) -> Self
    where
        C: IntoStackChild,
    {
        Self::new(ScrollState::new())
            .axis(ScrollAxis::Horizontal)
            .content(content)
    }

    #[must_use]
    pub fn both<C>(content: C) -> Self
    where
        C: IntoStackChild,
    {
        Self::new(ScrollState::new())
            .axis(ScrollAxis::Both)
            .content(content)
    }

    fn content_viewport(&self, bounds: Rect, tokens: ScrollBarTokens) -> Rect {
        if !self.reserves_vertical_scrollbar_space
            || !self.axis.allows_vertical()
            || self.scrollbar_visibility == ScrollBarVisibility::Hidden
        {
            return bounds;
        }
        let track_and_target = Self::vertical_scrollbar_space(tokens);
        Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            (bounds.size.width - track_and_target).max(0.0),
            bounds.size.height,
        )
    }

    fn content_constraints(&self, viewport_size: Size) -> Constraints {
        let viewport_width = finite_non_negative(viewport_size.width);

        let viewport_height = finite_non_negative(viewport_size.height);

        let minimum_width = if self.axis.allows_horizontal() {
            0.0
        } else {
            viewport_width
        };

        let maximum_width = if self.axis.allows_horizontal() {
            f32::INFINITY
        } else {
            viewport_width
        };

        let minimum_height = if self.axis.allows_vertical() {
            0.0
        } else {
            viewport_height
        };

        let maximum_height = if self.axis.allows_vertical() {
            f32::INFINITY
        } else {
            viewport_height
        };

        Constraints::new(
            Size::new(minimum_width, minimum_height),
            Size::new(maximum_width, maximum_height),
        )
    }

    fn measure_content_size(
        &self,
        content: &StackChild,
        viewport_size: Size,
        context: &mut MeasureContext<'_>,
    ) -> Size {
        let viewport_width = finite_non_negative(viewport_size.width);

        let viewport_height = finite_non_negative(viewport_size.height);

        let measured = content.measure(self.content_constraints(viewport_size), context);

        let measured_width = finite_or(measured.width, viewport_width);

        let measured_height = finite_or(measured.height, viewport_height);

        let width = if self.axis.allows_horizontal() {
            measured_width.max(viewport_width)
        } else {
            viewport_width
        };

        let height = if self.axis.allows_vertical() {
            measured_height.max(viewport_height)
        } else {
            viewport_height
        };

        Size::new(width, height)
    }

    fn content_size_for_event(
        &self,
        content: &StackChild,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> Size {
        if let Some(content_size) = self.state.cached_content_size(self.axis, bounds.size) {
            return content_size;
        }

        let theme = context.theme;
        let typography = context.typography;
        let text_measurer = &mut *context.text_measurer;

        let mut measure_context = MeasureContext {
            theme,
            typography,
            text_measurer,
        };

        let content_size = self.measure_content_size(content, bounds.size, &mut measure_context);

        self.state
            .remember_layout(self.axis, bounds.size, content_size);

        content_size
    }

    fn paint_scrollbars(
        &self,
        bounds: Rect,
        viewport: Rect,
        content_size: Size,
        offset: Point,
        context: &mut PaintContext<'_>,
    ) {
        let horizontal_overflow = content_size.width > viewport.size.width;

        let vertical_overflow = content_size.height > bounds.size.height;

        let show_horizontal = self.axis.allows_horizontal()
            && self.scrollbar_visibility.should_show(horizontal_overflow);

        let show_vertical =
            self.axis.allows_vertical() && self.scrollbar_visibility.should_show(vertical_overflow);

        if !show_horizontal && !show_vertical {
            return;
        }

        let tokens = context.theme.scrollbar;

        if show_vertical {
            paint_vertical_scrollbar(
                bounds,
                content_size,
                offset,
                show_horizontal,
                tokens,
                context,
            );
        }

        if show_horizontal {
            paint_horizontal_scrollbar(
                viewport,
                content_size,
                offset,
                show_vertical && viewport == bounds,
                tokens,
                context,
            );
        }
    }

    fn handle_vertical_scrollbar(
        &self,
        bounds: Rect,
        viewport_width: f32,
        content_size: Size,
        offset: Point,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if !self.axis.allows_vertical() {
            return EventResult::Ignored;
        }

        let horizontal_visible = self.axis.allows_horizontal()
            && self
                .scrollbar_visibility
                .should_show(content_size.width > viewport_width);
        let vertical_visible = self
            .scrollbar_visibility
            .should_show(content_size.height > bounds.size.height);
        if !vertical_visible {
            self.state.end_vertical_drag();
            return EventResult::Ignored;
        }

        let Some(geometry) = vertical_scrollbar_geometry(
            bounds,
            content_size,
            offset,
            horizontal_visible,
            context.theme.scrollbar,
        ) else {
            return EventResult::Ignored;
        };

        match event {
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if geometry
                .track
                .expanded(SCROLLBAR_POINTER_SLOP)
                .contains(*position) =>
            {
                let grab_offset = if geometry.thumb.contains(*position) {
                    position.y - geometry.thumb.origin.y
                } else {
                    geometry.thumb.size.height / 2.0
                };
                self.state.begin_vertical_drag(grab_offset);
                self.update_vertical_drag(position.y, geometry);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerMoved { position } => {
                let Some(grab_offset) = self.state.vertical_drag_offset() else {
                    return EventResult::Ignored;
                };
                self.update_vertical_drag_with_offset(position.y, grab_offset, geometry);
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerReleased {
                button: PointerButton::Primary,
                ..
            } if self.state.end_vertical_drag() => {
                context.request_redraw_in(bounds);
                EventResult::Consumed
            }
            ViewEvent::PointerLeft if self.state.end_vertical_drag() => EventResult::Consumed,
            _ => EventResult::Ignored,
        }
    }

    fn update_vertical_drag(&self, pointer_y: f32, geometry: ScrollbarGeometry) {
        let grab_offset = self
            .state
            .vertical_drag_offset()
            .unwrap_or(geometry.thumb.size.height / 2.0);
        self.update_vertical_drag_with_offset(pointer_y, grab_offset, geometry);
    }

    fn update_vertical_drag_with_offset(
        &self,
        pointer_y: f32,
        grab_offset: f32,
        geometry: ScrollbarGeometry,
    ) {
        let thumb_travel = (geometry.track.size.height - geometry.thumb.size.height).max(0.0);
        if thumb_travel <= 0.0 || geometry.maximum_offset <= 0.0 {
            self.state.set_vertical_offset(0.0);
            return;
        }
        let thumb_y = (pointer_y - grab_offset - geometry.track.origin.y).clamp(0.0, thumb_travel);
        self.state
            .set_vertical_offset(geometry.maximum_offset * thumb_y / thumb_travel);
    }

    fn handle_touch_scroll(
        &self,
        bounds: Rect,
        viewport: Rect,
        content_bounds: Rect,
        content: &StackChild,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let ViewEvent::Touch { id, phase, position } = *event else {
            return EventResult::Ignored;
        };
        let armed = self.state.inner.borrow().touch;
        let own = armed.filter(|touch| touch.id == id);
        if let Some(touch) = own.filter(|touch| touch.scrolling) {
            if phase == TouchPhase::Moved {
                self.apply_touch_scroll(bounds, viewport, content_bounds.size, touch, position, context);
            } else if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                self.state.inner.borrow_mut().touch = None;
            }
            return EventResult::Consumed;
        }

        let child = if event.requires_broadcast() || viewport.contains(position) {
            content.handle_event(content_bounds, event, context)
        } else {
            EventResult::Ignored
        };
        if child.is_consumed() {
            if own.is_some() {
                self.state.inner.borrow_mut().touch = None;
            }
            return child;
        }

        let axes = TouchScrollAxes {
            horizontal: self.axis.allows_horizontal() && content_bounds.size.width > viewport.size.width,
            vertical: self.axis.allows_vertical() && content_bounds.size.height > viewport.size.height,
        };
        match phase {
            TouchPhase::Started if armed.is_none() && viewport.contains(position) && (axes.horizontal || axes.vertical) => {
                self.state.inner.borrow_mut().touch = Some(ScrollTouch {
                    id, last_position: position, scrolling: false,
                });
                context.offer_touch_scroll(axes);
            }
            TouchPhase::Moved => {
                if let Some(touch) = own
                    && let Some(axis) = touch_drag_axis(touch.last_position, position)
                {
                    if !axes.includes(axis) {
                        self.state.inner.borrow_mut().touch = None;
                    } else if self.apply_touch_scroll(bounds, viewport, content_bounds.size, touch, position, context) {
                        content.handle_event(content_bounds, &ViewEvent::Touch {
                            id, phase: TouchPhase::Cancelled, position,
                        }, context);
                        return EventResult::Consumed;
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled if own.is_some() => {
                self.state.inner.borrow_mut().touch = None;
                if phase == TouchPhase::Ended && viewport.contains(position) {
                    context.allow_deferred_touch_tap();
                }
            }
            _ => {}
        }
        child
    }

    fn apply_touch_scroll(
        &self,
        bounds: Rect,
        viewport: Rect,
        content_size: Size,
        touch: ScrollTouch,
        position: Point,
        context: &mut EventContext<'_>,
    ) -> bool {
        let previous = self.state.offset();
        self.state.scroll_by(touch.last_position.x - position.x, touch.last_position.y - position.y);
        let offset = self.state.clamp_offset(self.axis, viewport.size, content_size);
        if touch.scrolling || offset != previous {
            self.state.inner.borrow_mut().touch = Some(ScrollTouch {
                last_position: position, scrolling: true, ..touch
            });
        }
        if offset == previous {
            return false;
        }
        context.request_redraw_in(bounds);
        true
    }

    fn handle_keyboard_scroll(
        &self,
        bounds: Rect,
        viewport_size: Size,
        content_size: Size,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if context.keyboard_target.is_some_and(|point| !bounds.contains(point)) {
            return EventResult::Ignored;
        }
        let line = context.theme.layout.compact_control_height;
        let page_y = viewport_size.height.max(line);
        let previous = self.state.offset();

        match event {
            ViewEvent::KeyPressed {
                key: Key::ArrowUp, ..
            } if self.axis.allows_vertical() => self.state.scroll_by(0.0, -line),
            ViewEvent::KeyPressed {
                key: Key::ArrowDown,
                ..
            } if self.axis.allows_vertical() => self.state.scroll_by(0.0, line),
            ViewEvent::KeyPressed {
                key: Key::ArrowLeft,
                ..
            } if self.axis.allows_horizontal() => self.state.scroll_by(-line, 0.0),
            ViewEvent::KeyPressed {
                key: Key::ArrowRight,
                ..
            } if self.axis.allows_horizontal() => self.state.scroll_by(line, 0.0),
            ViewEvent::KeyPressed {
                key: Key::PageUp, ..
            } if self.axis.allows_vertical() => self.state.scroll_by(0.0, -page_y),
            ViewEvent::KeyPressed {
                key: Key::PageDown, ..
            } if self.axis.allows_vertical() => self.state.scroll_by(0.0, page_y),
            // Desktop backends also send Home/End text-editing events. Only
            // the physical key should scroll, after focused children see it.
            ViewEvent::KeyPressed { key: Key::Home, .. } => self.state.set_offset(0.0, 0.0),
            ViewEvent::KeyPressed { key: Key::End, .. } => self.state.set_offset(
                if self.axis.allows_horizontal() {
                    (content_size.width - viewport_size.width).max(0.0)
                } else {
                    0.0
                },
                if self.axis.allows_vertical() {
                    (content_size.height - viewport_size.height).max(0.0)
                } else {
                    0.0
                },
            ),
            _ => return EventResult::Ignored,
        }

        let current = self
            .state
            .clamp_offset(self.axis, viewport_size, content_size);
        if current == previous {
            return EventResult::Ignored;
        }

        context.request_redraw_in(bounds);
        EventResult::Consumed
    }
}

impl View for Scroll {
    fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
        let width = if constraints.maximum.width.is_finite() {
            constraints.maximum.width
        } else {
            constraints.minimum.width
        };

        let height = if constraints.maximum.height.is_finite() {
            constraints.maximum.height
        } else {
            constraints.minimum.height
        };

        constraints.constrain(Size::new(width.max(0.0), height.max(0.0)))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = crate::accessibility::AccessibilityNode::new(
            crate::accessibility::AccessibilityRole::Group,
            bounds,
        );
        node.identity = Some(self.state.identity);
        context.record_accessibility(node);

        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        let Some(content) = self.content.as_ref() else {
            return;
        };

        let viewport = self.content_viewport(bounds, context.theme.scrollbar);
        let content_size = {
            let mut measure_context = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            };

            self.measure_content_size(content, viewport.size, &mut measure_context)
        };

        self.state
            .remember_layout(self.axis, viewport.size, content_size);

        let offset = self
            .state
            .clamp_offset(self.axis, viewport.size, content_size);

        let content_bounds = Rect::new(
            bounds.origin.x - offset.x,
            bounds.origin.y - offset.y,
            content_size.width,
            content_size.height,
        );

        context
            .display_list
            .push(DrawCommand::PushClip { rect: bounds });

        if viewport != bounds {
            context
                .display_list
                .push(DrawCommand::PushClip { rect: viewport });
        }
        let first = context.accessibility_count();
        content.paint(content_bounds, context);
        {
            let mut state = self.state.inner.borrow_mut();
            state.child_nodes = (first, context.accessibility_count());
            state.painted_offset = offset;
        }
        if viewport != bounds {
            context.display_list.push(DrawCommand::PopClip);
        }

        self.paint_scrollbars(bounds, viewport, content_size, offset, context);

        context.display_list.push(DrawCommand::PopClip);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if let ViewEvent::ReconcileComponents { retained } = event {
            if !retained.contains(&self.state.identity) {
                self.state.end_vertical_drag();
                self.state.inner.borrow_mut().touch = None;
            }
            if let Some(content) = &self.content {
                return content.handle_event(bounds, event, context);
            }
            return EventResult::Ignored;
        }

        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return EventResult::Ignored;
        }

        let Some(content) = self.content.as_ref() else {
            return EventResult::Ignored;
        };

        if matches!(event, ViewEvent::FocusChanged { focused: false }) {
            self.state.inner.borrow_mut().touch = None;
        }
        let viewport = self.content_viewport(bounds, context.theme.scrollbar);
        let content_size = self.content_size_for_event(content, viewport, context);

        let offset = self
            .state
            .clamp_offset(self.axis, viewport.size, content_size);

        let scrollbar_result = self.handle_vertical_scrollbar(
            bounds,
            viewport.size.width,
            content_size,
            offset,
            event,
            context,
        );
        if scrollbar_result.is_consumed() {
            return scrollbar_result;
        }

        let content_bounds = Rect::new(
            bounds.origin.x - offset.x,
            bounds.origin.y - offset.y,
            content_size.width,
            content_size.height,
        );

        if matches!(event, ViewEvent::Touch { .. }) {
            return self.handle_touch_scroll(bounds, viewport, content_bounds, content, event, context);
        }
        if let ViewEvent::PointerMoved { position } = event
            && !viewport.contains(*position)
        {
            return content.handle_event(content_bounds, &ViewEvent::PointerLeft, context);
        }

        if !event.requires_broadcast() && !event.is_inside(bounds) {
            return EventResult::Ignored;
        }

        let child_result = if event.requires_broadcast() || event.is_inside(viewport) {
            content.handle_event(content_bounds, event, context)
        } else {
            EventResult::Ignored
        };

        if matches!(event, ViewEvent::KeyboardFocusRequested { .. })
            && let Some((index, mut target)) = context.tab_target
        {
            let (first, end) = self.state.inner.borrow().child_nodes;
            if (first..end).contains(&index) {
                // Focus geometry comes from the last paint. Multiple keys can
                // arrive before the next frame, so always work from that offset.
                let painted = self.state.inner.borrow().painted_offset;
                let margin = context.theme.spacing.large;
                let dx = reveal_delta(
                    viewport.origin.x, viewport.size.width, target.origin.x, target.size.width, margin,
                );
                let dy = reveal_delta(
                    viewport.origin.y, viewport.size.height, target.origin.y, target.size.height, margin,
                );
                self.state.set_offset(painted.x + dx, painted.y + dy);
                let next = self.state.clamp_offset(self.axis, viewport.size, content_size);
                // Propagate the corrected target to any enclosing scroll view.
                target.origin.x += painted.x - next.x;
                target.origin.y += painted.y - next.y;
                context.tab_target = Some((index, target));
                if next != offset {
                    context.request_redraw();
                }
            }
        }

        if child_result.is_consumed() {
            return child_result;
        }

        let keyboard_result =
            self.handle_keyboard_scroll(bounds, viewport.size, content_size, event, context);
        if keyboard_result.is_consumed() {
            return keyboard_result;
        }

        let ViewEvent::Scroll {
            position,
            delta_x,
            delta_y,
        } = event
        else {
            return child_result;
        };

        if !bounds.contains(*position) {
            return EventResult::Ignored;
        }

        let previous_offset = self.state.offset();

        match self.axis {
            ScrollAxis::Horizontal => {
                self.state.scroll_by(*delta_x, 0.0);
            }

            ScrollAxis::Vertical => {
                self.state.scroll_by(0.0, *delta_y);
            }

            ScrollAxis::Both => {
                self.state.scroll_by(*delta_x, *delta_y);
            }
        }

        let current_offset = self
            .state
            .clamp_offset(self.axis, viewport.size, content_size);

        if current_offset == previous_offset {
            return EventResult::Ignored;
        }

        /*
         * スクロールするとviewport内のすべての内容が
         * 移動するため、Scroll全体をdirty領域にします。
         */
        context.request_redraw_in(bounds);

        EventResult::Consumed
    }
}

#[derive(Clone, Copy)]
struct ScrollbarGeometry {
    track: Rect,
    thumb: Rect,
    maximum_offset: f32,
}

fn vertical_scrollbar_geometry(
    bounds: Rect,
    content_size: Size,
    offset: Point,
    horizontal_visible: bool,
    tokens: ScrollBarTokens,
) -> Option<ScrollbarGeometry> {
    let thickness = finite_positive(tokens.thickness);
    let inset = finite_non_negative(tokens.inset);
    if thickness <= 0.0 {
        return None;
    }
    let reserved_bottom = if horizontal_visible {
        thickness + inset
    } else {
        0.0
    };
    let length_inset = finite_non_negative(tokens.length_inset);
    let track_length =
        (bounds.size.height - inset * 2.0 - length_inset * 2.0 - reserved_bottom).max(0.0);
    if track_length <= 0.0 {
        return None;
    }
    let track_x =
        bounds.origin.x + bounds.size.width - inset - thickness - tokens.horizontal_offset;
    let track_y = bounds.origin.y + inset + length_inset;
    let track = Rect::new(track_x, track_y, thickness, track_length);
    let thumb_length = calculate_thumb_length(
        track_length,
        bounds.size.height,
        content_size.height,
        tokens.minimum_thumb_length,
    );
    let maximum_offset = (content_size.height - bounds.size.height).max(0.0);
    let progress = calculate_progress(offset.y, maximum_offset);
    let thumb_travel = (track_length - thumb_length).max(0.0);
    let thumb = Rect::new(
        track_x,
        track_y + thumb_travel * progress,
        thickness,
        thumb_length,
    );
    Some(ScrollbarGeometry {
        track,
        thumb,
        maximum_offset,
    })
}

fn paint_vertical_scrollbar(
    bounds: Rect,
    content_size: Size,
    offset: Point,
    horizontal_visible: bool,
    tokens: ScrollBarTokens,
    context: &mut PaintContext<'_>,
) {
    let Some(geometry) =
        vertical_scrollbar_geometry(bounds, content_size, offset, horizontal_visible, tokens)
    else {
        return;
    };

    context.display_list.push(DrawCommand::FillRoundedRect {
        rect: geometry.track,
        radius: geometry.track.size.width / 2.0,
        color: tokens.track_color,
    });

    context.display_list.push(DrawCommand::FillRoundedRect {
        rect: geometry.thumb,
        radius: geometry.thumb.size.width / 2.0,
        color: tokens.thumb_color,
    });
}

fn paint_horizontal_scrollbar(
    bounds: Rect,
    content_size: Size,
    offset: Point,
    vertical_visible: bool,
    tokens: ScrollBarTokens,
    context: &mut PaintContext<'_>,
) {
    let thickness = finite_positive(tokens.thickness);

    let inset = finite_non_negative(tokens.inset);

    if thickness <= 0.0 {
        return;
    }

    let reserved_right = if vertical_visible {
        thickness + inset
    } else {
        0.0
    };

    let track_length = (bounds.size.width - inset * 2.0 - reserved_right).max(0.0);

    if track_length <= 0.0 {
        return;
    }

    let track_x = bounds.origin.x + inset;

    let track_y = bounds.origin.y + bounds.size.height - inset - thickness;

    let track_rect = Rect::new(track_x, track_y, track_length, thickness);

    context.display_list.push(DrawCommand::FillRoundedRect {
        rect: track_rect,
        radius: thickness / 2.0,
        color: tokens.track_color,
    });

    let thumb_length = calculate_thumb_length(
        track_length,
        bounds.size.width,
        content_size.width,
        tokens.minimum_thumb_length,
    );

    let maximum_offset = (content_size.width - bounds.size.width).max(0.0);

    let progress = calculate_progress(offset.x, maximum_offset);

    let thumb_travel = (track_length - thumb_length).max(0.0);

    let thumb_x = track_x + thumb_travel * progress;

    context.display_list.push(DrawCommand::FillRoundedRect {
        rect: Rect::new(thumb_x, track_y, thumb_length, thickness),
        radius: thickness / 2.0,
        color: tokens.thumb_color,
    });
}

fn calculate_thumb_length(
    track_length: f32,
    viewport_length: f32,
    content_length: f32,
    minimum_thumb_length: f32,
) -> f32 {
    if track_length <= 0.0 {
        return 0.0;
    }

    if content_length <= 0.0 || content_length <= viewport_length {
        return track_length;
    }

    let minimum_thumb_length = finite_non_negative(minimum_thumb_length).min(track_length);

    let natural_length = track_length * viewport_length / content_length;

    natural_length.clamp(minimum_thumb_length, track_length)
}

fn calculate_progress(offset: f32, maximum_offset: f32) -> f32 {
    if maximum_offset <= 0.0 {
        return 0.0;
    }

    (offset / maximum_offset).clamp(0.0, 1.0)
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        fallback.max(0.0)
    }
}

fn reveal_delta(start: f32, size: f32, origin: f32, extent: f32, margin: f32) -> f32 {
    let inset = margin.min(((size - extent) / 2.0).max(0.0));
    let leading = origin - start - inset;
    let trailing = origin + extent + inset - start - size;
    if leading < 0.0 && trailing > 0.0 {
        0.0
    } else if leading < 0.0 || extent >= size {
        leading
    } else {
        trailing.max(0.0)
    }
}

fn finite_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn finite_positive(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Button;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    struct FixedContent;

    impl View for FixedContent {
        fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(200.0, 300.0))
        }

        fn paint(&self, _bounds: Rect, _context: &mut PaintContext<'_>) {}
    }

    struct TouchScrollContent<T>(T);

    impl<T: View> View for TouchScrollContent<T> {
        fn measure(&self, constraints: Constraints, _: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(200.0, 300.0))
        }

        fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
            self.0.paint(Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, 112.0), context);
        }

        fn handle_event(&self, bounds: Rect, event: &ViewEvent, context: &mut EventContext<'_>) -> EventResult {
            let area = Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, 112.0);
            if event.requires_broadcast() || event.is_inside(area) {
                self.0.handle_event(area, event, context)
            } else {
                EventResult::Ignored
            }
        }
    }

    #[test]
    fn touch_swipes_scroll_without_activating_a_button_and_short_taps_still_click() {
        use crate::{event::EventDispatcher, platform::{PlatformEvent, TouchPhase}};
        use std::cell::Cell;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let clicks = Rc::new(Cell::new(0));
            let counter = clicks.clone();
            let scroll = Scroll::vertical(TouchScrollContent(Button::new("Open").on_click(move || {
                counter.set(counter.get() + 1);
            })));
            let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
            let mut text = TextMeasurer::new();
            let mut dispatcher = EventDispatcher::new();
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            let mut touch = |id, phase, x, y| {
                dispatcher.dispatch(&scroll, bounds, &PlatformEvent::Touch { id, phase, x, y }, &mut context)
            };

            touch(1, TouchPhase::Started, 70.0, 75.0);
            touch(1, TouchPhase::Moved, 69.0, 73.0);
            touch(1, TouchPhase::Ended, 69.0, 73.0);
            assert_eq!(clicks.get(), 1);
            assert_eq!(scroll.state().offset_y(), 0.0);

            touch(2, TouchPhase::Started, 70.0, 80.0);
            touch(2, TouchPhase::Moved, 70.0, 24.0);
            assert_eq!(scroll.state().offset_y(), 56.0, "a vertical finger swipe must move overflowing content");
            touch(3, TouchPhase::Started, 69.0, 92.0);
            touch(3, TouchPhase::Moved, 69.0, 16.0);
            touch(3, TouchPhase::Ended, 69.0, 16.0);
            assert_eq!(scroll.state().offset_y(), 56.0);
            touch(2, TouchPhase::Cancelled, 70.0, -10.0);
            assert_eq!(clicks.get(), 1);

            touch(4, TouchPhase::Started, 77.0, 35.0);
            touch(4, TouchPhase::Moved, 112.0, 35.0);
            touch(4, TouchPhase::Ended, 112.0, 35.0);
            assert_eq!(clicks.get(), 1, "a sideways swipe over a button must not become a tap");
            touch(5, TouchPhase::Started, 77.0, 35.0);
            touch(5, TouchPhase::Ended, 77.0, 35.0);
            assert_eq!(clicks.get(), 2);

            scroll.state().reset();
            touch(6, TouchPhase::Started, 70.0, 35.0);
            touch(6, TouchPhase::Moved, 70.0, 77.0);
            touch(6, TouchPhase::Moved, 70.0, 35.0);
            touch(6, TouchPhase::Ended, 70.0, 35.0);
            assert_eq!(scroll.state().offset_y(), 0.0);
            assert_eq!(clicks.get(), 2, "a drag that returns to its starting point must not become a tap");
        }
    }

    #[test]
    fn vertical_touch_scroll_defers_slider_input_but_preserves_horizontal_slider_drag() {
        use crate::{
            components::Slider, draw_command::DisplayList, event::EventDispatcher,
            platform::{PlatformEvent, TouchPhase}, state::State,
        };

        let value = State::new(0.25);
        let scroll = Scroll::vertical(TouchScrollContent(Slider::new(value.binding()).range(0.0..=1.0)));
        let theme = Theme::MATERIAL_LIGHT;
        let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
        let mut text = TextMeasurer::new();
        let mut dispatcher = EventDispatcher::new();
        let mut nodes = Vec::new();
        scroll.paint(bounds, &mut PaintContext::new(&mut DisplayList::new(), &theme, &theme.typography, &mut text)
            .with_accessibility_nodes(&mut nodes));
        dispatcher.set_accessibility_nodes(&nodes);
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let mut touch = |id, phase, x, y| {
            dispatcher.dispatch(&scroll, bounds, &PlatformEvent::Touch { id, phase, x, y }, &mut context)
        };
        touch(1, TouchPhase::Started, 60.0, 56.0);
        touch(1, TouchPhase::Moved, 60.0, 20.0);
        touch(1, TouchPhase::Ended, 60.0, 20.0);
        assert_eq!(scroll.state().offset_y(), 36.0);
        assert_eq!(value.get(), 0.25);
        scroll.state().reset();
        touch(2, TouchPhase::Started, 60.0, 56.0);
        touch(2, TouchPhase::Moved, 140.0, 56.0);
        touch(2, TouchPhase::Ended, 140.0, 56.0);
        assert_eq!(scroll.state().offset_y(), 0.0);
        assert!(value.get() > 0.5, "the horizontal slider drag must still reach the slider");
    }

    #[test]
    fn vertical_scroll_preserves_content_taller_than_viewport() {
        let scroll = Scroll::vertical(FixedContent);
        let Some(content) = scroll.content.as_ref() else {
            panic!("scroll content is missing");
        };
        let mut text_measurer = TextMeasurer::new();
        let mut context = MeasureContext {
            theme: &Theme::DEFAULT,
            typography: &Typography::DEFAULT,
            text_measurer: &mut text_measurer,
        };

        assert_eq!(
            scroll.measure_content_size(content, Size::new(200.0, 100.0), &mut context),
            Size::new(200.0, 300.0)
        );
    }

    #[test]
    fn vertical_thumb_reaches_both_ends_of_track() {
        let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
        let content = Size::new(200.0, 300.0);
        let tokens = Theme::DEFAULT.scrollbar;
        let Some(start) =
            vertical_scrollbar_geometry(bounds, content, Point::new(0.0, 0.0), false, tokens)
        else {
            panic!("vertical scrollbar geometry is missing");
        };
        let Some(end) =
            vertical_scrollbar_geometry(bounds, content, Point::new(0.0, 200.0), false, tokens)
        else {
            panic!("vertical scrollbar geometry is missing");
        };

        assert_eq!(start.maximum_offset, 200.0);
        assert_eq!(start.thumb.origin.y, start.track.origin.y);
        assert_eq!(
            end.thumb.origin.y + end.thumb.size.height,
            end.track.origin.y + end.track.size.height
        );
    }

    #[test]
    fn vertical_drag_lifecycle_is_explicit() {
        let state = ScrollState::new();
        assert_eq!(state.vertical_drag_offset(), None);
        state.begin_vertical_drag(7.0);
        assert_eq!(state.vertical_drag_offset(), Some(7.0));
        assert!(state.end_vertical_drag());
        assert!(!state.end_vertical_drag());
    }

    #[derive(Default)]
    struct Record(Rc<RefCell<Vec<(Rect, bool)>>>);

    impl View for Record {
        fn measure(&self, constraints: Constraints, _cx: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(260.0, 340.0))
        }

        fn paint(&self, bounds: Rect, _cx: &mut PaintContext<'_>) {
            self.0.borrow_mut().push((bounds, false));
        }

        fn handle_event(
            &self,
            bounds: Rect,
            event: &ViewEvent,
            _cx: &mut EventContext<'_>,
        ) -> EventResult {
            if matches!(event, ViewEvent::PointerPressed { .. }) {
                self.0.borrow_mut().push((bounds, true));
                return EventResult::Consumed;
            }
            EventResult::Ignored
        }
    }

    #[test]
    fn stable_gutter_keeps_content_and_scrollbar_targets_apart() {
        use crate::draw_command::DisplayList;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let state = ScrollState::new();
            let content = Record::default();
            let observed = content.0.clone();
            let scroll = Scroll::new(state.clone())
                .reserve_vertical_scrollbar_space()
                .content(content);
            let bounds = Rect::new(8., 12., 200., 110.);
            let viewport = scroll.content_viewport(bounds, theme.scrollbar);
            assert!(viewport.size.width < bounds.size.width);
            let wider = Rect::new(8., 12., bounds.size.width, 420.);
            assert_eq!(
                scroll.content_viewport(wider, theme.scrollbar).size.width,
                viewport.size.width
            );
            let geometry = vertical_scrollbar_geometry(
                bounds,
                Size::new(viewport.size.width, 340.),
                Point::new(0., 0.),
                false,
                theme.scrollbar,
            )
            .unwrap();
            assert!(
                viewport.origin.x + viewport.size.width
                    <= geometry.track.origin.x - SCROLLBAR_POINTER_SLOP
            );

            let mut fonts = TextMeasurer::new();
            let mut list = DisplayList::new();
            scroll.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut fonts),
            );
            assert!(
                list.commands().iter().any(
                    |draw| matches!(draw, DrawCommand::PushClip { rect } if *rect == viewport)
                )
            );
            let event = |position| ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            };
            let mut cx = EventContext::new(&theme, &theme.typography, &mut fonts);
            let content_point = Point::new(viewport.origin.x + viewport.size.width - 2., 30.);
            assert!(
                scroll
                    .handle_event(bounds, &event(content_point), &mut cx)
                    .is_consumed()
            );
            let width_before_wheel = observed.borrow()[0].0.size.width;
            assert_eq!(observed.borrow()[1], (observed.borrow()[0].0, true));

            let gutter = Point::new(bounds.origin.x + bounds.size.width - 1., 30.);
            assert!(
                !scroll
                    .handle_event(bounds, &event(gutter), &mut cx)
                    .is_consumed()
            );
            assert!(
                scroll
                    .handle_event(
                        bounds,
                        &ViewEvent::Scroll {
                            position: gutter,
                            delta_x: 0.,
                            delta_y: 20.
                        },
                        &mut cx
                    )
                    .is_consumed()
            );
            assert_eq!(state.offset_y(), 20.);
            assert_eq!(width_before_wheel, viewport.size.width);
            assert!(
                scroll
                    .handle_event(
                        bounds,
                        &event(Point::new(
                            geometry.track.origin.x + 1.,
                            geometry.track.origin.y + 5.
                        )),
                        &mut cx
                    )
                    .is_consumed()
            );
            scroll.handle_event(
                bounds,
                &ViewEvent::PointerMoved {
                    position: Point::new(geometry.track.origin.x, 200.),
                },
                &mut cx,
            );
            assert_eq!(state.offset_y(), geometry.maximum_offset);
            assert_eq!(observed.borrow().len(), 2);
        }
    }

    #[test]
    fn two_axis_scroll_uses_the_narrower_viewport_and_hidden_bars_reclaim_it() {
        let theme = Theme::MATERIAL_LIGHT;
        let bounds = Rect::new(8., 12., 200., 110.);
        let state = ScrollState::new();
        let scroll = Scroll::new(state.clone())
            .axis(ScrollAxis::Both)
            .reserve_vertical_scrollbar_space()
            .content(Record::default());
        let viewport = scroll.content_viewport(bounds, theme.scrollbar);
        let mut fonts = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut fonts);
        assert!(
            scroll
                .handle_event(
                    bounds, &ViewEvent::KeyPressed { key: Key::End, modifiers: Default::default() },
                    &mut cx,
                )
                .is_consumed()
        );
        assert_eq!(state.offset_x(), 260. - viewport.size.width);
        assert_eq!(state.offset_y(), 340. - bounds.size.height);
        assert_eq!(
            scroll
                .scrollbar(ScrollBarVisibility::Hidden)
                .content_viewport(bounds, theme.scrollbar),
            bounds
        );
        assert_eq!(
            Scroll::horizontal(Record::default())
                .reserve_vertical_scrollbar_space()
                .content_viewport(bounds, theme.scrollbar),
            bounds
        );
    }

    #[test]
    fn search_navigation_does_not_move_either_pane() {
        use crate::components::{HStack, TextField, VStack};
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;
        use crate::state::State;

        let left = ScrollState::new();
        let right = ScrollState::new();
        let search = State::new(String::from("abc"));
        let view = HStack::new()
            .child(Scroll::new(left.clone()).content(VStack::new()
                .child(TextField::new(search.binding())).child(FixedContent)))
            .child(Scroll::new(right.clone()).content(VStack::new()
                .child(Button::new("Details")).child(FixedContent)));
        let bounds = Rect::new(0., 0., 560., 140.);
        let theme = Theme::DEFAULT;
        let mut text = TextMeasurer::new();
        let mut list = crate::draw_command::DisplayList::new();
        let mut nodes = Vec::new();
        view.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
            .with_viewport_bounds(bounds)
            .with_accessibility_nodes(&mut nodes));
        let mut events = EventDispatcher::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        events.dispatch(&view, bounds, &PlatformEvent::Focused(true), &mut cx);
        events.set_accessibility_nodes(&nodes);
        let mut send = |event| events.dispatch(&view, bounds, &event, &mut cx);
        let press = |key| PlatformEvent::KeyPressed { key, modifiers: Default::default() };
        send(press(Key::Tab));
        send(PlatformEvent::Home);
        send(press(Key::End));
        send(PlatformEvent::End);
        send(PlatformEvent::TextInput { text: "d".into() });
        assert_eq!(search.get(), "abcd");
        assert_eq!((left.offset_y(), right.offset_y()), (0., 0.));
        send(press(Key::Tab));
        send(press(Key::PageDown));
        assert_eq!(left.offset_y(), 0.);
        assert!(right.offset_y() > 0.);
    }

    #[test]
    fn tab_reveals_only_the_scroll_view_containing_the_target() {
        use crate::components::{HStack, VStack};
        use crate::event::EventDispatcher;
        use crate::platform::{KeyModifiers, PlatformEvent};

        let left = ScrollState::new();
        let right = ScrollState::new();
        let column = |state| Scroll::new(state).content(
            VStack::new().child(Button::new("Top"))
                .child(FixedContent)
                .child(Button::new("Bottom")),
        );
        let view = HStack::new().child(column(left.clone())).child(column(right.clone()));
        let bounds = Rect::new(0., 0., 560., 140.);
        let theme = Theme::DEFAULT;
        let mut text = TextMeasurer::new();
        let mut events = EventDispatcher::new();
        events.dispatch(&view, bounds, &PlatformEvent::Focused(true),
            &mut EventContext::new(&theme, &theme.typography, &mut text));
        let mut tab = |modifiers, repaint| {
            if repaint {
                let mut list = crate::draw_command::DisplayList::new();
                let mut nodes = Vec::new();
                view.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_viewport_bounds(bounds)
                    .with_accessibility_nodes(&mut nodes));
                events.set_accessibility_nodes(&nodes);
            }
            let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
            events.dispatch(&view, bounds, &PlatformEvent::KeyPressed { key: Key::Tab, modifiers }, &mut cx);
            events.dispatch(&view, bounds, &PlatformEvent::KeyReleased { key: Key::Tab, modifiers }, &mut cx);
        };
        tab(KeyModifiers::default(), true);
        assert_eq!(left.offset_y(), 0.);
        tab(KeyModifiers::default(), true);
        assert!(left.offset_y() > 160., "bottom button is outside the viewport");
        assert_eq!(right.offset_y(), 0.);
        // A second key can arrive before the compositor paints the new offset.
        tab(KeyModifiers::from_bits(KeyModifiers::SHIFT), false);
        assert_eq!(left.offset_y(), 0.);
        tab(KeyModifiers::default(), true);
        assert!(left.offset_y() > 160.);
        tab(KeyModifiers::from_bits(KeyModifiers::SHIFT), true);
        assert_eq!(left.offset_y(), 0.);
    }

    #[test]
    fn segmented_selection_keeps_the_picker_visible_after_the_native_end_key() {
        use crate::components::{SegmentedControl, VStack};
        use crate::event::EventDispatcher;
        use crate::platform::PlatformEvent;
        use crate::state::State;

        let selection = State::new(0);
        let offset = ScrollState::new();
        let scroll = Scroll::new(offset.clone()).content(
            VStack::new()
                .child(SegmentedControl::new(selection.binding())
                    .item(0, "US")
                    .item(1, "JIS")
                    .item(2, "Kana"))
                .child(FixedContent),
        );
        let bounds = Rect::new(0., 0., 360., 160.);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = crate::draw_command::DisplayList::new();
        let mut nodes = Vec::new();
        let mut dispatcher = EventDispatcher::new();
        let key = |key| PlatformEvent::KeyPressed { key, modifiers: Default::default() };

        scroll.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
            .with_viewport_bounds(bounds)
            .with_accessibility_nodes(&mut nodes));
        let mut events = EventContext::new(&theme, &theme.typography, &mut text);
        dispatcher.dispatch(&scroll, bounds, &PlatformEvent::Focused(true), &mut events);
        dispatcher.set_accessibility_nodes(&nodes);
        dispatcher.dispatch(&scroll, bounds, &key(Key::Tab), &mut events);

        for (physical, editing, expected) in [
            (Key::End, PlatformEvent::End, 2),
            (Key::ArrowLeft, PlatformEvent::ArrowLeft, 1),
            (Key::Home, PlatformEvent::Home, 0),
        ] {
            assert!(dispatcher.dispatch(&scroll, bounds, &key(physical), &mut events).is_consumed());
            assert_eq!(selection.get(), expected);
            dispatcher.dispatch(&scroll, bounds, &editing, &mut events);
            assert_eq!(offset.offset_y(), 0., "the editing event must not scroll the picker away");
        }
    }

    #[test]
    fn positive_scroll_delta_moves_content_forward() {
        let state = ScrollState::new();

        state.scroll_by(0.0, 24.0);

        assert_eq!(state.offset_y(), 24.0);
    }
}

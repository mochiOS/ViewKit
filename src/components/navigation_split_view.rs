use std::{cell::Cell, rc::Rc};

use crate::accessibility::{AccessibilityIdentity, AccessibilityNode, AccessibilityRole};
use crate::draw_command::DrawCommand;
use crate::edge_insets::EdgeInsets;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Point, Rect, Size};
use crate::platform::{CursorIcon, Key, PointerButton, TouchPhase};
use crate::state::State;
use crate::theme::Theme;
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{Rectangle, RectangleColor, Surface};

pub struct NavigationSplitView<Sidebar, Detail> {
    sidebar: Sidebar,
    detail: Detail,
    sidebar_width: SidebarWidth,
    minimum_detail_width: f32,
    sidebar_insets: Option<EdgeInsets>,
    shows_divider: bool,
    detail_owns_surface: bool,
    sidebar_placement: SidebarPlacement,
    resize: Option<(SidebarResizeState, String)>,
}

/// Retained width preference and focus for an interactive split separator.
#[derive(Clone)]
pub struct SidebarResizeState {
    width: State<Option<f32>>,
    interaction: Rc<ResizeInteraction>,
}

#[derive(Default)]
struct ResizeInteraction {
    identity: AccessibilityIdentity,
    focused: Cell<bool>,
    hovered: Cell<bool>,
    drag: Cell<Option<ResizeDrag>>,
    restore_width: Cell<Option<f32>>,
}

#[derive(Clone, Copy)]
struct ResizeDrag {
    touch: Option<u64>,
    origin_x: f32,
    width: f32,
    prior_preference: Option<f32>,
}

impl SidebarResizeState {
    pub fn new(preferred_width: Option<f32>) -> Self {
        Self {
            width: State::new(
                preferred_width
                    .filter(|width| width.is_finite())
                    .map(sanitize),
            ),
            interaction: Rc::default(),
        }
    }

    pub fn preferred_width(&self) -> Option<f32> {
        self.width.get()
    }
}

impl Default for SidebarResizeState {
    fn default() -> Self {
        Self::new(None)
    }
}

/// The edge used for a split view's sidebar or inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarPlacement {
    /// Places navigation at the left edge, preserving the default layout.
    #[default]
    Leading,
    /// Places an inspector or action-linked sidebar at the right edge.
    Trailing,
}

/// Width policy for the leading region of a [`NavigationSplitView`].
///
/// `Flexible` is the default. It preserves the theme's preferred sidebar
/// width when space permits, but yields space to the detail region as the
/// window becomes narrower. Applications which truly require a fixed-width
/// inspector can opt into `Fixed` explicitly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SidebarWidth {
    Flexible {
        minimum: f32,
        ideal: Option<f32>,
        maximum: f32,
    },
    Fixed(f32),
}

impl Default for SidebarWidth {
    fn default() -> Self {
        Self::Flexible {
            minimum: 160.0,
            ideal: None,
            maximum: 320.0,
        }
    }
}

impl<Sidebar, Detail> NavigationSplitView<Sidebar, Detail> {
    pub fn new(sidebar: Sidebar, detail: Detail) -> Self {
        Self {
            sidebar,
            detail,
            sidebar_width: SidebarWidth::default(),
            minimum_detail_width: 320.0,
            sidebar_insets: None,
            shows_divider: true,
            detail_owns_surface: false,
            sidebar_placement: SidebarPlacement::Leading,
            resize: None,
        }
    }

    /// Selects the sidebar edge. Painting, clipping, sizing and input routing
    /// use the same regions; widths and insets keep their configured values.
    pub fn sidebar_placement(mut self, placement: SidebarPlacement) -> Self {
        self.sidebar_placement = placement;
        self
    }

    /// Applies an explicit leading-region sizing policy.
    ///
    /// This is the general entry point for reusable components which expose
    /// their own layout configuration. The convenience methods below cover
    /// the common fixed and three-value flexible cases.
    pub fn sidebar_width(mut self, width: SidebarWidth) -> Self {
        self.sidebar_width = width.sanitized();
        self
    }

    /// Uses a fixed leading-region width. Prefer [`Self::flexible_sidebar`]
    /// for resizable application windows.
    pub fn fixed_sidebar(self, width: f32) -> Self {
        self.sidebar_width(SidebarWidth::Fixed(width))
    }

    /// Use the active navigation scale for the sidebar and reserve room for detail.
    pub fn adaptive_sidebar(self, theme: &Theme) -> Self {
        let ideal = theme.layout.navigation_sidebar_width;
        self.flexible_sidebar(
            (ideal - theme.spacing.extra_large).max(0.0),
            ideal,
            theme.layout.form_control_width.max(ideal),
        )
    }

    /// Constrains the leading region while allowing it to adapt to the
    /// available window width.
    pub fn flexible_sidebar(self, minimum: f32, ideal: f32, maximum: f32) -> Self {
        self.sidebar_width(SidebarWidth::Flexible {
            minimum,
            ideal: Some(ideal),
            maximum,
        })
    }

    /// Makes a flexible sidebar adjustable with the mouse, touch, and keyboard.
    /// Retain `state` when rebuilding the view. The name describes the pane being resized.
    pub fn resizable_sidebar(
        mut self,
        state: SidebarResizeState,
        accessible_name: impl Into<String>,
    ) -> Self {
        self.resize = Some((state, accessible_name.into()));
        self
    }

    /// Reserves this much width for the detail region before shrinking the
    /// sidebar. The value is a constraint, not an absolute detail width.
    pub fn minimum_detail_width(mut self, width: f32) -> Self {
        self.minimum_detail_width = sanitize(width);
        self
    }

    /// Overrides the standard sidebar content insets.
    pub fn sidebar_insets(mut self, insets: EdgeInsets) -> Self {
        self.sidebar_insets = Some(insets.sanitized());
        self
    }

    pub fn shows_divider(mut self, shows_divider: bool) -> Self {
        self.shows_divider = shows_divider;
        self
    }

    /// 詳細View自身がペインの背景・角丸・入力領域を管理するか指定します。
    ///
    /// 詳細Viewがツールバーと`Surface::pane()`を含む場合は`true`にします。
    /// SplitViewは詳細領域のクローム下地だけを描画し、ペインを二重に描画・
    /// クリップしません。子のSurfaceは引き続きウィンドウ全体を基準に角を判定します。
    /// 既定の`false`では、詳細領域全体を標準ペインとして扱います。
    ///
    /// ## Parameters
    /// - `owns_surface`: 詳細View自身がSurfaceを描画し、同じ形状へ入力を配送する場合は`true`。
    ///
    /// ## Returns
    /// 設定を適用したSplitViewを返します。レイアウト領域は変更しません。
    ///
    /// ## Example
    /// ```rust,ignore
    /// NavigationSplitView::new(sidebar, toolbar_and_pane).detail_owns_surface(true)
    /// ```
    pub fn detail_owns_surface(mut self, owns_surface: bool) -> Self {
        self.detail_owns_surface = owns_surface;
        self
    }

    /// 現在の幅ポリシーでサイドバー・区切り線・本文の領域を計算します。
    /// 仮想化した子Viewの入力判定でも、標準の描画と同じ領域を使用できます。
    /// サイドバーの内容用インセットは適用前の領域を返します。
    pub fn content_regions(&self, bounds: Rect, theme: &Theme) -> (Rect, Rect, Rect) {
        let (mut sidebar, mut divider, mut detail) = Self::regions(
            bounds,
            self.resolved_sidebar_width(bounds.size.width, theme),
            self.resolved_divider_width(theme),
        );
        if self.sidebar_placement == SidebarPlacement::Trailing {
            sidebar.origin.x = bounds.origin.x + bounds.size.width - sidebar.size.width;
            divider.origin.x = sidebar.origin.x - divider.size.width;
            detail.origin.x = bounds.origin.x;
        }
        (sidebar, divider, detail)
    }

    fn resolved_insets(&self, theme: &Theme) -> EdgeInsets {
        self.sidebar_insets
            .unwrap_or_else(|| EdgeInsets::symmetric(theme.spacing.medium, theme.spacing.large))
    }

    fn resolved_divider_width(&self, theme: &Theme) -> f32 {
        if self.shows_divider {
            sanitize(theme.divider.thickness)
        } else {
            0.0
        }
    }

    fn resolved_sidebar_width(&self, available_width: f32, theme: &Theme) -> f32 {
        let usable = (sanitize(available_width) - self.resolved_divider_width(theme)).max(0.0);
        match self.sidebar_width {
            SidebarWidth::Fixed(width) => width.min(usable),
            SidebarWidth::Flexible {
                minimum,
                ideal,
                maximum,
            } => {
                let (minimum, maximum) = self.flexible_limits(usable, minimum, maximum);
                self.resize
                    .as_ref()
                    .and_then(|(state, _)| state.preferred_width())
                    .or(ideal)
                    .unwrap_or(theme.layout.navigation_sidebar_width)
                    .clamp(minimum, maximum)
            }
        }
    }

    fn flexible_limits(&self, usable: f32, minimum: f32, maximum: f32) -> (f32, f32) {
        let limit = (usable - self.minimum_detail_width)
            .max(minimum)
            .min(usable);
        (minimum.min(limit), maximum.min(limit))
    }

    fn resize_limits(&self, bounds: Rect, divider: Rect) -> Option<(f32, f32)> {
        let SidebarWidth::Flexible {
            minimum, maximum, ..
        } = self.sidebar_width
        else {
            return None;
        };
        let (minimum, maximum) =
            self.flexible_limits(bounds.size.width - divider.size.width, minimum, maximum);
        (maximum > minimum && !divider.is_empty()).then_some((minimum, maximum))
    }

    fn resize_handle(bounds: Rect, divider: Rect, extra: f32) -> Rect {
        Rect::new(
            divider.origin.x - extra,
            divider.origin.y,
            divider.size.width + 2.0 * extra,
            divider.size.height,
        )
        .intersection(bounds)
        .unwrap_or(divider)
    }

    fn direction(&self) -> f32 {
        match self.sidebar_placement {
            SidebarPlacement::Leading => 1.0,
            SidebarPlacement::Trailing => -1.0,
        }
    }

    fn handle_resize(
        &self,
        bounds: Rect,
        sidebar: Rect,
        divider: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let (Some((state, _)), Some((minimum, maximum))) =
            (&self.resize, self.resize_limits(bounds, divider))
        else {
            return EventResult::Ignored;
        };
        let interaction = &state.interaction;
        let handle = Self::resize_handle(bounds, divider, context.theme().spacing.medium);
        let touch_handle =
            Self::resize_handle(bounds, divider, context.theme().controls.touch_height * 0.5);
        let inside = |point: Point| handle.contains(point);
        let width = sidebar.size.width;
        let redraw = |context: &mut EventContext<'_>| context.request_redraw_in(bounds);
        let set_width = |value: f32, context: &mut EventContext<'_>| {
            if state
                .width
                .set_if_changed(Some(value.clamp(minimum, maximum)))
            {
                redraw(context);
            }
        };
        let start = |position: Point, touch: Option<u64>| {
            interaction.restore_width.set(None);
            interaction.drag.set(Some(ResizeDrag {
                touch,
                origin_x: position.x,
                width,
                prior_preference: state.preferred_width(),
            }));
        };
        let update_drag = |drag: ResizeDrag, position: Point, context: &mut EventContext<'_>| {
            let next = (drag.width + (position.x - drag.origin_x) * self.direction())
                .clamp(minimum, maximum);
            if next == drag.width {
                if state.width.set_if_changed(drag.prior_preference) {
                    redraw(context);
                }
            } else {
                set_width(next, context);
            }
        };
        match *event {
            ViewEvent::KeyboardFocusRequested { bounds: target } => {
                let focused = target == Some(touch_handle);
                if interaction.focused.replace(focused) != focused {
                    redraw(context);
                }
                return EventResult::Ignored;
            }
            ViewEvent::FocusChanged { focused: false } | ViewEvent::PointerLeft => {
                let lost_focus = matches!(event, ViewEvent::FocusChanged { .. })
                    && interaction.focused.replace(false);
                let hovered = interaction.hovered.replace(false);
                if interaction.drag.take().is_some() || hovered || lost_focus {
                    redraw(context);
                }
                return EventResult::Ignored;
            }
            ViewEvent::PointerFocusRequested { position } if inside(position) => {
                return EventResult::Consumed;
            }
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if inside(position) => {
                start(position, None);
                context.request_keyboard_focus(touch_handle);
                context.set_cursor(CursorIcon::EwResize);
                redraw(context);
            }
            ViewEvent::PointerMoved { position } => {
                let hovered = inside(position);
                let was_hovered = interaction.hovered.replace(hovered);
                if was_hovered != hovered {
                    redraw(context);
                }
                if let Some(drag) = interaction.drag.get().filter(|drag| drag.touch.is_none()) {
                    update_drag(drag, position, context);
                } else if !hovered {
                    if was_hovered {
                        context.set_cursor(CursorIcon::Default);
                    }
                    return EventResult::Ignored;
                }
                context.set_cursor(CursorIcon::EwResize);
            }
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } if let Some(drag) = interaction.drag.get().filter(|drag| drag.touch.is_none()) => {
                update_drag(drag, position, context);
                interaction.drag.set(None);
                redraw(context);
            }
            ViewEvent::Touch {
                id,
                phase: TouchPhase::Started,
                position,
            } if interaction.drag.get().is_none() && touch_handle.contains(position) => {
                start(position, Some(id));
                redraw(context);
            }
            ViewEvent::Touch {
                id,
                phase,
                position,
            } if let Some(drag) = interaction.drag.get().filter(|drag| drag.touch == Some(id)) => {
                match phase {
                    TouchPhase::Moved => update_drag(drag, position, context),
                    TouchPhase::Ended => {
                        update_drag(drag, position, context);
                        interaction.drag.set(None);
                        redraw(context);
                    }
                    TouchPhase::Cancelled => {
                        state.width.set_if_changed(drag.prior_preference);
                        interaction.drag.set(None);
                        redraw(context);
                    }
                    TouchPhase::Started => return EventResult::Ignored,
                }
            }
            ViewEvent::KeyPressed { key, .. } if interaction.focused.get() => {
                let step = context.theme().spacing.medium * self.direction();
                let next = match key {
                    Key::ArrowLeft => width - step,
                    Key::ArrowRight => width + step,
                    Key::Home => minimum,
                    Key::End => maximum,
                    Key::Enter => {
                        if context.is_repeated_activation() {
                            return EventResult::Consumed;
                        }
                        if width > minimum {
                            interaction.restore_width.set(Some(width));
                            minimum
                        } else {
                            interaction.restore_width.take().unwrap_or(maximum)
                        }
                    }
                    _ => return EventResult::Ignored,
                };
                if key != Key::Enter {
                    interaction.restore_width.set(None);
                }
                set_width(next, context);
            }
            _ => return EventResult::Ignored,
        }
        EventResult::Consumed
    }

    fn regions(bounds: Rect, sidebar_width: f32, divider_width: f32) -> (Rect, Rect, Rect) {
        let sidebar_width = sidebar_width.min(bounds.size.width).max(0.0);
        let divider_width = divider_width
            .min((bounds.size.width - sidebar_width).max(0.0))
            .max(0.0);
        let sidebar = Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            sidebar_width,
            bounds.size.height,
        );
        let divider = Rect::new(
            bounds.origin.x + sidebar_width,
            bounds.origin.y,
            divider_width,
            bounds.size.height,
        );
        let detail = Rect::new(
            divider.origin.x + divider_width,
            bounds.origin.y,
            (bounds.size.width - sidebar_width - divider_width).max(0.0),
            bounds.size.height,
        );
        (sidebar, divider, detail)
    }

    fn sidebar_content(bounds: Rect, insets: EdgeInsets) -> Rect {
        Rect::new(
            bounds.origin.x + insets.left,
            bounds.origin.y + insets.top,
            (bounds.size.width - insets.horizontal()).max(0.0),
            (bounds.size.height - insets.vertical()).max(0.0),
        )
    }
}

impl SidebarWidth {
    fn sanitized(self) -> Self {
        match self {
            Self::Fixed(width) => Self::Fixed(sanitize(width)),
            Self::Flexible {
                minimum,
                ideal,
                maximum,
            } => {
                let minimum = sanitize(minimum);
                Self::Flexible {
                    minimum,
                    ideal: ideal.filter(|value| value.is_finite()).map(sanitize),
                    maximum: sanitize(maximum).max(minimum),
                }
            }
        }
    }
}

impl<Sidebar: View, Detail: View> View for NavigationSplitView<Sidebar, Detail> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let available_width = if constraints.maximum.width.is_finite() {
            constraints.maximum.width
        } else {
            context.theme.layout.standard_window_width
        };
        let sidebar_width = self.resolved_sidebar_width(available_width, context.theme);
        let divider_width = self.resolved_divider_width(context.theme);
        let insets = self.resolved_insets(context.theme);
        let sidebar = self.sidebar.measure(
            Constraints::loose(Size::new(
                (sidebar_width - insets.horizontal()).max(0.0),
                (constraints.maximum.height - insets.vertical()).max(0.0),
            )),
            context,
        );
        let detail = self.detail.measure(
            Constraints::loose(Size::new(
                (constraints.maximum.width - sidebar_width - divider_width).max(0.0),
                constraints.maximum.height,
            )),
            context,
        );
        constraints.constrain(Size::new(
            sidebar_width + divider_width + detail.width,
            (sidebar.height + insets.vertical()).max(detail.height),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let (sidebar, divider, detail) = self.content_regions(bounds, context.theme);
        Rectangle::new()
            .color(RectangleColor::SubtleSurface)
            .paint(sidebar, context);
        if self.shows_divider {
            context.display_list.push(DrawCommand::FillRect {
                rect: divider,
                color: context.theme.colors.surface_muted,
            });
        }
        self.sidebar.paint(
            Self::sidebar_content(sidebar, self.resolved_insets(context.theme)),
            context,
        );
        if let (Some((state, label)), Some((minimum, maximum))) =
            (&self.resize, self.resize_limits(bounds, divider))
        {
            let interaction = &state.interaction;
            let mut separator = AccessibilityNode::new(
                AccessibilityRole::Separator,
                Self::resize_handle(bounds, divider, context.theme.controls.touch_height * 0.5),
            );
            separator.identity = Some(interaction.identity);
            separator.label = Some(label.clone());
            separator.focusable = true;
            separator.focused = interaction.focused.get();
            separator.numeric_value = Some(sidebar.size.width);
            separator.numeric_minimum = Some(minimum);
            separator.numeric_maximum = Some(maximum);
            context.record_accessibility(separator);
        }
        // The enclosing app surface supplies toolbar/footer adjacency even
        // when this split is nested in a stack or another layout wrapper.
        Rectangle::new()
            .color(RectangleColor::SubtleSurface)
            .paint(detail, context);
        if self.detail_owns_surface {
            self.detail.paint(detail, context);
        } else {
            Surface::pane().paint_content(detail, context, |context| {
                self.detail.paint(detail, context)
            });
        }
        if let Some((state, _)) = &self.resize
            && self.resize_limits(bounds, divider).is_some()
            && (state.interaction.hovered.get()
                || state.interaction.focused.get()
                || state.interaction.drag.get().is_some())
        {
            context.display_list.push(DrawCommand::FillRect {
                rect: Self::resize_handle(bounds, divider, context.theme.divider.thickness),
                color: context.theme.colors.focus_ring,
            });
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let (sidebar, divider, detail) = self.content_regions(bounds, context.theme);
        let resize = self.handle_resize(bounds, sidebar, divider, event, context);
        if resize.is_consumed() {
            return resize;
        }
        let sidebar = Self::sidebar_content(sidebar, self.resolved_insets(context.theme));

        if event.requires_broadcast() {
            return self
                .sidebar
                .handle_event(sidebar, event, context)
                .merge(self.handle_detail_event(detail, event, context));
        }
        if event.is_inside(sidebar) {
            self.sidebar.handle_event(sidebar, event, context)
        } else if event.is_inside(detail) {
            self.handle_detail_event(detail, event, context)
        } else {
            EventResult::Ignored
        }
    }
}

impl<Sidebar, Detail: View> NavigationSplitView<Sidebar, Detail> {
    fn handle_detail_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if self.detail_owns_surface {
            self.detail.handle_event(bounds, event, context)
        } else {
            Surface::pane().handle_content_event(bounds, event, context, |event, context| {
                self.detail.handle_event(bounds, event, context)
            })
        }
    }
}

fn sanitize(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Recorder(Rc<Cell<Option<Rect>>>);

    impl View for Recorder {
        fn paint(&self, bounds: Rect, _context: &mut PaintContext<'_>) {
            self.0.set(Some(bounds));
        }
    }

    #[test]
    fn desktop_regions_match_the_chat_screen() {
        let sidebar = Rc::new(Cell::new(None));
        let detail = Rc::new(Cell::new(None));
        let view = NavigationSplitView::new(Recorder(sidebar.clone()), Recorder(detail.clone()));
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );

        view.paint(Rect::new(0.0, 0.0, 1180.0, 760.0), &mut context);

        assert_eq!(sidebar.get(), Some(Rect::new(12.0, 16.0, 160.0, 728.0)));
        assert_eq!(detail.get(), Some(Rect::new(185.0, 0.0, 995.0, 760.0)));
    }

    #[test]
    fn sidebar_yields_space_to_the_detail_region() {
        let sidebar = Rc::new(Cell::new(None));
        let detail = Rc::new(Cell::new(None));
        let view = NavigationSplitView::new(Recorder(sidebar.clone()), Recorder(detail.clone()))
            .flexible_sidebar(160.0, 240.0, 320.0)
            .minimum_detail_width(420.0);
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );

        view.paint(Rect::new(0.0, 0.0, 600.0, 500.0), &mut context);

        assert_eq!(sidebar.get(), Some(Rect::new(12.0, 16.0, 155.0, 468.0)));
        assert_eq!(detail.get(), Some(Rect::new(180.0, 0.0, 420.0, 500.0)));
    }

    #[test]
    fn split_regions_can_omit_divider_and_use_custom_insets() {
        let sidebar = Rc::new(Cell::new(None));
        let detail = Rc::new(Cell::new(None));
        let view = NavigationSplitView::new(Recorder(sidebar.clone()), Recorder(detail.clone()))
            .fixed_sidebar(200.0)
            .sidebar_insets(EdgeInsets::new(8.0, 10.0, 12.0, 14.0))
            .shows_divider(false);
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );

        view.paint(Rect::new(0.0, 0.0, 800.0, 500.0), &mut context);

        assert_eq!(sidebar.get(), Some(Rect::new(14.0, 8.0, 176.0, 480.0)));
        assert_eq!(detail.get(), Some(Rect::new(200.0, 0.0, 600.0, 500.0)));
        assert!(!display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::FillRect { rect, .. } if rect.size.width == Theme::LIGHT.divider.thickness
        )));
    }
    #[test]
    fn child_owned_surface_does_not_receive_an_extra_pane_fill_or_clip() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            for owns_surface in [false, true] {
                let child_bounds = Rc::new(Cell::new(None));
                let view = NavigationSplitView::new(
                    Recorder(Rc::new(Cell::new(None))),
                    Surface::pane().content(Recorder(child_bounds.clone())),
                )
                .detail_owns_surface(owns_surface);
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                let app = Rect::new(0.0, 0.0, 800.0, 600.0);
                let bounds = Rect::new(0.0, 48.0, 800.0, 552.0);
                let (_, _, detail) = view.content_regions(bounds, &theme);
                Surface::app().paint_content(
                    app,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                        .with_viewport_bounds(app),
                    |context| view.paint(bounds, context),
                );
                assert_eq!(child_bounds.get(), Some(detail));
                let expected = if owns_surface { 1 } else { 2 };
                assert_eq!(
                    list.commands()
                        .iter()
                        .filter(|cmd| matches!(cmd,
                            DrawCommand::FillRect { rect, color }
                                if *rect == detail && *color == theme.surface.pane_background
                        ))
                        .count(),
                    expected
                );
                assert_eq!(
                    list.commands()
                        .iter()
                        .filter(|cmd| matches!(cmd,
                            DrawCommand::PushRoundedCornersClip { rect, .. } if *rect == detail
                        ))
                        .count(),
                    expected
                );
            }
        }
    }

    #[test]
    fn split_owns_exactly_one_separator_outside_pane_content() {
        let theme = Theme::LIGHT;
        let view = NavigationSplitView::new(
            Recorder(Rc::new(Cell::new(None))),
            super::super::ContentArea::pane(Recorder(Rc::new(Cell::new(None)))),
        );
        let mut list = DisplayList::new();
        let mut text = TextMeasurer::new();
        view.paint(
            Rect::new(0.0, 0.0, 800.0, 600.0),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        assert_eq!(list.commands().iter().filter(|command| matches!(command,
            DrawCommand::FillRect { rect, .. } if *rect == Rect::new(theme.layout.navigation_sidebar_width, 0.0, theme.divider.thickness, 600.0)
        )).count(), 1);
    }

    #[test]
    fn nested_splitter_finishes_touch_outside_its_container() {
        use crate::{components::Overlay, event::EventDispatcher, platform::PlatformEvent};

        let bounds = Rect::new(10.0, 20.0, 900.0, 420.0);
        for (theme, placement, direction) in [
            (Theme::MATERIAL_LIGHT, SidebarPlacement::Leading, 1.0),
            (Theme::MATERIAL_DARK, SidebarPlacement::Trailing, -1.0),
        ] {
            let state = SidebarResizeState::new(Some(240.0));
            let split = NavigationSplitView::new(
                Recorder(Rc::new(Cell::new(None))),
                Recorder(Rc::new(Cell::new(None))),
            )
            .sidebar_placement(placement)
            .flexible_sidebar(160.0, 240.0, 340.0)
            .resizable_sidebar(state.clone(), "Navigation pane");
            let divider = split.content_regions(bounds, &theme).1;
            let x = divider.origin.x + divider.size.width / 2.0;
            let root = Overlay::new().content(split);
            let mut dispatcher = EventDispatcher::new();
            let mut text = TextMeasurer::new();
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            let mut touch = |id, phase, x, y| {
                dispatcher.dispatch(&root, bounds, &PlatformEvent::Touch { id, phase, x, y }, &mut context)
            };
            let inside = 80.0;
            let outside = bounds.origin.y - 5.0;

            assert!(touch(1, TouchPhase::Started, x, inside).is_consumed());
            touch(1, TouchPhase::Moved, x + 36.0 * direction, inside);
            assert_eq!(state.preferred_width(), Some(276.0));
            touch(2, TouchPhase::Cancelled, x, outside);
            assert_eq!(state.preferred_width(), Some(276.0));
            assert!(touch(1, TouchPhase::Cancelled, x, outside).is_consumed(),
                "the captured contact must reach its splitter when cancelled outside the container");
            assert_eq!(state.preferred_width(), Some(240.0));
            assert!(state.interaction.drag.get().is_none());

            assert!(touch(3, TouchPhase::Started, x, inside).is_consumed());
            touch(3, TouchPhase::Moved, x + 22.0 * direction, inside);
            assert!(touch(3, TouchPhase::Ended, x + 45.0 * direction, outside).is_consumed());
            assert_eq!(state.preferred_width(), Some(285.0));
            assert!(state.interaction.drag.get().is_none());
        }
    }

    #[test]
    fn resizable_separator_supports_keyboard_pointer_and_cancelled_touch_in_both_placements() {
        use crate::{
            event::EventDispatcher,
            platform::{ButtonState, KeyModifiers, PlatformEvent},
        };

        let bounds = Rect::new(10.0, 20.0, 900.0, 420.0);
        let narrow = Rect::new(10.0, 20.0, 600.0, 420.0);
        for (theme, placement, sign) in [
            (Theme::MATERIAL_LIGHT, SidebarPlacement::Leading, 1.0),
            (Theme::MATERIAL_DARK, SidebarPlacement::Trailing, -1.0),
        ] {
            let state = SidebarResizeState::default();
            let view = NavigationSplitView::new(
                Recorder(Rc::new(Cell::new(None))),
                Recorder(Rc::new(Cell::new(None))),
            )
            .sidebar_placement(placement)
            .flexible_sidebar(160.0, 240.0, 340.0)
            .minimum_detail_width(420.0)
            .resizable_sidebar(state.clone(), "Navigation pane");
            let mut dispatcher = EventDispatcher::new();
            let mut text = TextMeasurer::new();
            let mut list = DisplayList::new();
            let mut nodes = Vec::new();
            view.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            let separator = nodes
                .iter()
                .find(|node| node.role == AccessibilityRole::Separator)
                .unwrap();
            assert!(separator.focusable);
            assert_eq!(separator.label.as_deref(), Some("Navigation pane"));
            assert_eq!(separator.bounds.size.width, 49.0);
            assert_eq!(
                (
                    separator.numeric_minimum,
                    separator.numeric_value,
                    separator.numeric_maximum
                ),
                (Some(160.0), Some(240.0), Some(340.0))
            );

            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            dispatcher.dispatch(&view, bounds, &PlatformEvent::Focused(true), &mut context);
            dispatcher.set_accessibility_nodes(&nodes);
            let keyboard = |key| PlatformEvent::KeyPressed {
                key,
                modifiers: KeyModifiers::default(),
            };
            for key in [Key::Tab, Key::ArrowRight] {
                dispatcher.dispatch(&view, bounds, &keyboard(key), &mut context);
            }
            let adjusted = 240.0 + theme.spacing.medium * sign;
            assert_eq!(state.preferred_width(), Some(adjusted));
            let enter_released = PlatformEvent::KeyReleased {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            };
            dispatcher.dispatch(&view, bounds, &keyboard(Key::Enter), &mut context);
            assert_eq!(state.preferred_width(), Some(160.0));
            assert!(dispatcher.dispatch(&view, bounds, &keyboard(Key::Enter), &mut context).is_consumed());
            assert_eq!(
                state.preferred_width(), Some(160.0),
                "holding Enter reopened the collapsed pane",
            );
            dispatcher.dispatch(&view, bounds, &enter_released, &mut context);
            dispatcher.dispatch(&view, bounds, &keyboard(Key::Enter), &mut context);
            assert_eq!(state.preferred_width(), Some(adjusted));
            dispatcher.dispatch(&view, bounds, &enter_released, &mut context);
            dispatcher.dispatch(&view, bounds, &keyboard(Key::End), &mut context);
            assert_eq!(view.content_regions(narrow, &theme).2.size.width, 420.0);
            assert_eq!(view.content_regions(bounds, &theme).0.size.width, 340.0);

            let divider = view.content_regions(bounds, &theme).1;
            let x = divider.origin.x + divider.size.width * 0.5;
            for event in [
                PlatformEvent::PointerMoved { x, y: 80.0 },
                PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Pressed,
                },
                PlatformEvent::PointerMoved {
                    x: x - 60.0 * sign,
                    y: 80.0,
                },
                PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Released,
                },
            ] {
                dispatcher.dispatch(&view, bounds, &event, &mut context);
            }
            assert_eq!(state.preferred_width(), Some(280.0));

            let divider = view.content_regions(bounds, &theme).1;
            let x = divider.origin.x + divider.size.width * 0.5;
            let touch = |phase, x| PlatformEvent::Touch {
                id: 22,
                phase,
                x,
                y: 90.0,
            };
            for event in [
                touch(TouchPhase::Started, x),
                touch(TouchPhase::Moved, x - 35.0 * sign),
            ] {
                dispatcher.dispatch(&view, bounds, &event, &mut context);
            }
            assert_eq!(state.preferred_width(), Some(245.0));
            dispatcher.dispatch(
                &view,
                bounds,
                &touch(TouchPhase::Cancelled, x - 35.0 * sign),
                &mut context,
            );
            assert_eq!(state.preferred_width(), Some(280.0));
        }
    }
}

#[cfg(test)]
mod trailing_tests {
    use super::*;
    use crate::{platform::PointerButton, typography::TextMeasurer};
    use std::{cell::Cell, rc::Rc};
    struct Capture {
        paint: Rc<Cell<Option<Rect>>>,
        input: Rc<Cell<Option<Rect>>>,
    }
    impl View for Capture {
        fn paint(&self, b: Rect, _: &mut PaintContext<'_>) {
            self.paint.set(Some(b));
        }
        fn handle_event(&self, b: Rect, e: &ViewEvent, _: &mut EventContext<'_>) -> EventResult {
            if matches!(e, ViewEvent::PointerPressed { .. }) {
                self.input.set(Some(b));
                EventResult::Consumed
            } else {
                EventResult::Ignored
            }
        }
    }
    #[test]
    fn trailing_regions_mirror_geometry_and_route_input_to_the_painted_sidebar() {
        let side_p = Rc::new(Cell::new(None));
        let side_e = Rc::new(Cell::new(None));
        let detail_p = Rc::new(Cell::new(None));
        let detail_e = Rc::new(Cell::new(None));
        let split = NavigationSplitView::new(
            Capture {
                paint: side_p.clone(),
                input: side_e.clone(),
            },
            Capture {
                paint: detail_p.clone(),
                input: detail_e.clone(),
            },
        )
        .sidebar_insets(EdgeInsets::ZERO)
        .sidebar_placement(SidebarPlacement::Trailing);
        for theme in [Theme::LIGHT, Theme::DARK] {
            for width in [0., 240., 520., 1000.] {
                let b = Rect::new(7., 13., width, 480.);
                let (side, divider, detail) = split.content_regions(b, &theme);
                assert!((side.origin.x + side.size.width - b.origin.x - width).abs() < 0.01);
                assert!((detail.origin.x - b.origin.x).abs() < 0.01);
                assert!((detail.origin.x + detail.size.width - divider.origin.x).abs() < 0.01);
                assert!((divider.origin.x + divider.size.width - side.origin.x).abs() < 0.01);
                let mut list = crate::draw_command::DisplayList::new();
                let mut text = TextMeasurer::new();
                split.paint(
                    b,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
                );
                assert_eq!(side_p.get(), Some(side));
                assert_eq!(detail_p.get(), Some(detail));
                let mut c = EventContext::new(&theme, &theme.typography, &mut text);
                if side.size.width > 0. {
                    split.handle_event(
                        b,
                        &ViewEvent::PointerPressed {
                            position: crate::geometry::Point::new(
                                side.origin.x + side.size.width / 2.,
                                20.,
                            ),
                            button: PointerButton::Primary,
                        },
                        &mut c,
                    );
                    assert_eq!(side_e.get(), Some(side));
                }
                if detail.size.width > 0. {
                    split.handle_event(
                        b,
                        &ViewEvent::PointerPressed {
                            position: crate::geometry::Point::new(
                                detail.origin.x + detail.size.width / 2.,
                                20.,
                            ),
                            button: PointerButton::Primary,
                        },
                        &mut c,
                    );
                    assert_eq!(detail_e.get(), Some(detail));
                }
            }
        }
    }
}

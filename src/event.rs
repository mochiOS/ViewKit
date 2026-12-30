//! Viewツリー内部で使用するイベント配送API

use crate::accessibility::{AccessibilityIdentity, AccessibilityNode};
use crate::command::{CommandId, CommandStatus};
use crate::geometry::{Point, Rect};
use crate::platform::{ButtonState, CursorIcon, Key, KeyModifiers, PlatformEvent, PointerButton};
use crate::theme::Theme;
use crate::typography::{TextMeasurer, Typography};
use crate::view::View;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextMenuItem {
    pub command_id: u32,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
    pub destructive: bool,
    pub separator: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuRequest {
    pub request_id: u64,
    pub position: Point,
    pub items: Vec<ContextMenuItem>,
}

impl ContextMenuRequest {
    /// Creates a native menu request with an identity shared with ViewKit's
    /// built-in menus. Use the returned `request_id` to match its result;
    /// application-local counters can collide with menus opened by controls.
    pub fn new(position: Point, items: Vec<ContextMenuItem>) -> Self {
        Self {
            request_id: Self::next_id(),
            position,
            items,
        }
    }

    pub(crate) fn next_id() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .max(1)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ViewEvent {
    Touch {
        id: u64,
        phase: crate::platform::TouchPhase,
        position: Point,
    },
    /// Runtime lifecycle notification to old view trees after a rebuild.
    /// Identified components absent from the new tree release interaction.
    ReconcileComponents {
        retained: Vec<crate::accessibility::AccessibilityIdentity>,
    },
    PointerMoved {
        position: Point,
    },

    PointerPressed {
        position: Point,
        button: PointerButton,
    },

    PointerReleased {
        position: Point,
        button: PointerButton,
    },

    PointerLeft,

    KeyPressed {
        key: Key,
        modifiers: KeyModifiers,
    },

    KeyReleased {
        key: Key,
        modifiers: KeyModifiers,
    },

    Scroll {
        position: Point,
        delta_x: f32,
        delta_y: f32,
    },

    TextInput {
        text: String,
    },

    FileDragEntered {
        path: PathBuf,
        position: Option<Point>,
    },

    FileDragExited,

    FileDropped {
        path: PathBuf,
        position: Option<Point>,
    },

    Backspace,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Delete,

    SelectRight,
    SelectLeft,
    SelectHome,
    SelectEnd,
    SelectAll,

    PointerFocusRequested {
        position: Point,
    },

    KeyboardFocusRequested {
        bounds: Option<Rect>,
    },

    FocusVisibilityChanged {
        visible: bool,
    },

    FocusChanged {
        focused: bool,
    },

    /// The platform refused a temporary keyboard capture request.
    KeyboardCaptureDenied,

    ContextMenuResult {
        request_id: u64,
        command_id: Option<u32>,
    },

    /// A semantic action routed from the focused view toward its ancestors.
    /// Current modifier state for pointer and keyboard interactions.
    ModifiersChanged {
        modifiers: KeyModifiers,
    },

    Command {
        command: CommandId,
        target: Option<Point>,
    },
}

impl ViewEvent {
    pub fn position(&self) -> Option<Point> {
        match self {
            Self::PointerMoved { position }
            | Self::Touch { position, .. }
            | Self::PointerPressed { position, .. }
            | Self::PointerReleased { position, .. }
            | Self::Scroll { position, .. }
            | Self::PointerFocusRequested { position } => Some(*position),

            Self::Command { target, .. } => *target,

            Self::FileDragEntered { position, .. } | Self::FileDropped { position, .. } => {
                *position
            }

            Self::ReconcileComponents { .. }
            | Self::PointerLeft
            | Self::ModifiersChanged { .. }
            | Self::KeyPressed { .. }
            | Self::KeyReleased { .. }
            | Self::TextInput { .. }
            | Self::FileDragExited
            | Self::FocusChanged { .. }
            | Self::KeyboardCaptureDenied
            | Self::KeyboardFocusRequested { .. }
            | Self::FocusVisibilityChanged { .. }
            | Self::ContextMenuResult { .. }
            | Self::Backspace
            | Self::Delete
            | Self::ArrowLeft
            | Self::ArrowRight
            | Self::Home
            | Self::End
            | Self::SelectRight
            | Self::SelectLeft
            | Self::SelectHome
            | Self::SelectEnd
            | Self::SelectAll => None,
        }
    }

    pub fn is_inside(&self, bounds: Rect) -> bool {
        self.position()
            .map(|position| bounds.contains(position))
            .unwrap_or(true)
    }

    // Terminal touch events must reach a retained contact even when the finger has
    // left the owning child. Only the view that retained its ID handles it.
    // TODO: ポインターキャプチャへ置き換える
    pub fn requires_broadcast(&self) -> bool {
        matches!(
            self,
            Self::ReconcileComponents { .. }
                | Self::PointerMoved { .. }
                | Self::PointerReleased { .. }
                | Self::Touch {
                    phase: crate::platform::TouchPhase::Ended | crate::platform::TouchPhase::Cancelled,
                    ..
                }
                | Self::PointerFocusRequested { .. }
                | Self::KeyboardFocusRequested { .. }
                | Self::FocusVisibilityChanged { .. }
                | Self::PointerLeft
                | Self::ModifiersChanged { .. }
                | Self::KeyPressed { .. }
                | Self::TextInput { .. }
                | Self::Backspace
                | Self::Delete
                | Self::Home
                | Self::End
                | Self::ArrowLeft
                | Self::ArrowRight
                | Self::FocusChanged { .. }
                | Self::KeyboardCaptureDenied
                | Self::ContextMenuResult { .. }
                | Self::SelectLeft
                | Self::SelectRight
                | Self::SelectHome
                | Self::SelectEnd
                | Self::SelectAll
                | Self::FileDragExited
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EventResult {
    #[default]
    Ignored,

    Consumed,
}

impl EventResult {
    pub fn is_consumed(self) -> bool {
        self == Self::Consumed
    }

    pub fn merge(self, other: Self) -> Self {
        if self.is_consumed() || other.is_consumed() {
            Self::Consumed
        } else {
            Self::Ignored
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RedrawRequest {
    #[default]
    None,

    Full,

    Region(Rect),
}

impl RedrawRequest {
    pub fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Full, _) | (_, Self::Full) => Self::Full,

            (Self::None, request) | (request, Self::None) => request,

            (Self::Region(first), Self::Region(second)) => Self::Region(first.union(second)),
        }
    }

    pub fn is_requested(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TouchScrollAxes {
    pub(crate) horizontal: bool,
    pub(crate) vertical: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum TouchDragAxis {
    Horizontal,
    Vertical,
}

impl TouchScrollAxes {
    pub(crate) fn includes(self, axis: TouchDragAxis) -> bool {
        match axis {
            TouchDragAxis::Horizontal => self.horizontal,
            TouchDragAxis::Vertical => self.vertical,
        }
    }
}

pub(crate) fn touch_drag_axis(origin: Point, position: Point) -> Option<TouchDragAxis> {
    const SLOP: f32 = 12.0;
    let dx = (position.x - origin.x).abs();
    let dy = (position.y - origin.y).abs();
    if dx.max(dy) < SLOP {
        None
    } else if dx > dy {
        Some(TouchDragAxis::Horizontal)
    } else {
        Some(TouchDragAxis::Vertical)
    }
}

pub struct EventContext<'a> {
    environment: crate::environment::WindowEnvironment,
    pub(crate) theme: &'a Theme,
    pub(crate) typography: &'a Typography,
    pub(crate) text_measurer: &'a mut TextMeasurer,

    redraw_request: RedrawRequest,
    cursor_icon: Option<CursorIcon>,
    context_menu_request: Option<ContextMenuRequest>,
    keyboard_focus_request: Option<KeyboardFocusRequest>,
    pub(crate) keyboard_target: Option<Point>,
    pub(crate) tab_target: Option<(usize, Rect)>,
    keyboard_focus_identity: Option<AccessibilityIdentity>,
    focus_after_layout: Option<crate::accessibility::AccessibilityIdentity>,
    keyboard_capture_request: Option<bool>,
    focus_visible: bool,
    modifiers: KeyModifiers,
    repeated_activation: bool,
    pub(crate) candidate_press: bool,
    pointer_press_intercepted: bool,
    touch_scroll_axes: TouchScrollAxes,
    deferred_touch_tap: bool,
    pub(crate) input_serial: u64,
    pub(crate) window_move_on_drag: bool,
    window_interaction: core::cell::Cell<Option<(u64, crate::decoration::WindowInteraction)>>,
    command_requests: Vec<CommandId>,
    command_statuses: &'a [CommandStatus],
    command_target: Option<Point>,
    corner_radii: Vec<f32>,
    pane_container: Option<Rect>,
}

impl<'a> EventContext<'a> {
    /// 描画と同じウィンドウ環境。配置とヒット判定で共有します。
    pub fn environment(&self) -> crate::environment::WindowEnvironment {
        self.environment
    }
    pub fn with_environment(mut self, environment: crate::environment::WindowEnvironment) -> Self {
        self.environment = environment;
        self
    }
    pub(crate) fn pane_container(&self) -> Option<Rect> {
        self.pane_container
    }

    pub(crate) fn set_pane_container(&mut self, bounds: Option<Rect>) -> Option<Rect> {
        std::mem::replace(&mut self.pane_container, bounds)
    }

    /// Borrows authorization for this dispatch's actual primary press.
    /// The token cannot outlive the event context or be constructed by apps.
    pub fn window_interaction_token(
        &self,
    ) -> Option<crate::decoration::WindowInteractionToken<'_>> {
        (self.input_serial != 0).then_some(crate::decoration::WindowInteractionToken {
            serial: self.input_serial,
            request: &self.window_interaction,
        })
    }

    /// Requests a move only while handling an authenticated primary press.
    /// Returns false when no active token is present or it was already used.
    pub fn request_window_move(&mut self) -> bool {
        self.request_window_interaction(crate::decoration::WindowInteraction::Move)
    }

    /// Arms a move for the current authenticated press. The runtime waits for
    /// pointer motion beyond the drag threshold, preserving ordinary clicks.
    /// Returns false without a valid press or if another gesture already used it.
    pub fn request_window_move_on_drag(&mut self) -> bool {
        if !self.request_window_move() {
            return false;
        }
        self.window_move_on_drag = true;
        true
    }

    /// Requests an input-authorized resize. The platform also enforces the
    /// window's resizable property and consumes the press token once.
    pub fn request_window_resize(&mut self, edge: crate::decoration::ResizeEdge) -> bool {
        self.request_window_interaction(crate::decoration::WindowInteraction::Resize(edge))
    }

    fn request_window_interaction(
        &mut self,
        interaction: crate::decoration::WindowInteraction,
    ) -> bool {
        if self.input_serial == 0 || self.window_interaction.get().is_some() {
            return false;
        }
        self.window_interaction
            .set(Some((self.input_serial, interaction)));
        self.input_serial = 0;
        true
    }

    pub(crate) fn take_window_interaction(
        &mut self,
    ) -> Option<(u64, crate::decoration::WindowInteraction)> {
        let request = self.window_interaction.take();
        if request.is_some() {
            self.input_serial = 0;
        }
        request
    }

    pub fn new(
        theme: &'a Theme,
        typography: &'a Typography,
        text_measurer: &'a mut TextMeasurer,
    ) -> Self {
        Self {
            theme,
            typography,
            text_measurer,
            redraw_request: RedrawRequest::None,
            cursor_icon: None,
            context_menu_request: None,
            keyboard_focus_request: None,
            keyboard_target: None,
            tab_target: None,
            keyboard_focus_identity: None,
            focus_after_layout: None,
            keyboard_capture_request: None,
            focus_visible: true,
            modifiers: KeyModifiers::default(),
            repeated_activation: false,
            candidate_press: false,
            pointer_press_intercepted: false,
            touch_scroll_axes: TouchScrollAxes::default(),
            deferred_touch_tap: false,
            input_serial: 0,
            window_move_on_drag: false,
            window_interaction: core::cell::Cell::new(None),
            command_requests: Vec::new(),
            command_statuses: &[],
            command_target: None,
            corner_radii: Vec::new(),
            pane_container: None,
            environment: Default::default(),
        }
    }

    pub(crate) fn offer_touch_scroll(&mut self, axes: TouchScrollAxes) {
        self.touch_scroll_axes.horizontal |= axes.horizontal;
        self.touch_scroll_axes.vertical |= axes.vertical;
    }

    pub(crate) fn allow_deferred_touch_tap(&mut self) {
        self.deferred_touch_tap = true;
    }

    pub(crate) fn set_command_context(
        &mut self,
        command_statuses: &'a [CommandStatus],
        command_target: Option<Point>,
    ) {
        self.command_statuses = command_statuses;
        self.command_target = command_target;
    }

    /// Returns the first responder's published state for a command.
    pub fn command_status(&self, command: CommandId) -> Option<&CommandStatus> {
        self.command_statuses.iter().find(|status| {
            status.command == command
                && self
                    .command_target
                    .is_none_or(|target| status.bounds.contains(target))
        })
    }

    pub(crate) fn inherited_corner_radius(&self) -> Option<f32> {
        self.corner_radii.last().copied()
    }
    pub(crate) fn push_corner_radius(&mut self, radius: f32) {
        self.corner_radii.push(radius);
    }
    pub(crate) fn pop_corner_radius(&mut self) {
        self.corner_radii.pop();
    }

    /// Current keyboard modifiers, also available during pointer interactions.
    pub(crate) fn is_repeated_activation(&self) -> bool {
        self.repeated_activation
    }

    pub fn modifiers(&self) -> KeyModifiers {
        self.modifiers
    }

    pub fn theme(&self) -> &Theme {
        self.theme
    }

    pub fn typography(&self) -> &Typography {
        self.typography
    }

    /// Measures event-time geometry using the same font scale and cached font
    /// metrics as painting, including for popover and context-menu anchors.
    pub fn measure_context(&mut self) -> crate::view::MeasureContext<'_> {
        crate::view::MeasureContext {
            theme: self.theme,
            typography: self.typography,
            text_measurer: &mut *self.text_measurer,
        }
    }

    pub fn request_redraw(&mut self) {
        self.redraw_request = RedrawRequest::Full;
    }

    pub fn request_redraw_in(&mut self, bounds: Rect) {
        if bounds.is_empty() {
            return;
        }

        self.redraw_request = self.redraw_request.merge(RedrawRequest::Region(bounds));
    }

    pub fn redraw_request(&self) -> RedrawRequest {
        self.redraw_request
    }

    pub fn set_cursor(&mut self, cursor_icon: CursorIcon) {
        self.cursor_icon = Some(cursor_icon);
    }

    pub fn cursor_icon(&self) -> Option<CursorIcon> {
        self.cursor_icon
    }

    pub fn show_context_menu(&mut self, request: ContextMenuRequest) {
        self.context_menu_request = Some(request);
    }

    pub fn take_context_menu_request(&mut self) -> Option<ContextMenuRequest> {
        self.context_menu_request.take()
    }

    /// Requests keyboard focus for a focusable accessibility node with these
    /// exact bounds. The dispatcher validates the target against the current
    /// focus order before applying it.
    pub fn request_keyboard_focus(&mut self, bounds: Rect) {
        self.focus_after_layout = None;
        self.keyboard_focus_request = Some(KeyboardFocusRequest::Bounds(bounds));
    }

    /// Requests a tab stop even when it shares its bounds with another control.
    pub(crate) fn request_keyboard_focus_by_identity(&mut self, identity: AccessibilityIdentity) {
        self.focus_after_layout = None;
        self.keyboard_focus_request = Some(KeyboardFocusRequest::Identity(identity));
    }

    /// Identity of the active target during keyboard focus event delivery.
    pub(crate) fn keyboard_focus_identity(&self) -> Option<AccessibilityIdentity> {
        self.keyboard_focus_identity
    }

    /// キーボード操作に対応するフォーカス表示が必要かを返します。
    /// フォーカスの所有と、ポインター操作時の枠表示を区別するために使います。
    pub fn focus_visible(&self) -> bool {
        self.focus_visible
    }

    /// Focus a stable element after the next layout, such as a row that was
    /// just scrolled into a virtualized viewport. The element must be visible,
    /// enabled and inside the current focus scope after that layout.
    pub fn request_keyboard_focus_after_layout(
        &mut self,
        identity: crate::accessibility::AccessibilityIdentity,
    ) {
        self.keyboard_focus_request = None;
        self.focus_after_layout = Some(identity);
        self.request_redraw();
    }

    pub fn clear_keyboard_focus(&mut self) {
        self.focus_after_layout = None;
        self.keyboard_focus_request = Some(KeyboardFocusRequest::Clear);
    }

    /// Requests temporary platform keyboard ownership for a shell panel.
    /// The platform verifies authority and may emit `KeyboardCaptureDenied`.
    /// Release when the panel closes; focus preemption also cancels capture.
    pub fn set_keyboard_capture(&mut self, captured: bool) {
        self.keyboard_capture_request = Some(captured);
    }

    pub(crate) fn take_keyboard_capture_request(&mut self) -> Option<bool> {
        self.keyboard_capture_request.take()
    }

    /// `PointerFocusRequested` の処理中に、現在の入力先を維持して
    /// この押下を消費します。ボタンを離したイベントは通常通り届きます。
    pub fn intercept_pointer_press(&mut self) {
        self.pointer_press_intercepted = true;
    }

    fn take_pointer_press_interception(&mut self) -> bool {
        std::mem::take(&mut self.pointer_press_intercepted)
    }

    /// Queues a semantic command for responder-chain dispatch after the
    /// current event finishes propagating.
    pub fn dispatch_command(&mut self, command: CommandId) {
        self.command_requests.push(command);
    }

    pub(crate) fn take_command_requests(&mut self) -> Vec<CommandId> {
        std::mem::take(&mut self.command_requests)
    }
}

enum KeyboardFocusRequest {
    Bounds(Rect),
    Identity(AccessibilityIdentity),
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FocusTarget {
    node_index: usize,
    bounds: Rect,
    identity: Option<AccessibilityIdentity>,
    supports_touch_drag: bool,
}

impl From<(usize, &AccessibilityNode)> for FocusTarget {
    fn from((node_index, node): (usize, &AccessibilityNode)) -> Self {
        Self {
            node_index,
            bounds: node.bounds,
            identity: node.identity,
            supports_touch_drag: matches!(
                node.role,
                crate::accessibility::AccessibilityRole::Slider
                    | crate::accessibility::AccessibilityRole::Separator
                    | crate::accessibility::AccessibilityRole::Switch
                    | crate::accessibility::AccessibilityRole::TextField
                    | crate::accessibility::AccessibilityRole::SpinButton
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingTouch {
    origin: Point,
    axes: TouchScrollAxes,
    moved: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CandidatePanel {
    pub bounds: Rect,
    pub first_row: Rect,
    pub count: usize,
}

impl CandidatePanel {
    fn row(self, point: Point) -> Option<Rect> {
        (0..self.count).map(|i| {
            let mut row = self.first_row;
            row.origin.y += i as f32 * row.size.height;
            row
        }).find(|row| row.contains(point))
    }
}

#[derive(Clone, Copy, Debug)]
struct CandidateTouch {
    id: u64,
    origin: Point,
    row: Option<Rect>,
}

#[derive(Clone, Debug, Default)]
pub struct EventDispatcher {
    pub(crate) candidate_panel: Option<CandidatePanel>,
    candidate_touch: Option<CandidateTouch>,
    touch_pointer: Option<u64>,
    touch_emulating: bool,
    pending_touch: Option<PendingTouch>,
    pointer_position: Option<Point>,
    focus_order: Vec<FocusTarget>,
    focused: Option<FocusTarget>,
    focus_scopes: Vec<FocusScopeState>,
    pending_focus_request: bool,
    focus_after_layout: Option<crate::accessibility::AccessibilityIdentity>,
    window_focused: bool,
    focus_visible: bool,
    modifiers: KeyModifiers,
    enter_held: bool,
    space_held: bool,
}

#[derive(Clone, Debug)]
struct FocusScopeState {
    identity: Option<AccessibilityIdentity>,
    bounds: Rect,
    restore_focus: Option<FocusTarget>,
}

impl EventDispatcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pointer_position(&self) -> Option<Point> {
        self.pointer_position
    }

    pub(crate) fn command_target(&self) -> Option<Point> {
        self.focused.map(|target| {
            let focused = target.bounds;
            Point::new(
                focused.origin.x + focused.size.width * 0.5,
                focused.origin.y + focused.size.height * 0.5,
            )
        })
    }

    /// キーボード移動の候補を更新します。未フォーカス状態を維持し、
    /// 消えたコントロールから別のコントロールへ自動で移動しません。
    /// ダイアログのフォーカス範囲への移動と明示的な要求は別に扱います。
    pub fn set_accessibility_nodes(&mut self, nodes: &[AccessibilityNode]) {
        let previous_focus = self.focused;
        let scope_entries: Vec<(usize, Rect)> = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.focus_scope)
            .map(|(index, node)| (index, node.bounds))
            .collect();
        let common_scope_count = self
            .focus_scopes
            .iter()
            .zip(&scope_entries)
            .take_while(|(active, (index, bounds))| {
                let identity = nodes[*index].identity;
                active.identity == identity && (identity.is_some() || active.bounds == *bounds)
            })
            .count();
        let scope_changed = common_scope_count != self.focus_scopes.len()
            || common_scope_count != scope_entries.len();

        while self.focus_scopes.len() > common_scope_count {
            if let Some(scope) = self.focus_scopes.pop() {
                self.focused = scope.restore_focus;
            }
        }

        for (scope_index, bounds) in scope_entries.iter().skip(common_scope_count) {
            let target = nodes.iter().enumerate().skip(scope_index + 1)
                .find(|(_, node)| node.focusable && node.enabled)
                .map(FocusTarget::from);
            self.focus_scopes.push(FocusScopeState {
                identity: nodes[*scope_index].identity,
                bounds: *bounds,
                restore_focus: self.focused,
            });
            self.focused = target;
        }

        let focus_start = scope_entries.last().map_or(0, |(index, _)| index + 1);
        self.focus_order.clear();
        self.focus_order.extend(
            nodes.iter().enumerate().skip(focus_start)
                .filter(|(_, node)| node.focusable && node.enabled)
                .map(FocusTarget::from),
        );

        if !self.window_focused {
            self.focused = None;
            self.pending_focus_request = false;
            self.focus_after_layout = None;
            return;
        }

        let deferred = self.focus_after_layout.take().and_then(|identity| {
            self.focus_order.iter().copied()
                .find(|target| target.identity == Some(identity))
        });
        self.focused = deferred.or_else(|| {
            self.focused.and_then(|previous| {
                self.focus_order.iter().copied().find(|target| match previous.identity {
                    Some(identity) => target.identity == Some(identity),
                    None => target.bounds == previous.bounds,
                })
            })
        });
        // A disappearing control loses focus. Equal bounds do not transfer
        // focus to an unrelated control with a different identity.
        self.pending_focus_request |=
            scope_changed || self.focused != previous_focus || deferred.is_some();
    }

    pub(crate) fn has_pending_keyboard_focus(&self) -> bool {
        self.pending_focus_request
    }

    pub(crate) fn deliver_pending_keyboard_focus(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if !std::mem::take(&mut self.pending_focus_request) {
            return EventResult::Ignored;
        }
        context.modifiers = self.modifiers;
        context.focus_visible = self.focus_visible;
        self.deliver_keyboard_focus(root, bounds, context)
    }

    fn next_focus(&self, backwards: bool) -> Option<FocusTarget> {
        let count = self.focus_order.len();
        if count == 0 {
            return None;
        }
        let current = self.focused.and_then(|focused| {
            self.focus_order.iter().position(|target| *target == focused)
        });
        let index = match (current, backwards) {
            (Some(0), true) | (None, true) => count - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % count,
            (None, false) => 0,
        };
        self.focus_order.get(index).copied()
    }

    fn deliver_keyboard_focus(
        &self,
        root: &dyn View,
        bounds: Rect,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let identity = self.focused.and_then(|target| target.identity);
        let previous_identity = std::mem::replace(&mut context.keyboard_focus_identity, identity);
        let event = ViewEvent::KeyboardFocusRequested {
            bounds: self.focused.map(|target| target.bounds),
        };
        let result = root.handle_event(bounds, &event, context);
        context.keyboard_focus_identity = previous_identity;
        result
    }

    fn select_candidate(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        position: Point,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        // Focus requests are broadcast. Other inputs must keep their focus
        // state even when the panel covers their bounds.
        context.candidate_press = true;
        root.handle_event(bounds, &ViewEvent::PointerFocusRequested { position }, context);
        context.candidate_press = false;
        context.take_pointer_press_interception();
        EventResult::Consumed
    }

    fn dispatch_touch(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        id: u64,
        phase: crate::platform::TouchPhase,
        position: Point,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        use crate::platform::TouchPhase;
        // Claim the contact before a modal view or scroll container sees it.
        // A cancelled tap must not become a press on whatever is underneath.
        if phase == TouchPhase::Started && self.touch_pointer.is_none()
            && self.candidate_touch.is_none()
            && let Some(panel) = self.candidate_panel.filter(|p| p.bounds.contains(position))
        {
            self.candidate_touch = Some(CandidateTouch {
                id,
                origin: position,
                row: panel.row(position),
            });
        }
        if let Some(touch) = &mut self.candidate_touch {
            if touch.id != id {
                return EventResult::Consumed;
            }
            if touch_drag_axis(touch.origin, position).is_some()
                || self.candidate_panel.and_then(|p| p.row(position)) != touch.row
            {
                touch.row = None;
            }
            if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                let select = phase == TouchPhase::Ended && touch.row.is_some();
                self.candidate_touch = None;
                if select {
                    self.select_candidate(root, bounds, position, context);
                    root.handle_event(bounds, &ViewEvent::PointerReleased {
                        position, button: PointerButton::Primary,
                    }, context);
                }
            }
            return EventResult::Consumed;
        }
        if phase == TouchPhase::Started && self.touch_pointer.is_none() {
            self.touch_pointer = Some(id);
        }

        context.modifiers = self.modifiers;
        context.touch_scroll_axes = TouchScrollAxes::default();
        context.deferred_touch_tap = false;
        let mut result = root.handle_event(bounds, &ViewEvent::Touch { id, phase, position }, context);
        let axes = std::mem::take(&mut context.touch_scroll_axes);
        let allow_tap = std::mem::take(&mut context.deferred_touch_tap);
        if self.touch_pointer != Some(id) {
            return result;
        }

        // A view that claimed the real contact cancels any synthetic pointer.
        if result.is_consumed() {
            self.pending_touch = None;
            if std::mem::take(&mut self.touch_emulating) {
                result = result.merge(self.dispatch(root, bounds, &PlatformEvent::PointerLeft, context));
            }
        } else if phase == TouchPhase::Started && (axes.horizontal || axes.vertical) {
            self.pending_touch = Some(PendingTouch { origin: position, axes, moved: false });
        } else if let Some(pending) = self.pending_touch {
            let direction = touch_drag_axis(pending.origin, position);
            let tap = phase == TouchPhase::Ended && !pending.moved && direction.is_none() && allow_tap;
            let child_drag = phase == TouchPhase::Moved
                && direction.is_some_and(|axis| !pending.axes.includes(axis))
                && self.focus_order.iter()
                    .find(|target| target.bounds.contains(pending.origin))
                    .is_some_and(|target| target.supports_touch_drag);
            if tap || child_drag {
                self.pending_touch = None;
                self.touch_emulating = true;
                result = result.merge(self.touch_pointer_event(
                    root, bounds, pending.origin, TouchPhase::Started, context,
                ));
                result = result.merge(self.touch_pointer_event(root, bounds, position, phase, context));
            } else if direction.is_some() {
                self.pending_touch = Some(PendingTouch { moved: true, ..pending });
            }
        } else if phase == TouchPhase::Started || self.touch_emulating {
            self.touch_emulating = true;
            result = result.merge(self.touch_pointer_event(root, bounds, position, phase, context));
        }
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.touch_pointer = None;
            self.touch_emulating = false;
            self.pending_touch = None;
        }
        result
    }

    fn touch_pointer_event(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        position: Point,
        phase: crate::platform::TouchPhase,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        use crate::platform::TouchPhase;
        let moved = self.dispatch(root, bounds, &PlatformEvent::PointerMoved {
            x: position.x, y: position.y,
        }, context);
        let state = match phase {
            TouchPhase::Started => ButtonState::Pressed,
            TouchPhase::Ended => ButtonState::Released,
            TouchPhase::Moved => return moved,
            TouchPhase::Cancelled => {
                return moved.merge(self.dispatch(root, bounds, &PlatformEvent::PointerLeft, context));
            }
        };
        moved.merge(self.dispatch(root, bounds, &PlatformEvent::PointerButton {
            button: PointerButton::Primary, state,
        }, context))
    }

    pub fn dispatch(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        event: &PlatformEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        // Keep repeats available to editors and navigation. Action controls can
        // ignore a repeated activation even if focus has moved since the press.
        context.repeated_activation = match event {
            PlatformEvent::KeyPressed { key: Key::Enter, .. } => {
                std::mem::replace(&mut self.enter_held, true)
            }
            PlatformEvent::KeyPressed { key: Key::Space, .. } => {
                std::mem::replace(&mut self.space_held, true)
            }
            _ => false,
        };
        match event {
            PlatformEvent::KeyReleased { key: Key::Enter, .. } => self.enter_held = false,
            PlatformEvent::KeyReleased { key: Key::Space, .. } => self.space_held = false,
            PlatformEvent::Focused(false) => {
                self.candidate_touch = None;
                self.enter_held = false;
                self.space_held = false;
            }
            _ => {}
        }
        if let PlatformEvent::Touch { id, phase, x, y } = event {
            return self.dispatch_touch(root, bounds, *id, *phase, Point::new(*x, *y), context);
        }
        let mut result = EventResult::Ignored;
        match event {
            PlatformEvent::ModifiersChanged { modifiers }
            | PlatformEvent::KeyPressed { modifiers, .. }
            | PlatformEvent::KeyReleased { modifiers, .. } => self.modifiers = *modifiers,
            PlatformEvent::Focused(false) => self.modifiers = KeyModifiers::default(),
            _ => {}
        }
        context.modifiers = self.modifiers;
        context.focus_visible = self.focus_visible;

        if matches!(event, PlatformEvent::Focused(false)
            | PlatformEvent::PointerButton { state: ButtonState::Pressed, .. }
            | PlatformEvent::KeyPressed { key: Key::Tab, .. })
        {
            self.focus_after_layout = None;
        }

        if let PlatformEvent::Focused(focused) = event {
            let activating = *focused && !self.window_focused;
            self.window_focused = *focused;
            if activating && self.focused.is_none() && !self.focus_scopes.is_empty() {
                // Native panels can paint their modal scope before the compositor
                // grants keyboard ownership and sends the activation event.
                self.focused = self.focus_order.first().copied();
                self.pending_focus_request = self.focused.is_some();
            }
            if !focused {
                self.touch_pointer = None;
                self.touch_emulating = false;
                self.pending_touch = None;
                self.pointer_position = None;
                self.focused = None;
                self.pending_focus_request = false;
            }
        }

        result = result.merge(self.deliver_pending_keyboard_focus(root, bounds, context));

        if let PlatformEvent::KeyPressed {
            key: Key::Tab,
            modifiers,
        } = event
        {
            // Give the focused control the first opportunity to consume Tab.
            // Multi-line editors use it as document input, while controls that
            // ignore it retain the normal keyboard focus traversal behavior.
            let tab_result = root.handle_event(
                bounds,
                &ViewEvent::KeyPressed {
                    key: Key::Tab,
                    modifiers: *modifiers,
                },
                context,
            );
            result = result.merge(tab_result);
            if tab_result.is_consumed() {
                return result;
            }

            self.focus_visible = true;
            context.focus_visible = true;
            result = result.merge(root.handle_event(
                bounds,
                &ViewEvent::FocusVisibilityChanged { visible: true },
                context,
            ));
            self.focused = self.next_focus(modifiers.shift());
            let previous = context.tab_target;
            context.tab_target = self.focused.map(|target| (target.node_index, target.bounds));
            let focus = self.deliver_keyboard_focus(root, bounds, context);
            context.tab_target = previous;
            return result.merge(focus);
        }

        let is_primary_press = matches!(
            event,
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
            }
        );

        if is_primary_press && let Some(position) = self.pointer_position {
            self.focus_visible = false;
            context.focus_visible = false;
            result = result.merge(root.handle_event(
                bounds,
                &ViewEvent::FocusVisibilityChanged { visible: false },
                context,
            ));
            if self.candidate_panel.is_some_and(|p| p.bounds.contains(position)) {
                return self.select_candidate(root, bounds, position, context);
            }
            let focus_result = root.handle_event(
                bounds,
                &ViewEvent::PointerFocusRequested { position },
                context,
            );
            result = result.merge(focus_result);
            if context.take_pointer_press_interception() {
                return result;
            }
            self.focused = self.focus_order.iter().copied()
                .find(|target| target.bounds.contains(position));
            result = result.merge(self.deliver_keyboard_focus(root, bounds, context));
        }

        let Some(view_event) = self.convert_event(event) else {
            return result;
        };

        // Key events reach sibling views too. Scope keyboard scrolling to the
        // current focus for this dispatch, including callers that reuse a context.
        let previous_target = context.keyboard_target;
        if matches!(view_event, ViewEvent::KeyPressed { .. }) {
            context.keyboard_target = self.command_target();
        }
        result = result.merge(root.handle_event(bounds, &view_event, context));
        context.keyboard_target = previous_target;

        if let Some(identity) = context.focus_after_layout.take() {
            self.focus_after_layout = Some(identity);
            // Typeahead explicitly requests a different control after layout.
            // Text entry that leaves focus in the editor never takes this path.
            if !self.focus_visible && matches!(
                event,
                PlatformEvent::KeyPressed { .. }
                    | PlatformEvent::TextInput { .. }
                    | PlatformEvent::ArrowLeft
                    | PlatformEvent::ArrowRight
                    | PlatformEvent::Home
                    | PlatformEvent::End
            ) {
                self.focus_visible = true;
                context.focus_visible = true;
                result = result.merge(root.handle_event(
                    bounds,
                    &ViewEvent::FocusVisibilityChanged { visible: true },
                    context,
                ));
            }
        }

        if let Some(requested) = context.keyboard_focus_request.take() {
            self.focus_after_layout = None;
            let target = self.focus_order.iter().copied().find(|target| match requested {
                KeyboardFocusRequest::Bounds(bounds) => target.bounds == bounds,
                KeyboardFocusRequest::Identity(identity) => target.identity == Some(identity),
                KeyboardFocusRequest::Clear => false,
            });
            // A keyboard navigation action that moves control focus takes over
            // from pointer modality. Caret navigation and ordinary typing do not.
            if target.is_some() && !self.focus_visible && matches!(
                event,
                PlatformEvent::ArrowLeft
                    | PlatformEvent::ArrowRight
                    | PlatformEvent::Home
                    | PlatformEvent::End
                    | PlatformEvent::KeyPressed {
                        key: Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                            | Key::Home | Key::End | Key::PageUp | Key::PageDown,
                        ..
                    }
            ) {
                self.focus_visible = true;
                context.focus_visible = true;
                result = result.merge(root.handle_event(
                    bounds,
                    &ViewEvent::FocusVisibilityChanged { visible: true },
                    context,
                ));
            }
            self.focused = target;
            result = result.merge(self.deliver_keyboard_focus(root, bounds, context));
        }

        result
    }

    /// Routes a command through the branch containing keyboard focus. Views
    /// on that branch receive it from the deepest descendant back outward.
    pub fn dispatch_command(
        &mut self,
        root: &dyn View,
        bounds: Rect,
        command: CommandId,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let target = self.command_target();
        root.handle_event(bounds, &ViewEvent::Command { command, target }, context)
    }

    fn convert_event(&mut self, event: &PlatformEvent) -> Option<ViewEvent> {
        match event {
            PlatformEvent::PointerMoved { x, y } => {
                let position = Point::new(*x, *y);

                self.pointer_position = Some(position);

                Some(ViewEvent::PointerMoved { position })
            }

            PlatformEvent::PointerButton { button, state } => {
                let position = self.pointer_position?;

                match state {
                    ButtonState::Pressed => Some(ViewEvent::PointerPressed {
                        position,
                        button: *button,
                    }),

                    ButtonState::Released => Some(ViewEvent::PointerReleased {
                        position,
                        button: *button,
                    }),
                }
            }

            PlatformEvent::PointerLeft => {
                self.pointer_position = None;

                Some(ViewEvent::PointerLeft)
            }

            PlatformEvent::KeyPressed { key, modifiers } => Some(ViewEvent::KeyPressed {
                key: *key,
                modifiers: *modifiers,
            }),
            PlatformEvent::KeyReleased { key, modifiers } => Some(ViewEvent::KeyReleased {
                key: *key,
                modifiers: *modifiers,
            }),

            PlatformEvent::Scroll { delta_x, delta_y } => {
                let position = self.pointer_position?;

                Some(ViewEvent::Scroll {
                    position,
                    delta_x: *delta_x,
                    delta_y: *delta_y,
                })
            }

            PlatformEvent::Focused(focused) => Some(ViewEvent::FocusChanged { focused: *focused }),

            PlatformEvent::ContextMenuResult {
                request_id,
                command_id,
            } => Some(ViewEvent::ContextMenuResult {
                request_id: *request_id,
                command_id: *command_id,
            }),

            PlatformEvent::ModifiersChanged { modifiers } => Some(ViewEvent::ModifiersChanged {
                modifiers: *modifiers,
            }),
            PlatformEvent::TextInput { text } => Some(ViewEvent::TextInput { text: text.clone() }),
            PlatformEvent::FileHovered { path } => Some(ViewEvent::FileDragEntered {
                path: path.clone(),
                position: self.pointer_position,
            }),
            PlatformEvent::FileHoverCancelled => Some(ViewEvent::FileDragExited),
            PlatformEvent::FileDropped { path } => Some(ViewEvent::FileDropped {
                path: path.clone(),
                position: self.pointer_position,
            }),
            PlatformEvent::Backspace => Some(ViewEvent::Backspace),
            PlatformEvent::Delete => Some(ViewEvent::Delete),
            PlatformEvent::ArrowLeft => Some(ViewEvent::ArrowLeft),
            PlatformEvent::ArrowRight => Some(ViewEvent::ArrowRight),
            PlatformEvent::Home => Some(ViewEvent::Home),
            PlatformEvent::End => Some(ViewEvent::End),

            PlatformEvent::SelectLeft => Some(ViewEvent::SelectLeft),
            PlatformEvent::SelectRight => Some(ViewEvent::SelectRight),
            PlatformEvent::SelectHome => Some(ViewEvent::SelectHome),
            PlatformEvent::SelectEnd => Some(ViewEvent::SelectEnd),
            PlatformEvent::SelectAll => Some(ViewEvent::SelectAll),

            PlatformEvent::Resumed { .. }
            | PlatformEvent::EnvironmentChanged { .. }
            | PlatformEvent::Touch { .. }
            | PlatformEvent::Resized { .. }
            | PlatformEvent::ScaleFactorChanged { .. }
            | PlatformEvent::RedrawRequested
            | PlatformEvent::CloseRequested => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{EventContext, EventDispatcher, EventResult, ViewEvent};
    use crate::accessibility::{AccessibilityNode, AccessibilityRole};
    use crate::command::{CommandStatus, standard as commands};
    use crate::geometry::Rect;
    use crate::platform::{ButtonState, PlatformEvent, PointerButton};
    use crate::theme::Theme;
    use crate::typography::TextMeasurer;
    use crate::view::{PaintContext, View};
    use std::cell::Cell;

    #[test]
    fn selection_ignores_held_activation_keys_until_release() {
        use crate::components::{Checkbox, Switch};
        use crate::platform::{Key, KeyModifiers};
        use crate::state::State;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for key in [Key::Space, Key::Enter] {
                let checkbox_value = State::new(false);
                let switch_value = State::new(false);
                let controls: [(Box<dyn View>, &State<bool>, AccessibilityRole); 2] = [
                    (
                        Box::new(Checkbox::new(checkbox_value.binding()).label("Show hidden files")),
                        &checkbox_value,
                        AccessibilityRole::Checkbox,
                    ),
                    (
                        Box::new(Switch::new(switch_value.binding()).label("Reduce motion")),
                        &switch_value,
                        AccessibilityRole::Switch,
                    ),
                ];
                for (control, value, role) in controls {
                    let bounds = Rect::new(0.0, 0.0, 260.0, 48.0);
                    let mut node = AccessibilityNode::new(role, bounds);
                    node.focusable = true;
                    let mut dispatcher = EventDispatcher::new();
                    dispatcher.set_accessibility_nodes(&[node]);
                    let mut measurer = TextMeasurer::new();
                    let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
                    let modifiers = KeyModifiers::default();
                    let press = PlatformEvent::KeyPressed { key, modifiers };
                    let release = PlatformEvent::KeyReleased { key, modifiers };
                    let tab = PlatformEvent::KeyPressed { key: Key::Tab, modifiers };
                    let mut dispatch = |event: &PlatformEvent| {
                        dispatcher.dispatch(control.as_ref(), bounds, event, &mut context)
                    };

                    dispatch(&PlatformEvent::Focused(true));
                    dispatch(&tab);
                    assert!(dispatch(&press).is_consumed(), "{role:?}, {key:?}");
                    assert!(value.get(), "{role:?}, {key:?} must activate on the first press");
                    assert!(dispatch(&press).is_consumed(), "{role:?}, repeated {key:?}");
                    assert!(value.get(), "{role:?}, held {key:?} must not change the value");
                    dispatch(&release);
                    dispatch(&press);
                    assert!(!value.get(), "{role:?}, {key:?} must work after release");
                    dispatch(&PlatformEvent::Focused(false));
                    dispatch(&PlatformEvent::Focused(true));
                    dispatch(&tab);
                    dispatch(&press);
                    assert!(value.get(), "{role:?}, focus loss must clear held keys");
                }
            }
        }
    }

    #[test]
    fn touch_cancellation_never_clicks_and_secondary_contacts_do_not_emulate_a_mouse() {
        use crate::platform::TouchPhase;
        struct Recorder(std::cell::RefCell<Vec<ViewEvent>>);
        impl View for Recorder {
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                event: &ViewEvent,
                _: &mut EventContext<'_>,
            ) -> EventResult {
                self.0.borrow_mut().push(event.clone());
                EventResult::Ignored
            }
        }
        let root = Recorder(Default::default());
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let mut dispatcher = EventDispatcher::new();
        let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
        for (id, phase) in [
            (1, TouchPhase::Started),
            (2, TouchPhase::Started),
            (2, TouchPhase::Ended),
            (1, TouchPhase::Cancelled),
        ] {
            dispatcher.dispatch(
                &root,
                bounds,
                &PlatformEvent::Touch {
                    id,
                    phase,
                    x: 50.0,
                    y: 50.0,
                },
                &mut context,
            );
        }
        let events = root.0.borrow();
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, ViewEvent::Touch { .. }))
                .count(),
            4
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, ViewEvent::PointerPressed { .. }))
                .count(),
            1
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ViewEvent::PointerReleased { .. }))
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, ViewEvent::PointerLeft))
        );
    }

    #[test]
    fn claiming_a_touch_gesture_cancels_the_previous_control_press() {
        use crate::platform::TouchPhase;
        struct Recognizer(std::cell::RefCell<Vec<ViewEvent>>);
        impl View for Recognizer {
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                event: &ViewEvent,
                _: &mut EventContext<'_>,
            ) -> EventResult {
                self.0.borrow_mut().push(event.clone());
                if matches!(
                    event,
                    ViewEvent::Touch {
                        phase: TouchPhase::Moved | TouchPhase::Ended,
                        ..
                    }
                ) {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
        }
        let root = Recognizer(Default::default());
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let mut dispatcher = EventDispatcher::new();
        let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
        for phase in [TouchPhase::Started, TouchPhase::Moved, TouchPhase::Ended] {
            dispatcher.dispatch(
                &root,
                bounds,
                &PlatformEvent::Touch {
                    id: 7,
                    phase,
                    x: 50.0,
                    y: 50.0,
                },
                &mut context,
            );
        }
        let events = root.0.borrow();
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, ViewEvent::PointerPressed { .. }))
                .count(),
            1
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, ViewEvent::PointerLeft))
                .count(),
            1
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ViewEvent::PointerReleased { .. }))
        );
    }

    #[test]
    fn pointer_context_retains_modifiers_and_clears_them_on_focus_loss() {
        struct Probe(Cell<u8>);
        impl View for Probe {
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                event: &ViewEvent,
                context: &mut EventContext<'_>,
            ) -> EventResult {
                if matches!(event, ViewEvent::PointerPressed { .. }) {
                    self.0.set(context.modifiers().bits());
                }
                EventResult::Ignored
            }
        }
        let probe = Probe(Cell::new(0));
        let theme = Theme::LIGHT;
        let mut measure = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut measure);
        let mut dispatcher = EventDispatcher::new();
        let bounds = Rect::new(0., 0., 400., 300.);
        let modifiers = crate::platform::KeyModifiers::from_bits(
            crate::platform::KeyModifiers::CONTROL | crate::platform::KeyModifiers::SHIFT,
        );
        dispatcher.dispatch(
            &probe,
            bounds,
            &PlatformEvent::ModifiersChanged { modifiers },
            &mut context,
        );
        dispatcher.dispatch(
            &probe,
            bounds,
            &PlatformEvent::PointerMoved { x: 10., y: 10. },
            &mut context,
        );
        dispatcher.dispatch(
            &probe,
            bounds,
            &PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
            },
            &mut context,
        );
        assert_eq!(probe.0.get(), modifiers.bits());
        dispatcher.dispatch(&probe, bounds, &PlatformEvent::Focused(false), &mut context);
        dispatcher.dispatch(
            &probe,
            bounds,
            &PlatformEvent::PointerMoved { x: 10., y: 10. },
            &mut context,
        );
        dispatcher.dispatch(
            &probe,
            bounds,
            &PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
            },
            &mut context,
        );
        assert_eq!(probe.0.get(), 0);
    }

    #[test]
    fn pointer_focus_keeps_keyboard_input_without_showing_keyboard_focus_ring() {
        struct FocusRecorder(Cell<(bool, bool)>);
        impl View for FocusRecorder {
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                event: &ViewEvent,
                context: &mut EventContext<'_>,
            ) -> EventResult {
                if let ViewEvent::KeyboardFocusRequested { bounds } = event {
                    self.0.set((bounds.is_some(), context.focus_visible()));
                }
                EventResult::Ignored
            }
        }
        let root = FocusRecorder(Cell::new((false, false)));
        let bounds = Rect::new(0.0, 0.0, 100.0, 40.0);
        let mut node = AccessibilityNode::new(AccessibilityRole::Button, bounds);
        node.focusable = true;
        let mut dispatcher = EventDispatcher::new();
        dispatcher.set_accessibility_nodes(&[node]);
        let theme = Theme::current();
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
        for event in [
            PlatformEvent::Focused(true),
            PlatformEvent::PointerMoved { x: 20.0, y: 20.0 },
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
            },
        ] {
            dispatcher.dispatch(&root, bounds, &event, &mut context);
        }
        assert_eq!(root.0.get(), (true, false));
        dispatcher.dispatch(
            &root,
            bounds,
            &PlatformEvent::KeyPressed {
                key: crate::platform::Key::Tab,
                modifiers: crate::platform::KeyModifiers::default(),
            },
            &mut context,
        );
        assert_eq!(root.0.get(), (true, true));
    }

    struct PointerRecorder {
        presses: Cell<usize>,
    }

    impl View for PointerRecorder {
        fn paint(&self, _bounds: Rect, _context: &mut PaintContext<'_>) {}

        fn handle_event(
            &self,
            _bounds: Rect,
            event: &ViewEvent,
            _context: &mut EventContext<'_>,
        ) -> EventResult {
            match event {
                ViewEvent::PointerFocusRequested { .. } => EventResult::Consumed,
                ViewEvent::PointerPressed { .. } => {
                    self.presses.set(self.presses.get() + 1);
                    EventResult::Consumed
                }
                _ => EventResult::Ignored,
            }
        }
    }

    #[test]
    fn startup_does_not_assign_keyboard_focus_to_the_first_control() {
        let bounds = Rect::new(12.0, 24.0, 320.0, 200.0);
        let mut editor = AccessibilityNode::new(AccessibilityRole::TextField, bounds);
        editor.focusable = true;

        let mut dispatcher = EventDispatcher::new();
        dispatcher.window_focused = true;
        dispatcher.set_accessibility_nodes(&[editor]);

        assert_eq!(dispatcher.focused.map(|target| target.bounds), None);
        assert!(!dispatcher.pending_focus_request);
    }

    #[test]
    fn command_validation_prefers_the_focused_descendant() {
        let outer = Rect::new(0.0, 0.0, 400.0, 300.0);
        let focused = Rect::new(20.0, 30.0, 100.0, 40.0);
        let statuses = [
            CommandStatus::new(commands::SAVE, focused, false),
            CommandStatus::new(commands::SAVE, outer, true),
        ];
        let theme = Theme::LIGHT;
        let mut measurer = TextMeasurer::new();
        let mut context = super::EventContext::new(&theme, &theme.typography, &mut measurer);
        context.set_command_context(&statuses, Some(crate::geometry::Point::new(50.0, 50.0)));

        assert_eq!(context.command_status(commands::SAVE), Some(&statuses[0]));
    }

    #[test]
    fn later_controls_do_not_acquire_initial_focus() {
        let bounds = Rect::new(0.0, 0.0, 240.0, 160.0);
        let mut editor = AccessibilityNode::new(AccessibilityRole::TextField, bounds);
        editor.focusable = true;

        let mut dispatcher = EventDispatcher::new();
        dispatcher.window_focused = true;
        dispatcher.set_accessibility_nodes(&[]);
        assert!(!dispatcher.pending_focus_request);

        dispatcher.set_accessibility_nodes(&[editor]);
        assert!(!dispatcher.pending_focus_request);
    }

    #[test]
    fn unfocused_window_does_not_focus_its_first_control() {
        let bounds = Rect::new(8.0, 8.0, 120.0, 32.0);
        let mut button = AccessibilityNode::new(AccessibilityRole::Button, bounds);
        button.focusable = true;

        let mut dispatcher = EventDispatcher::new();
        dispatcher.set_accessibility_nodes(&[button]);

        assert_eq!(dispatcher.focused.map(|target| target.bounds), None);
        assert!(!dispatcher.pending_focus_request);
    }

    #[test]
    fn pointer_focus_preflight_does_not_swallow_regular_clicks() {
        let root = PointerRecorder {
            presses: Cell::new(0),
        };
        let bounds = Rect::new(0.0, 0.0, 300.0, 200.0);
        let theme = Theme::LIGHT;
        let mut measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
        let mut dispatcher = EventDispatcher::new();

        dispatcher.dispatch(
            &root,
            bounds,
            &PlatformEvent::PointerMoved { x: 40.0, y: 50.0 },
            &mut context,
        );
        dispatcher.dispatch(
            &root,
            bounds,
            &PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
            },
            &mut context,
        );

        assert_eq!(root.presses.get(), 1);
    }
}

#[cfg(test)]
mod focus_modality_regressions {
    use super::*;
    use std::cell::Cell;
    struct Probe {
        visible: Cell<bool>,
        consume_tab: bool,
        navigate_to: Option<Rect>,
    }
    impl View for Probe {
        fn paint(&self, _: Rect, _: &mut crate::view::PaintContext<'_>) {}
        fn handle_event(&self, _: Rect, e: &ViewEvent, context: &mut EventContext<'_>) -> EventResult {
            if let ViewEvent::FocusVisibilityChanged { visible } = e {
                self.visible.set(*visible);
            }
            if matches!(e, ViewEvent::ArrowRight) && let Some(target) = self.navigate_to {
                context.request_keyboard_focus(target);
                return EventResult::Consumed;
            }
            if self.consume_tab && matches!(e, ViewEvent::KeyPressed { key: Key::Tab, .. }) {
                EventResult::Consumed
            } else {
                EventResult::Ignored
            }
        }
    }
    #[test]
    fn navigating_to_another_control_restores_keyboard_focus_visibility_after_clicking() {
        let theme = crate::theme::Theme::LIGHT;
        let mut text = crate::typography::TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0., 0., 300., 100.);
        let first = Rect::new(10., 10., 90., 32.);
        let second = Rect::new(110., 10., 90., 32.);
        let node = |bounds| {
            let mut node = crate::accessibility::AccessibilityNode::new(
                crate::accessibility::AccessibilityRole::Button, bounds);
            node.focusable = true;
            node
        };
        let mut dispatcher = EventDispatcher::new();
        let probe = Probe { visible: Cell::new(false), consume_tab: false, navigate_to: Some(second) };
        dispatcher.dispatch(&probe, bounds, &PlatformEvent::Focused(true), &mut cx);
        dispatcher.set_accessibility_nodes(&[node(first), node(second)]);
        dispatcher.dispatch(&probe, bounds, &PlatformEvent::PointerMoved { x: 20., y: 20. }, &mut cx);
        dispatcher.dispatch(&probe, bounds, &PlatformEvent::PointerButton {
            button: PointerButton::Primary, state: ButtonState::Pressed,
        }, &mut cx);
        assert_eq!(dispatcher.focused.map(|target| target.bounds), Some(first));
        assert!(!probe.visible.get());

        dispatcher.dispatch(&probe, bounds, &PlatformEvent::ArrowRight, &mut cx);
        assert_eq!(dispatcher.focused.map(|target| target.bounds), Some(second));
        assert!(probe.visible.get());
        assert!(cx.focus_visible());
    }

    #[test]
    fn typeahead_reveals_focus_only_when_it_requests_a_target_after_layout() {
        struct Typeahead(Option<AccessibilityIdentity>);
        impl View for Typeahead {
            fn paint(&self, _: Rect, _: &mut crate::view::PaintContext<'_>) {}

            fn handle_event(&self, _: Rect, event: &ViewEvent, context: &mut EventContext<'_>) -> EventResult {
                if matches!(event, ViewEvent::TextInput { .. })
                    && let Some(target) = self.0
                {
                    context.request_keyboard_focus_after_layout(target);
                    return EventResult::Consumed;
                }
                EventResult::Ignored
            }
        }

        let theme = crate::theme::Theme::LIGHT;
        let mut text = crate::typography::TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let mut dispatcher = EventDispatcher::new();
        let bounds = Rect::new(0.0, 0.0, 100.0, 40.0);
        let input = PlatformEvent::TextInput { text: "z".into() };

        dispatcher.dispatch(&Typeahead(None), bounds, &input, &mut context);
        assert!(!context.focus_visible(), "ordinary typing must not reveal unrelated focus");

        let destination = AccessibilityIdentity::default();
        dispatcher.dispatch(&Typeahead(Some(destination)), bounds, &input, &mut context);
        assert!(context.focus_visible(), "typeahead must reveal the keyboard target");
        assert_eq!(dispatcher.focus_after_layout, Some(destination));
    }

    #[test]
    fn typing_shortcuts_and_editor_tabs_do_not_show_unrelated_focus_rings() {
        let theme = crate::theme::Theme::LIGHT;
        let mut text = crate::typography::TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let b = Rect::new(0., 0., 100., 40.);
        let p = Probe {
            visible: Cell::new(false),
            consume_tab: true,
            navigate_to: None,
        };
        let mut d = EventDispatcher::new();
        for (key, modifiers) in [
            (Key::Character('a'), KeyModifiers::default()),
            (
                Key::Character('t'),
                KeyModifiers::from_bits(KeyModifiers::CONTROL | KeyModifiers::SHIFT),
            ),
            (Key::Tab, KeyModifiers::default()),
        ] {
            d.dispatch(
                &p,
                b,
                &PlatformEvent::KeyPressed { key, modifiers },
                &mut cx,
            );
            assert!(!p.visible.get());
            assert!(!cx.focus_visible());
        }
        let p = Probe {
            visible: Cell::new(false),
            consume_tab: false,
            navigate_to: None,
        };
        d.dispatch(
            &p,
            b,
            &PlatformEvent::KeyPressed {
                key: Key::Tab,
                modifiers: KeyModifiers::default(),
            },
            &mut cx,
        );
        assert!(p.visible.get());
        assert!(cx.focus_visible());
    }
}

#[cfg(test)]
mod unfocused_state_tests {
    use super::*;
    use crate::accessibility::AccessibilityRole;
    use crate::{
        components::TextField, components::TextFieldInteractionState, draw_command::DisplayList,
        theme::Theme, typography::TextMeasurer, view::PaintContext,
    };
    #[test]
    fn clicking_blank_space_clears_a_real_text_field_across_repaint_and_activation() {
        let state = TextFieldInteractionState::new();
        let field = TextField::with_interaction(state.clone());
        let theme = Theme::LIGHT;
        let bounds = Rect::new(0., 0., 300., 200.);
        let control = Rect::new(0., 0., 200., 32.);
        let mut text = TextMeasurer::new();
        let mut nodes = vec![];
        let mut list = DisplayList::new();
        field.paint(
            control,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        struct Root<'a>(&'a TextField, Rect);
        impl View for Root<'_> {
            fn paint(&self, _: Rect, _: &mut PaintContext<'_>) {}
            fn handle_event(
                &self,
                _: Rect,
                e: &ViewEvent,
                c: &mut EventContext<'_>,
            ) -> EventResult {
                self.0.handle_event(self.1, e, c)
            }
        }
        let root = Root(&field, control);
        let mut d = EventDispatcher::new();
        d.set_accessibility_nodes(&nodes);
        let mut c = EventContext::new(&theme, &theme.typography, &mut text);
        d.dispatch(&root, bounds, &PlatformEvent::Focused(true), &mut c);
        d.set_accessibility_nodes(&nodes);
        assert!(!state.is_focused());
        for (x, y) in [(10., 10.), (250., 150.)] {
            d.dispatch(&root, bounds, &PlatformEvent::PointerMoved { x, y }, &mut c);
            d.dispatch(
                &root,
                bounds,
                &PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Pressed,
                },
                &mut c,
            );
            d.dispatch(
                &root,
                bounds,
                &PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Released,
                },
                &mut c,
            );
            assert_eq!(state.is_focused(), x < 200.);
            if x < 200. {
                d.dispatch(
                    &root,
                    bounds,
                    &PlatformEvent::TextInput {
                        text: "kept".into(),
                    },
                    &mut c,
                );
                assert_eq!(state.value(), "kept");
            }
        }
        d.set_accessibility_nodes(&nodes);
        d.dispatch(
            &root,
            bounds,
            &PlatformEvent::TextInput {
                text: "must not type".into(),
            },
            &mut c,
        );
        assert_eq!(state.value(), "kept");
        assert_eq!(d.focused.map(|target| target.bounds), None);
        assert!(!state.is_focused());
        d.dispatch(&root, bounds, &PlatformEvent::Focused(false), &mut c);
        d.dispatch(&root, bounds, &PlatformEvent::Focused(true), &mut c);
        d.set_accessibility_nodes(&nodes);
        assert_eq!(d.focused.map(|target| target.bounds), None);
        d.dispatch(
            &root,
            bounds,
            &PlatformEvent::KeyPressed {
                key: Key::Tab,
                modifiers: KeyModifiers::default(),
            },
            &mut c,
        );
        assert_eq!(d.focused.map(|target| target.bounds), Some(control));
        assert!(state.is_focused());
    }
    #[test]
    fn replacing_a_dialog_page_at_the_same_bounds_focuses_its_first_control() {
        let bounds = Rect::new(0., 0., 500., 400.);
        let mut page = AccessibilityNode::new(AccessibilityRole::Dialog, bounds);
        page.focus_scope = true;
        page.identity = Some(Default::default());
        let mut doc = AccessibilityNode::new(AccessibilityRole::TextField, bounds);
        doc.focusable = true;
        doc.identity = Some(Default::default());
        let mut next = AccessibilityNode::new(AccessibilityRole::Button, Rect::new(0., 360., 100., 30.));
        next.focusable = true;
        next.identity = Some(Default::default());
        let mut d = EventDispatcher::new();
        d.window_focused = true;
        d.set_accessibility_nodes(&[page.clone(), doc.clone(), next.clone()]);
        d.focused = Some(FocusTarget::from((2, &next)));
        page.bounds.size.height += 10.;
        d.set_accessibility_nodes(&[page.clone(), doc.clone(), next.clone()]);
        assert_eq!(d.focused.unwrap().identity, next.identity);
        page.identity = Some(Default::default());
        d.set_accessibility_nodes(&[page, doc.clone(), next]);
        assert_eq!(d.focused.unwrap().identity, doc.identity);
    }

    #[test]
    fn disappearing_control_and_modal_restore_do_not_focus_an_unrelated_control() {
        let a = Rect::new(0., 0., 100., 30.);
        let b = Rect::new(0., 40., 100., 30.);
        let mut first = AccessibilityNode::new(AccessibilityRole::Button, a);
        first.focusable = true;
        let mut second = AccessibilityNode::new(AccessibilityRole::Button, b);
        second.focusable = true;
        let mut d = EventDispatcher::new();
        d.window_focused = true;
        d.focused = Some(FocusTarget { node_index: 0, bounds: a, identity: None, supports_touch_drag: false });
        d.set_accessibility_nodes(&[second.clone()]);
        assert_eq!(d.focused.map(|target| target.bounds), None);
        assert!(d.pending_focus_request);
        let mut scope =
            AccessibilityNode::new(AccessibilityRole::Dialog, Rect::new(0., 0., 200., 200.));
        scope.focus_scope = true;
        d.set_accessibility_nodes(&[scope, second.clone()]);
        assert_eq!(d.focused.map(|target| target.bounds), Some(b));
        d.set_accessibility_nodes(&[first, second]);
        assert_eq!(d.focused.map(|target| target.bounds), None);
        assert!(d.pending_focus_request);
    }
}

#[cfg(test)]
mod identified_focus_tests {
    use super::*;

    struct FocusRecorder(std::cell::Cell<Option<AccessibilityIdentity>>);

    impl View for FocusRecorder {
        fn measure(
            &self,
            constraints: crate::view::Constraints,
            _: &mut crate::view::MeasureContext<'_>,
        ) -> crate::geometry::Size {
            constraints.maximum
        }

        fn paint(&self, _: Rect, _: &mut crate::view::PaintContext<'_>) {}

        fn handle_event(
            &self,
            _: Rect,
            event: &ViewEvent,
            context: &mut EventContext<'_>,
        ) -> EventResult {
            if matches!(event, ViewEvent::KeyboardFocusRequested { .. }) {
                self.0.set(context.keyboard_focus_identity());
            }
            EventResult::Ignored
        }
    }

    #[test]
    fn a_modal_drawn_before_window_activation_focuses_its_first_control() {
        let bounds = Rect::new(0.0, 0.0, 300.0, 200.0);
        let mut scope = AccessibilityNode::new(crate::accessibility::AccessibilityRole::Dialog, bounds);
        scope.focus_scope = true;
        let mut search = AccessibilityNode::new(
            crate::accessibility::AccessibilityRole::TextField, Rect::new(10.0, 10.0, 100.0, 30.0));
        search.focusable = true;
        search.identity = Some(AccessibilityIdentity::default());
        let mut item = AccessibilityNode::new(
            crate::accessibility::AccessibilityRole::Button, Rect::new(10.0, 60.0, 72.0, 72.0));
        item.focusable = true;
        item.identity = Some(AccessibilityIdentity::default());
        let mut dispatcher = EventDispatcher::new();
        dispatcher.set_accessibility_nodes(&[scope, search.clone(), item.clone()]);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let view = FocusRecorder(std::cell::Cell::new(None));
        assert_eq!(dispatcher.focused, None);

        dispatcher.dispatch(&view, bounds, &PlatformEvent::Focused(true), &mut context);
        assert_eq!(view.0.get(), search.identity, "activation must focus the modal's first control");
        assert!(!context.focus_visible());
        dispatcher.dispatch(&view, bounds, &PlatformEvent::KeyPressed {
            key: Key::Tab, modifiers: KeyModifiers::default(),
        }, &mut context);
        assert_eq!(view.0.get(), item.identity);
        assert!(context.focus_visible());

        // Reaffirming activation must not return focus to the search field.
        dispatcher.dispatch(&view, bounds, &PlatformEvent::Focused(true), &mut context);
        assert_eq!(view.0.get(), item.identity);
    }

    #[test]
    fn tab_delivery_keeps_independent_identified_controls_at_the_same_bounds() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 40.0);
        let mut first = AccessibilityNode::new(crate::accessibility::AccessibilityRole::Slider, bounds);
        first.focusable = true;
        first.identity = Some(AccessibilityIdentity::Interaction(101));
        let mut second = first.clone();
        second.identity = Some(AccessibilityIdentity::Interaction(102));
        let mut dispatcher = EventDispatcher::new();
        dispatcher.window_focused = true;
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let view = FocusRecorder(std::cell::Cell::new(None));
        let tab = PlatformEvent::KeyPressed { key: Key::Tab, modifiers: KeyModifiers::default() };
        for expected in [first.identity, second.identity, first.identity] {
            dispatcher.set_accessibility_nodes(&[first.clone(), second.clone()]);
            dispatcher.dispatch(&view, bounds, &tab, &mut context);
            assert_eq!(view.0.get(), expected);
            assert_eq!(context.keyboard_focus_identity(), None);
        }
    }

    #[test]
    fn focused_identity_follows_reorder_and_is_not_transferred_to_a_replacement() {
        let a = Rect::new(0.0, 0.0, 100.0, 40.0);
        let b = Rect::new(100.0, 0.0, 100.0, 40.0);
        let mut first =
            AccessibilityNode::new(crate::accessibility::AccessibilityRole::TextField, a);
        first.identity =
            Some(crate::accessibility::AccessibilityIdentity::Component { id: 1, element: 0 });
        first.focusable = true;
        let mut second = first.clone();
        second.identity =
            Some(crate::accessibility::AccessibilityIdentity::Component { id: 2, element: 0 });
        second.bounds = b;
        let mut d = EventDispatcher::new();
        d.window_focused = true;
        d.focused = Some(FocusTarget { node_index: 0, bounds: a, identity: first.identity, supports_touch_drag: false });
        first.bounds = b;
        second.bounds = a;
        d.set_accessibility_nodes(&[first, second.clone()]);
        assert_eq!(d.focused.map(|target| target.bounds), Some(b));
        assert_eq!(
            d.focused.and_then(|target| target.identity),
            Some(crate::accessibility::AccessibilityIdentity::Component { id: 1, element: 0 })
        );
        second.bounds = b;
        d.set_accessibility_nodes(&[second]);
        assert_eq!(d.focused.map(|target| target.bounds), None);
        assert_eq!(d.focused.and_then(|target| target.identity), None);
    }

    #[test]
    fn deferred_focus_resolves_newly_visible_rows_without_crossing_dialog_scopes() {
        use crate::accessibility::{AccessibilityIdentity, AccessibilityRole};
        let mut dispatcher = EventDispatcher::new();
        dispatcher.window_focused = true;
        let old = Rect::new(0.0, 0.0, 150.0, 20.0);
        let new = Rect::new(0.0, 90.0, 150.0, 20.0);
        let mut first = AccessibilityNode::new(AccessibilityRole::Button, old);
        first.focusable = true;
        first.enabled = true;
        first.identity = Some(AccessibilityIdentity::Interaction(41));
        let mut next = first.clone();
        next.bounds = new;
        next.identity = Some(AccessibilityIdentity::Interaction(42));
        dispatcher.set_accessibility_nodes(&[first.clone()]);
        dispatcher.focused = Some(FocusTarget::from((0, &first)));
        dispatcher.focus_after_layout = next.identity;
        dispatcher.set_accessibility_nodes(&[next.clone()]);
        assert_eq!(dispatcher.focused.map(|target| target.bounds), Some(new));
        assert!(dispatcher.pending_focus_request);

        let mut dialog = AccessibilityNode::new(AccessibilityRole::Dialog, Rect::new(10.0, 10.0, 100.0, 100.0));
        dialog.focus_scope = true;
        dispatcher.focus_after_layout = next.identity;
        dispatcher.set_accessibility_nodes(&[next, dialog, first]);
        assert_eq!(dispatcher.focused.map(|target| target.bounds), Some(old));
        assert_eq!(dispatcher.focus_after_layout, None);
    }

}

use crate::accessibility::AccessibilityNode;
use crate::command::CommandStatus;
use crate::draw_command::{DisplayList, PaintTransform};
use crate::event::{EventContext, EventResult, RedrawRequest, ViewEvent};
use crate::event::CandidatePanel;
use crate::geometry::{Rect, Size};
use crate::theme::Theme;
use crate::typography::{TextMeasurer, Typography};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constraints {
    pub minimum: Size,
    pub maximum: Size,
}

impl Constraints {
    pub fn new(minimum: Size, maximum: Size) -> Self {
        Self { minimum, maximum }
    }

    pub fn loose(maximum: Size) -> Self {
        Self {
            minimum: Size::new(0.0, 0.0),
            maximum,
        }
    }

    pub fn constrain(self, size: Size) -> Size {
        let minimum_width = sanitize_minimum(self.minimum.width);
        let minimum_height = sanitize_minimum(self.minimum.height);
        let maximum_width = sanitize_maximum(self.maximum.width).max(minimum_width);
        let maximum_height = sanitize_maximum(self.maximum.height).max(minimum_height);

        Size::new(
            sanitize_minimum(size.width).clamp(minimum_width, maximum_width),
            sanitize_minimum(size.height).clamp(minimum_height, maximum_height),
        )
    }
}

fn sanitize_minimum(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn sanitize_maximum(value: f32) -> f32 {
    if value == f32::INFINITY {
        f32::INFINITY
    } else if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

pub struct MeasureContext<'a> {
    pub theme: &'a Theme,
    pub typography: &'a Typography,
    pub text_measurer: &'a mut TextMeasurer,
}

pub struct PaintContext<'a> {
    environment: crate::environment::WindowEnvironment,
    pub display_list: &'a mut DisplayList,
    pub theme: &'a Theme,
    pub typography: &'a Typography,
    pub text_measurer: &'a mut TextMeasurer,
    redraw_schedule: Option<&'a mut RedrawSchedule>,
    accessibility_nodes: Option<&'a mut Vec<AccessibilityNode>>,
    command_statuses: Option<&'a mut Vec<CommandStatus>>,
    candidate_overlay: Option<(std::ops::Range<usize>, CandidatePanel)>,
    viewport_bounds: Option<Rect>,
    window_content: Option<(Rect, usize)>,
    scale_factor: f64,
    inherited_corner_radii: Vec<f32>,
    list_row_edges: Option<(bool, bool)>,
    control_foreground: Option<crate::theme::Color>,
    control_surface: crate::theme::Color,
    pane_container: Option<Rect>,
    window_active: bool,
}

impl<'a> PaintContext<'a> {
    /// このウィンドウの入力方式・安全領域・キーボード遮蔽を返します。
    pub fn environment(&self) -> crate::environment::WindowEnvironment {
        self.environment
    }
    pub fn with_environment(mut self, environment: crate::environment::WindowEnvironment) -> Self {
        self.environment = environment;
        self
    }
    // Keep the commands in place until all parent presentation transforms
    // have run. Only the focused input owns a candidate panel.
    pub(crate) fn candidate_overlay(&mut self, start: usize, panel: CandidatePanel) {
        self.candidate_overlay = Some((start..self.display_list.commands().len(), panel));
    }

    pub(crate) fn finish_candidates(&mut self) -> Option<CandidatePanel> {
        let (range, panel) = self.candidate_overlay.take()?;
        self.display_list.bring_to_front(range);
        Some(panel)
    }

    pub(crate) fn pane_container(&self) -> Option<Rect> {
        self.pane_container
    }

    pub(crate) fn set_pane_container(&mut self, bounds: Option<Rect>) -> Option<Rect> {
        std::mem::replace(&mut self.pane_container, bounds)
    }

    /// 子のレイアウトを固定したまま描画だけを変換します。
    /// フォーカスが毎フレーム移らないよう、アクセシビリティのboundsは論理座標を維持します。
    /// ポインター配送時は同じ変換のinverse_pointを使用してください。
    /// interactive=falseでは、閉じている途中の子をフォーカス順から取り除きます。
    pub fn with_presentation(
        &mut self,
        transform: PaintTransform,
        interactive: bool,
        paint: impl FnOnce(&mut Self),
    ) {
        let start = self.display_list.commands().len();
        let nodes = self
            .accessibility_nodes
            .as_ref()
            .map_or(0, |nodes| nodes.len());
        paint(self);
        self.display_list.transform_since(start, transform);
        if let Some((range, panel)) = &mut self.candidate_overlay
            && range.start >= start
        {
            panel.bounds = transform.rect(panel.bounds);
            panel.first_row = transform.rect(panel.first_row);
        }
        if !interactive {
            if let Some(nodes_list) = self.accessibility_nodes.as_deref_mut() {
                nodes_list.truncate(nodes);
            }
        }
    }

    pub fn new(
        display_list: &'a mut DisplayList,
        theme: &'a Theme,
        typography: &'a Typography,
        text_measurer: &'a mut TextMeasurer,
    ) -> Self {
        Self {
            display_list,
            environment: Default::default(),
            theme,
            typography,
            text_measurer,

            redraw_schedule: None,
            accessibility_nodes: None,
            command_statuses: None,
            candidate_overlay: None,
            viewport_bounds: None,
            window_content: None,
            scale_factor: 1.0,
            inherited_corner_radii: Vec::new(),
            list_row_edges: None,
            control_foreground: None,
            control_surface: theme.surface.app_background,
            pane_container: None,
            window_active: true,
        }
    }

    /// Paint the client area of a native or shell-managed window. Nested
    /// windows restore their parent's scope before painting the next sibling.
    pub fn paint_window_content(&mut self, bounds: Rect, content: &dyn View) {
        let start = self.display_list.commands().len();
        let previous = self.window_content.replace((bounds, start));
        content.paint(bounds, self);
        self.window_content = previous;
    }

    pub(crate) fn is_window_content(&self, bounds: Rect) -> bool {
        // A modal can also fill a small window. Keep its surface if the
        // underlying page has already been painted.
        let Some((client, start)) = self.window_content else { return false };
        client == bounds && self.display_list.commands()[start..].iter().all(|command| {
            use crate::draw_command::DrawCommand::*;
            matches!(command, PushClip { .. } | PushRoundedClip { .. } | PushRoundedCornersClip { .. } | PopClip)
        })
    }

    /// Supplies window activation independently of keyboard/control focus.
    /// The native and host runtimes set this for each paint pass.
    pub fn with_window_active(mut self, active: bool) -> Self {
        self.window_active = active;
        self
    }

    pub fn window_active(&self) -> bool {
        self.window_active
    }

    pub fn with_command_statuses(mut self, command_statuses: &'a mut Vec<CommandStatus>) -> Self {
        self.command_statuses = Some(command_statuses);
        self
    }

    pub fn with_viewport_bounds(mut self, bounds: Rect) -> Self {
        self.viewport_bounds = Some(bounds);
        self
    }

    /// Physical pixels per logical point of the current window.
    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    pub fn with_scale_factor(mut self, scale: f64) -> Self {
        self.scale_factor = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    pub(crate) fn viewport_bounds(&self) -> Option<Rect> {
        self.viewport_bounds
    }

    /// Paints an identified component using the ordinary accessibility tree.
    /// Nested identities remain independent when keyed collections reorder.
    pub fn with_component_identity(
        &mut self,
        id: u64,
        bounds: Rect,
        paint: impl FnOnce(&mut Self),
    ) {
        let mut group =
            AccessibilityNode::new(crate::accessibility::AccessibilityRole::Group, bounds);
        group.identity =
            Some(crate::accessibility::AccessibilityIdentity::Component { id, element: 0 });
        self.record_accessibility(group);
        let start = self
            .accessibility_nodes
            .as_ref()
            .map_or(0, |nodes| nodes.len());
        paint(self);
        if let Some(nodes) = self.accessibility_nodes.as_deref_mut() {
            for (index, node) in nodes[start..].iter_mut().enumerate() {
                if node.identity.is_none() {
                    node.identity = Some(crate::accessibility::AccessibilityIdentity::Component {
                        id,
                        element: index as u64 + 1,
                    });
                }
            }
        }
    }

    /// Publishes a command's current availability for menu validation.
    pub fn record_command_status(&mut self, status: CommandStatus) {
        if let Some(statuses) = self.command_statuses.as_deref_mut() {
            statuses.push(status);
        }
    }

    pub fn with_redraw_schedule(mut self, redraw_schedule: &'a mut RedrawSchedule) -> Self {
        self.redraw_schedule = Some(redraw_schedule);
        self
    }

    pub fn with_accessibility_nodes(
        mut self,
        accessibility_nodes: &'a mut Vec<AccessibilityNode>,
    ) -> Self {
        self.accessibility_nodes = Some(accessibility_nodes);
        self
    }

    /// Paints content that is temporarily hidden from assistive technology.
    pub(crate) fn without_accessibility(&mut self, paint: impl FnOnce(&mut Self)) {
        let nodes = self.accessibility_nodes.take();
        paint(self);
        self.accessibility_nodes = nodes;
    }

    /// A row taller than its viewport can only be revealed a viewport at a time.
    pub(crate) fn visible_accessibility_bounds(viewport: Rect, control: Rect) -> Option<Rect> {
        let visible = viewport.intersection(control)?;
        let tall_row_revealed = control.size.height > viewport.size.height
            && visible.size.height == viewport.size.height
            && visible.size.width == control.size.width;
        (visible == control || tall_row_revealed).then_some(visible)
    }

    /// Report accessible targets with bounds that fit inside the visible area.
    pub(crate) fn with_accessibility_clip(&mut self, bounds: Rect, paint: impl FnOnce(&mut Self)) {
        let existing = self.accessibility_nodes.as_ref().map_or(0, |nodes| nodes.len());
        paint(self);
        if let Some(nodes) = self.accessibility_nodes.as_deref_mut() {
            let mut index = 0;
            nodes.retain_mut(|node| {
                index += 1;
                if index <= existing {
                    return true;
                }
                let Some(visible) = Self::visible_accessibility_bounds(bounds, node.bounds) else {
                    return false;
                };
                node.bounds = visible;
                true
            });
        }
    }

    pub(crate) fn accessibility_count(&self) -> usize {
        self.accessibility_nodes.as_ref().map_or(0, |nodes| nodes.len())
    }

    pub fn record_accessibility(&mut self, node: AccessibilityNode) {
        if node.bounds.is_empty() {
            return;
        }
        if let Some(nodes) = self.accessibility_nodes.as_deref_mut() {
            nodes.push(node);
        }
    }

    pub fn request_redraw_at(&mut self, deadline: Instant) {
        let Some(schedule) = self.redraw_schedule.as_deref_mut() else {
            return;
        };

        schedule.request_at(deadline);
    }

    pub fn request_redraw_in_at(&mut self, bounds: Rect, deadline: Instant) {
        if bounds.is_empty() {
            return;
        }

        let Some(schedule) = self.redraw_schedule.as_deref_mut() else {
            return;
        };

        schedule.request_in_at(bounds, deadline);
    }

    pub(crate) fn inherited_corner_radius(&self) -> Option<f32> {
        self.inherited_corner_radii.last().copied()
    }

    pub(crate) fn control_foreground(&self) -> Option<crate::theme::Color> {
        self.control_foreground
    }

    pub(crate) fn control_surface(&self) -> crate::theme::Color {
        self.control_surface
    }

    pub(crate) fn with_control_surface(
        &mut self,
        color: crate::theme::Color,
        paint: impl FnOnce(&mut Self),
    ) {
        let previous = self.control_surface;
        self.control_surface = color.over(previous);
        paint(self);
        self.control_surface = previous;
    }

    pub(crate) fn with_control_foreground(
        &mut self,
        color: crate::theme::Color,
        paint: impl FnOnce(&mut Self),
    ) {
        let previous = self.control_foreground.replace(color);
        paint(self);
        self.control_foreground = previous;
    }

    pub(crate) fn list_row_edges(&self) -> Option<(bool, bool)> {
        self.list_row_edges
    }

    pub(crate) fn with_list_row_edges(
        &mut self,
        first: bool,
        last: bool,
        paint: impl FnOnce(&mut Self),
    ) {
        let previous = self.list_row_edges.replace((first, last));
        paint(self);
        self.list_row_edges = previous;
    }

    pub(crate) fn push_corner_radius(&mut self, radius: f32) {
        self.inherited_corner_radii.push(radius.max(0.0));
    }

    pub(crate) fn pop_corner_radius(&mut self) {
        self.inherited_corner_radii.pop();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RedrawSchedule {
    deadline: Option<Instant>,
    request: RedrawRequest,
}

impl RedrawSchedule {
    pub const fn new() -> Self {
        Self {
            deadline: None,
            request: RedrawRequest::None,
        }
    }

    pub const fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    pub fn request_at(&mut self, deadline: Instant) {
        self.request(deadline, RedrawRequest::Full);
    }

    pub fn request_in_at(&mut self, bounds: Rect, deadline: Instant) {
        if bounds.is_empty() {
            return;
        }

        self.request(deadline, RedrawRequest::Region(bounds));
    }

    fn request(&mut self, deadline: Instant, request: RedrawRequest) {
        match self.deadline {
            Some(current) if current <= deadline => {}

            _ => {
                self.deadline = Some(deadline);
            }
        }

        self.request = self.request.merge(request);
    }

    pub(crate) fn take_due(&mut self, now: Instant) -> RedrawRequest {
        if self.deadline.is_none_or(|deadline| deadline > now) {
            return RedrawRequest::None;
        }

        self.deadline = None;
        std::mem::take(&mut self.request)
    }

    pub fn clear(&mut self) {
        self.deadline = None;
        self.request = RedrawRequest::None;
    }
}

pub trait View {
    /// First text baseline measured from the view's top edge, in logical pixels.
    /// Containers without text return `None` and align by their bottom edge.
    fn first_baseline(&self, _size: Size, _context: &mut MeasureContext<'_>) -> Option<f32> {
        None
    }

    /// Layout containers use this to avoid adding toolbar padding twice to
    /// content (such as ActionToolbar) that already owns its chrome insets.
    fn owns_toolbar_insets(&self) -> bool {
        false
    }

    fn stack_flex_shrink(&self) -> f32 {
        1.0
    }

    fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(Size::new(0.0, 0.0))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>);

    fn handle_event(
        &self,
        _bounds: Rect,
        _event: &ViewEvent,
        _context: &mut EventContext<'_>,
    ) -> EventResult {
        EventResult::Ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn infinite_maximum_keeps_intrinsic_size_unbounded() {
        let constraints = Constraints::loose(Size::new(320.0, f32::INFINITY));

        assert_eq!(
            constraints.constrain(Size::new(280.0, 900.0)),
            Size::new(280.0, 900.0)
        );
    }

    #[test]
    fn scheduled_regions_merge_and_remain_pending_until_due() {
        let now = Instant::now();
        let deadline = now + Duration::from_millis(20);
        let first = Rect::new(10.0, 20.0, 30.0, 40.0);
        let second = Rect::new(35.0, 50.0, 20.0, 30.0);
        let mut schedule = RedrawSchedule::new();

        schedule.request_in_at(first, deadline);
        schedule.request_in_at(second, deadline + Duration::from_millis(10));

        assert_eq!(schedule.deadline(), Some(deadline));
        assert_eq!(schedule.take_due(now), RedrawRequest::None);
        assert_eq!(
            schedule.take_due(deadline),
            RedrawRequest::Region(first.union(second))
        );
        assert_eq!(schedule.deadline(), None);
    }

    #[test]
    fn scheduled_full_redraw_overrides_regions() {
        let deadline = Instant::now();
        let mut schedule = RedrawSchedule::new();

        schedule.request_in_at(Rect::new(1.0, 2.0, 3.0, 4.0), deadline);
        schedule.request_at(deadline);

        assert_eq!(schedule.take_due(deadline), RedrawRequest::Full);
    }
}

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::draw_command::DrawCommand;
use crate::geometry::{Point, Rect};
use crate::omochi::{
    DEFAULT_BURGERS, DEFAULT_MATERIAL, OmochiMaterial, OmochiSurface, PullMode, rounded_rect_points,
};
use crate::state::Binding;
use crate::theme::{Color, Shadow, ShadowStyle};
use crate::view::PaintContext;

#[derive(Clone, Copy)]
pub(super) enum OmochiPreset {
    CompactControl,
    Thumb,
    SelectionIndicator,
}

#[derive(Clone, Default)]
pub(super) struct MagneticSelectionMotion {
    state: Rc<RefCell<MagneticSelectionState>>,
}

#[derive(Default)]
struct MagneticSelectionState {
    initialized: bool,
    visual_center: f32,
    target_center: f32,
    velocity: f32,
    last_frame: Option<Instant>,
    dragging: bool,
    pointer_x: f32,
    pointer_velocity: f32,
    last_pointer_x: f32,
    last_pointer_at: Option<Instant>,
    transition_active: bool,
    surface_direction: f32,
}

pub(super) struct MagneticSelectionSample {
    pub center: f32,
    pub direction: f32,
    pub pull_distance: f32,
    pub animating: bool,
    pub completed: bool,
}

impl MagneticSelectionMotion {
    pub(super) fn nearest_index(centers: &[f32], x: f32) -> usize {
        centers
            .iter()
            .enumerate()
            .min_by(|(_, lhs), (_, rhs)| (*lhs - x).abs().total_cmp(&(*rhs - x).abs()))
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    pub(super) fn magnetic_center(centers: &[f32], pointer_x: f32, speed: f32) -> f32 {
        let Some(first) = centers.first().copied() else {
            return pointer_x;
        };
        let last = centers.last().copied().unwrap_or(first);
        let bounded = pointer_x.clamp(first, last);
        let nearest = centers[Self::nearest_index(centers, bounded)];
        let distance = bounded - nearest;
        let field = (-(distance * distance) / (2.0 * 42.0 * 42.0)).exp();
        let speed_weakening = 1.0 - (speed.abs() / 1400.0).clamp(0.0, 0.58);
        let strength = 0.86 * field * speed_weakening;
        bounded + (nearest - bounded) * strength
    }

    pub(super) fn begin_drag(&self, pointer_x: f32, current_center: f32, centers: &[f32]) {
        let now = Instant::now();
        let mut state = self.state.borrow_mut();
        if !state.initialized || !state.transition_active {
            state.initialized = true;
            state.visual_center = current_center;
            state.target_center = current_center;
            state.velocity = 0.0;
        }
        state.dragging = true;
        state.pointer_x = pointer_x;
        state.pointer_velocity = 0.0;
        state.last_pointer_x = pointer_x;
        state.last_pointer_at = Some(now);
        state.last_frame = Some(now);
        state.target_center = Self::magnetic_center(centers, pointer_x, 0.0);
        state.transition_active = true;
    }

    pub(super) fn move_drag(&self, pointer_x: f32, centers: &[f32]) {
        let now = Instant::now();
        let mut state = self.state.borrow_mut();
        if !state.dragging {
            return;
        }
        let dt = state
            .last_pointer_at
            .map(|last| now.duration_since(last).as_secs_f32().max(0.001))
            .unwrap_or(0.001);
        let instant_velocity = (pointer_x - state.last_pointer_x) / dt;
        let blend = 1.0 - (-dt / 0.030).exp();
        state.pointer_velocity += (instant_velocity - state.pointer_velocity) * blend;
        state.pointer_x = pointer_x;
        state.last_pointer_x = pointer_x;
        state.last_pointer_at = Some(now);
        state.target_center = Self::magnetic_center(centers, pointer_x, state.pointer_velocity);
        state.transition_active = true;
    }

    pub(super) fn end_drag(&self, pointer_x: f32, centers: &[f32]) -> usize {
        let index = Self::nearest_index(centers, pointer_x);
        let mut state = self.state.borrow_mut();
        state.pointer_x = pointer_x;
        state.dragging = false;
        state.target_center = centers.get(index).copied().unwrap_or(pointer_x);
        state.transition_active = true;
        index
    }

    pub(super) fn select(&self, current_center: f32, target_center: f32) {
        let mut state = self.state.borrow_mut();
        if !state.initialized || !state.transition_active {
            state.initialized = true;
            state.visual_center = current_center;
            state.velocity = 0.0;
        }
        state.dragging = false;
        state.target_center = target_center;
        state.last_frame = Some(Instant::now());
        state.transition_active = true;
    }

    pub(super) fn cancel(&self, center: f32) {
        let mut state = self.state.borrow_mut();
        state.initialized = true;
        state.visual_center = center;
        state.target_center = center;
        state.velocity = 0.0;
        state.dragging = false;
        state.transition_active = false;
        state.surface_direction = 0.0;
    }

    pub(super) fn is_dragging(&self) -> bool {
        self.state.borrow().dragging
    }

    pub(super) fn drag_position(&self) -> Option<f32> {
        let state = self.state.borrow();
        state.dragging.then_some(state.pointer_x)
    }

    pub(super) fn publish_selection(&self, selection: &Binding<usize>, value: usize, deform: bool) {
        if deform {
            selection.set_without_notification(value);
        } else {
            self.state.borrow_mut().transition_active = false;
            selection.set_if_changed(value);
        }
    }

    pub(super) fn surface_direction(&self) -> f32 {
        self.state.borrow().surface_direction
    }

    pub(super) fn set_surface_direction(&self, direction: f32) {
        self.state.borrow_mut().surface_direction = direction;
    }

    pub(super) fn sample_for_motion(
        &self,
        fallback_center: f32,
        enabled: bool,
    ) -> MagneticSelectionSample {
        if enabled {
            return self.sample(fallback_center);
        }
        let mut state = self.state.borrow_mut();
        // Presentation can be disabled during a paint between pointer press
        // and release. Keep that gesture alive and publish the final selection.
        let completed = state.transition_active && !state.dragging;
        let center = if state.dragging { state.target_center } else { fallback_center };
        state.visual_center = center;
        state.velocity = 0.0;
        state.surface_direction = 0.0;
        state.transition_active = state.dragging;
        MagneticSelectionSample {
            center,
            direction: 0.0,
            pull_distance: 0.0,
            animating: false,
            completed,
        }
    }

    pub(super) fn sample(&self, fallback_center: f32) -> MagneticSelectionSample {
        let now = Instant::now();
        let mut state = self.state.borrow_mut();
        if !state.initialized {
            state.initialized = true;
            state.visual_center = fallback_center;
            state.target_center = fallback_center;
            state.last_frame = Some(now);
        }
        if !state.transition_active {
            state.visual_center = fallback_center;
            state.target_center = fallback_center;
            state.velocity = 0.0;
            state.last_frame = Some(now);
            return MagneticSelectionSample {
                center: fallback_center,
                direction: 0.0,
                pull_distance: 0.0,
                animating: false,
                completed: false,
            };
        }

        let dt = state
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.001, 0.033))
            .unwrap_or(0.001);
        state.last_frame = Some(now);
        let previous = state.visual_center;
        let error = state.target_center - state.visual_center;
        let follow_time = if state.dragging { 0.026 } else { 0.072 };
        let alpha = 1.0 - (-dt / follow_time).exp();
        state.visual_center += error * alpha;
        state.velocity = (state.visual_center - previous) / dt;

        let request = if state.dragging {
            state.pointer_x - state.visual_center
        } else {
            state.target_center - state.visual_center
        };
        let direction = if request.abs() > 0.35 {
            request.signum()
        } else {
            state.surface_direction
        };
        let speed_contribution = (state.velocity.abs() * 0.010).min(8.0);
        let gain = if state.dragging { 0.72 } else { 0.34 };
        let pull_distance = (request.abs() * gain + speed_contribution).min(34.0);
        let completed = !state.dragging && error.abs() < 0.06 && state.velocity.abs() < 0.8;
        if completed {
            state.visual_center = state.target_center;
            state.velocity = 0.0;
            state.transition_active = false;
        }

        MagneticSelectionSample {
            center: state.visual_center,
            direction,
            pull_distance,
            animating: state.transition_active,
            completed,
        }
    }
}

impl OmochiPreset {
    fn material(self) -> OmochiMaterial {
        let mut material = DEFAULT_MATERIAL;
        match self {
            Self::CompactControl => {
                material.max_pull = 16.0;
                material.press_depth = 3.4;
                material.press_radius = 33.0;
                material.drag_radius = 42.0;
                material.neck_backshift_ratio = 0.22;
                material.tip_long_radius = 12.0;
                material.tip_cross_radius = 21.0;
            }
            Self::Thumb => {
                material.press_depth = 0.0;
                material.max_pull = 18.0;
                material.drag_follow = 0.46;
                material.neck_ratio = 0.080;
                material.neck_width_ratio = 0.34;
                material.neck_backshift_ratio = 0.20;
                material.tip_stretch = 0.62;
                material.tip_long_radius = 12.0;
                material.tip_cross_radius = 18.0;
                material.velocity_pull_scale = 0.018;
                material.velocity_idle_decay = 0.080;
                material.viscous_follow_time = 0.040;
                material.fast_viscous_follow_time = 0.085;
            }
            Self::SelectionIndicator => {
                material.press_depth = 0.0;
                material.max_pull = 28.0;
                material.drag_gain = 0.82;
                material.viscous_follow_time = 0.044;
                material.fast_viscous_follow_time = 0.082;
                material.drag_radius = 72.0;
                material.drag_follow = 0.38;
                material.neck_ratio = 0.052;
                material.neck_width_ratio = 0.28;
                material.neck_backshift_ratio = 0.26;
                material.tip_stretch = 0.58;
                material.tip_long_radius = 20.0;
                material.tip_cross_radius = 27.0;
            }
        }
        material.press_release_start = 0.6;
        material.press_release_end = 4.5;
        material
    }
}

#[derive(Clone)]
pub(super) struct OmochiShape {
    surface: OmochiSurface,
}

impl OmochiShape {
    pub(super) fn velocity(preset: OmochiPreset) -> Self {
        let (direction, axis_scale) = match preset {
            OmochiPreset::Thumb => (-1.0, Point::new(1.0, 0.12)),
            _ => (1.0, Point::new(1.0, 0.55)),
        };
        Self {
            surface: OmochiSurface::new(
                preset.material(),
                DEFAULT_BURGERS,
                PullMode::Velocity {
                    direction,
                    axis_scale,
                },
            ),
        }
    }

    pub(super) fn displacement(preset: OmochiPreset) -> Self {
        Self {
            surface: OmochiSurface::new(preset.material(), DEFAULT_BURGERS, PullMode::Displacement),
        }
    }

    pub(super) fn begin(&self, point: Point) {
        self.surface.begin_press(point, Instant::now());
    }

    pub(super) fn moved(&self, point: Point) {
        self.surface.move_press(point, Instant::now());
    }

    pub(super) fn end(&self) {
        self.surface.end_press(Instant::now());
    }

    pub(super) fn reset(&self) {
        self.surface.reset();
    }

    pub(super) fn is_active(&self) -> bool {
        self.surface.is_active()
    }

    pub(super) fn is_animating(&self) -> bool {
        self.surface.is_animating()
    }

    pub(super) fn paint(
        &self,
        bounds: Rect,
        radius: f32,
        color: Color,
        context: &mut PaintContext<'_>,
    ) {
        if !context.theme.motion.omochi.enabled {
            self.reset();
        }
        let now = Instant::now();
        let base = rounded_rect_points(bounds.size.width, bounds.size.height, radius, 10);
        let sample = self.surface.sample(&base, now);
        if !sample.animating {
            use crate::view::View;
            super::Rectangle::new()
                .color(super::RectangleColor::Custom(color))
                .radius(crate::theme::CornerRadius::Custom(radius))
                .paint(bounds, context);
            return;
        }
        let center = Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        );
        context.display_list.push(DrawCommand::FillPolygon {
            points: sample
                .points
                .into_iter()
                .map(|point| Point::new(center.x + point.x, center.y + point.y))
                .collect(),
            color,
        });
        if sample.animating {
            context.request_redraw_in_at(bounds.expanded(20.0), now + Duration::from_millis(8));
        }
    }

    pub(super) fn paint_points(
        &self,
        base_points: &[Point],
        center: Point,
        color: Color,
        redraw_bounds: Rect,
        context: &mut PaintContext<'_>,
    ) {
        if !context.theme.motion.omochi.enabled {
            self.reset();
        }
        let now = Instant::now();
        let sample = self.surface.sample(base_points, now);
        context.display_list.push(DrawCommand::FillPolygon {
            points: sample
                .points
                .into_iter()
                .map(|point| Point::new(center.x + point.x, center.y + point.y))
                .collect(),
            color,
        });
        if sample.animating {
            context
                .request_redraw_in_at(redraw_bounds.expanded(20.0), now + Duration::from_millis(8));
        }
    }

    pub(super) fn paint_styled(
        &self,
        bounds: Rect,
        radius: f32,
        fill: Color,
        border: Color,
        border_width: f32,
        shadow: ShadowStyle,
        context: &mut PaintContext<'_>,
    ) {
        if !context.theme.motion.omochi.enabled {
            self.reset();
        }
        let now = Instant::now();
        let base = rounded_rect_points(bounds.size.width, bounds.size.height, radius, 10);
        let sample = self.surface.sample(&base, now);
        if !sample.animating {
            use super::{BorderStyle, Rectangle, RectangleColor};
            use crate::theme::CornerRadius;
            use crate::view::View;
            Rectangle::new()
                .color(RectangleColor::Custom(fill))
                .radius(CornerRadius::Custom(radius))
                .shadow(shadow)
                .border(BorderStyle::Custom {
                    color: border,
                    width: border_width,
                })
                .paint(bounds, context);
            return;
        }
        let center = Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        );

        if let Some(shadows) = shadow.resolve(&context.theme.shadows) {
            for shadow in shadows.layers.iter().rev().flatten() {
                paint_polygon_shadow(&sample.points, center, bounds, *shadow, context);
            }
        }

        context.display_list.push(DrawCommand::FillPolygon {
            points: expanded_points(&sample.points, center, bounds, 0.0, 0.0, 0.0),
            color: fill,
        });
        if border.alpha > 0 && border_width.is_finite() && border_width > 0.0 {
            let width = border_width
                .min(bounds.size.width.min(bounds.size.height) * 0.5)
                .max(0.0);
            context.display_list.push(DrawCommand::DrawContour {
                points: expanded_points(&sample.points, center, bounds, -width * 0.5, 0.0, 0.0),
                fill: Color::TRANSPARENT,
                stroke: border,
                stroke_width: width,
            });
        }

        if sample.animating {
            context.request_redraw_in_at(bounds.expanded(20.0), now + Duration::from_millis(8));
        }
    }
}

fn expanded_points(
    points: &[Point],
    center: Point,
    bounds: Rect,
    expansion: f32,
    offset_x: f32,
    offset_y: f32,
) -> Vec<Point> {
    let _ = bounds;
    crate::contour::offset(points, expansion)
        .into_iter()
        .map(|point| Point::new(center.x + point.x + offset_x, center.y + point.y + offset_y))
        .collect()
}

fn paint_polygon_shadow(
    points: &[Point],
    center: Point,
    bounds: Rect,
    shadow: Shadow,
    context: &mut PaintContext<'_>,
) {
    for (expansion, color) in super::rectangle::shadow_layers(shadow) {
        context.display_list.push(DrawCommand::FillPolygon {
            points: expanded_points(
                points,
                center,
                bounds,
                expansion,
                shadow.offset_x,
                shadow.offset_y,
            ),
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn disabled_selection_animation_does_not_cancel_the_pointer_gesture() {
        let motion = MagneticSelectionMotion::default();
        let centers = [15.0, 45.0, 75.0];
        motion.begin_drag(45.0, 15.0, &centers);
        let preview = motion.sample_for_motion(15.0, false);
        assert_eq!(preview.center, 45.0);
        assert!(!preview.animating && !preview.completed && motion.is_dragging());
        motion.move_drag(75.0, &centers);
        assert_eq!(motion.end_drag(75.0, &centers), 2);
        assert!(motion.sample_for_motion(75.0, false).completed);
        assert!(!motion.sample_for_motion(75.0, false).completed);
    }

    #[test]
    fn selection_without_shape_animation_notifies_the_application_immediately() {
        let selection = crate::state::State::new(0);
        let motion = MagneticSelectionMotion::default();
        let _ = crate::state::take_state_changed();
        motion.select(15.0, 45.0);
        motion.publish_selection(&selection.binding(), 1, false);
        assert_eq!(selection.get(), 1);
        assert!(crate::state::take_state_changed());
        assert!(!motion.sample_for_motion(45.0, false).completed);
    }

    #[test]
    fn resting_omochi_uses_the_exact_rigid_fill_border_and_shadow_commands() {
        use crate::view::View;
        for theme in [Theme::LIGHT, Theme::DARK] {
            for bounds in [
                Rect::new(10., 20., 80., 30.),
                Rect::new(10., 20., 240., 24.),
            ] {
                let shape = OmochiShape::velocity(OmochiPreset::Thumb);
                let mut resting = DisplayList::new();
                let mut rigid = DisplayList::new();
                let mut text = TextMeasurer::new();
                shape.paint_styled(
                    bounds,
                    9.,
                    theme.colors.surface,
                    theme.colors.border,
                    1.,
                    ShadowStyle::Floating,
                    &mut PaintContext::new(&mut resting, &theme, &theme.typography, &mut text),
                );
                super::super::Rectangle::new()
                    .color(super::super::RectangleColor::Custom(theme.colors.surface))
                    .radius(crate::theme::CornerRadius::Custom(9.))
                    .shadow(ShadowStyle::Floating)
                    .border(super::super::BorderStyle::custom(theme.colors.border, 1.))
                    .paint(
                        bounds,
                        &mut PaintContext::new(&mut rigid, &theme, &theme.typography, &mut text),
                    );
                assert_eq!(resting.commands(), rigid.commands());
            }
        }
    }

    #[test]
    fn deformed_outline_offsets_along_normals_instead_of_scaling_the_rectangle() {
        let base = rounded_rect_points(240., 30., 9., 10);
        let offset = expanded_points(
            &base,
            Point::new(0., 0.),
            Rect::new(0., 0., 240., 30.),
            1.,
            0.,
            0.,
        );
        for index in 0..base.len() {
            let p = base[index];
            let q = base[(index + 1) % base.len()];
            let dx = q.x - p.x;
            let dy = q.y - p.y;
            let length = dx.hypot(dy);
            if length < 0.001 {
                continue;
            }
            let displacement = Point::new(offset[index].x - p.x, offset[index].y - p.y);
            assert!(((displacement.x * dy - displacement.y * dx).abs() / length - 1.).abs() < 0.01);
        }
    }

    #[test]
    fn shadow_profile_is_bounded_and_preserves_total_alpha() {
        for blur in [0., 1., 5., 20., 1000., f32::NAN] {
            let layers = super::super::rectangle::shadow_layers(Shadow::new(
                Color::rgba(0, 0, 0, 48),
                0.,
                1.,
                blur,
                0.,
            ));
            assert!(layers.len() <= 32);
            let alpha=layers.iter().fold(0u8,|accumulated,(_,color)|
                mochios_viewkit_gpu_protocol::raster_quality::source_over([0,0,0,accumulated],[0,0,0,color.alpha],255)[3]);
            assert!(alpha.abs_diff(48)<=1,"source-over, not the sum of layer alphas, defines shadow opacity");
            assert!(layers.iter().all(|(expansion, _)| expansion.is_finite()));
        }
    }

    #[test]
    fn pressed_shape_emits_a_deformed_polygon() {
        let shape = OmochiShape::displacement(OmochiPreset::CompactControl);
        shape.begin(Point::new(8.0, 0.0));

        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        let bounds = Rect::new(20.0, 30.0, 28.0, 28.0);
        shape.paint(bounds, 6.0, Color::WHITE, &mut context);

        let points = display_list.commands().iter().find_map(|command| {
            if let DrawCommand::FillPolygon { points, .. } = command {
                Some(points)
            } else {
                None
            }
        });
        let points = points.expect("omochi paint must use a polygon contour");
        let base = rounded_rect_points(28.0, 28.0, 6.0, 10);
        let center = Point::new(34.0, 44.0);

        assert_eq!(points.len(), base.len());
        assert!(points.iter().zip(base).any(|(painted, base)| {
            (painted.x - (center.x + base.x)).abs() > 0.05
                || (painted.y - (center.y + base.y)).abs() > 0.05
        }));
    }

    #[test]
    fn styled_shape_keeps_shadow_border_and_white_fill_while_animating() {
        let shape = OmochiShape::velocity(OmochiPreset::Thumb);
        shape.begin(Point::new(0.0, 0.0));
        shape.moved(Point::new(12.0, 0.0));

        let theme = Theme::LIGHT;
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &theme,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        shape.paint_styled(
            Rect::new(20.0, 30.0, 26.0, 20.0),
            10.0,
            Color::WHITE,
            theme.slider.knob_border,
            theme.slider.stroke_width,
            theme.slider.knob_shadow,
            &mut context,
        );

        let polygon_colors = display_list.commands().iter().filter_map(|command| {
            if let DrawCommand::FillPolygon { color, .. } = command {
                Some(*color)
            } else {
                None
            }
        });
        let polygon_colors = polygon_colors.collect::<Vec<_>>();
        assert!(
            polygon_colors.len() >= 2,
            "shadow, border, and fill must be layered"
        );
        assert!(display_list.commands().iter().any(|command| matches!(command,
            DrawCommand::DrawContour { stroke, stroke_width, .. } if *stroke == theme.slider.knob_border && *stroke_width == theme.slider.stroke_width
        )));
        assert_eq!(polygon_colors.last(), Some(&Color::WHITE));
    }
}

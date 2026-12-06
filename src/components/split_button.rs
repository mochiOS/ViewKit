//! A primary action paired with a native menu of related commands.
use super::button_feedback::ButtonFeedback;
use super::{
    Button, ButtonInteractionState, ButtonSize, ButtonStyle, MenuButton, Padding, SymbolName, Text,
};
use crate::{
    accessibility::{AccessibilityNode, AccessibilityRole},
    draw_command::DrawCommand,
    event::{EventContext, EventResult, ViewEvent},
    geometry::{Rect, Size},
    theme::{Color, ControlVisualState, ShadowStyle, Theme},
    typography::TextAlignment,
    view::{Constraints, MeasureContext, PaintContext, View},
};
use std::{cell::RefCell, rc::Rc, time::Instant};

/// Color emphasis for the two faces of a split button.
#[derive(Clone, Copy, Default)]
pub enum SplitButtonStyle {
    #[default]
    Filled,
    Tonal,
    Outlined,
    Elevated,
}

/// The design provider determines the dimensions and text treatment for each size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitButtonSize {
    ExtraSmall,
    #[default]
    Small,
    Medium,
    Large,
    ExtraLarge,
}

/// Two adjacent actions with independent pointer and keyboard targets.
/// Retain and clone the instance to keep focus and the active menu across rebuilds.
#[derive(Clone)]
pub struct SplitButton {
    label: String,
    style: SplitButtonStyle,
    size: SplitButtonSize,
    enabled: bool,
    interaction: ButtonInteractionState,
    face_motion: [ButtonFeedback; 2],
    action: Option<Rc<RefCell<Box<dyn FnMut()>>>>,
    menu: MenuButton,
}

struct SplitFace {
    bounds: Rect,
    radii: [f32; 4],
    state: ControlVisualState,
    focus_visible: bool,
}

impl SplitButton {
    pub fn new(label: impl Into<String>, options_label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            style: SplitButtonStyle::Filled,
            size: SplitButtonSize::Small,
            enabled: true,
            interaction: ButtonInteractionState::new(),
            face_motion: Default::default(),
            action: None,
            menu: MenuButton::new(options_label, SymbolName::ChevronDown).size(ButtonSize::Large),
        }
    }

    pub fn style(mut self, style: SplitButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn size(mut self, size: SplitButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self.menu = self.menu.enabled(enabled);
        self
    }

    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.action = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn option(mut self, label: impl Into<String>, callback: impl FnMut() + 'static) -> Self {
        self.menu = self.menu.option(label, callback);
        self
    }

    pub fn disabled_option(mut self, label: impl Into<String>) -> Self {
        self.menu = self.menu.disabled_option(label);
        self
    }

    fn label_style(&self, theme: &Theme, enabled: bool) -> ButtonStyle {
        ButtonStyle::Custom {
            background: Color::TRANSPARENT,
            hovered_background: Color::TRANSPARENT,
            border: Color::TRANSPARENT,
            hovered_border: Color::TRANSPARENT,
            foreground: theme
                .button_design
                .split_appearance(
                    theme,
                    self.style,
                    if enabled {
                        ControlVisualState::Rest
                    } else {
                        ControlVisualState::Disabled
                    },
                )
                .foreground,
        }
    }

    fn primary(&self, theme: &Theme) -> Button {
        let action = self.action.clone();
        let tokens = theme.button_design.split(theme, self.size);
        let button = match tokens.label {
            Some(label) => Button::with_interaction(self.interaction.clone())
                .accessibility_label(self.label.clone())
                .content_padding(false)
                .content(
                    Padding::only(0.0, label.end_padding, 0.0, label.start_padding).content(
                        Text::label(self.label.clone())
                            .font_size(label.style.size)
                            .line_height(label.style.line_height)
                            .weight(label.style.weight.0)
                            .alignment(TextAlignment::Center)
                            .single_line(true)
                            .accessibility_hidden(true),
                    ),
                ),
            None => {
                Button::with_interaction_and_label(self.interaction.clone(), self.label.clone())
                    .size(self.size.omochi_size())
            }
        };
        button
            .style(self.label_style(theme, self.enabled))
            .enabled(self.enabled)
            .focus_ring(false)
            .boundary_drawn_by_parent()
            .shadow(ShadowStyle::None)
            .omochi(false)
            .on_click(move || {
                if let Some(action) = &action {
                    (action.borrow_mut())();
                }
            })
    }

    fn menu_enabled(&self) -> bool {
        self.enabled && self.menu.has_options()
    }

    fn trigger(&self, theme: &Theme) -> Button {
        self.menu
            .split_trigger(
                self.label_style(theme, self.menu_enabled()),
                theme.button_design.split(theme, self.size).trailing_icon,
            )
            .boundary_drawn_by_parent()
    }

    fn bounds(&self, bounds: Rect, theme: &Theme) -> [Rect; 2] {
        let tokens = theme.button_design.split(theme, self.size);
        let gap = tokens.gap.min(bounds.size.width.max(0.0));
        let width = (bounds.size.width - gap).max(0.0);
        let trailing = tokens.trailing_width.min(width * 0.5);
        let leading = width - trailing;
        [
            Rect::new(
                bounds.origin.x,
                bounds.origin.y,
                leading,
                bounds.size.height,
            ),
            Rect::new(
                bounds.origin.x + leading + gap,
                bounds.origin.y,
                trailing,
                bounds.size.height,
            ),
        ]
    }

    fn face(
        &self,
        bounds: Rect,
        trailing: bool,
        enabled: bool,
        interaction: &ButtonInteractionState,
        context: &mut PaintContext<'_>,
    ) -> Option<SplitFace> {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return None;
        }
        let theme = context.theme;
        let tokens = theme.button_design.split(theme, self.size);
        let bounds = tokens.label.map_or(bounds, |label| {
            let text_height = label.style.line_height * context.text_measurer.font_scale();
            let height = tokens.height.max(text_height).min(bounds.size.height);
            Rect::new(
                bounds.origin.x,
                bounds.origin.y + (bounds.size.height - height) / 2.0,
                bounds.size.width,
                height,
            )
        });
        interaction.set_enabled(enabled);
        let state = interaction.visual_state();
        let (radii, next) = self.corner_radii(bounds, trailing, state, theme, Instant::now());
        if let Some(next) = next {
            let dirty_bounds = if matches!(self.style, SplitButtonStyle::Elevated) {
                bounds.expanded(8.0)
            } else {
                bounds
            };
            context.request_redraw_in_at(dirty_bounds, next);
        }
        Some(SplitFace {
            bounds,
            radii,
            state,
            focus_visible: enabled && interaction.is_focus_visible(),
        })
    }

    fn paint_elevation(&self, face: &SplitFace, context: &mut PaintContext<'_>) {
        use super::rectangle::{expanded_shadow_rect, shadow_layers};

        let theme = context.theme;
        let Some(shadow) = theme
            .button_design
            .split_elevation(theme, self.style, face.state)
        else {
            return;
        };
        for shadow in shadow.layers.into_iter().rev().flatten() {
            for (expansion, color) in shadow_layers(shadow) {
                let rect =
                    expanded_shadow_rect(face.bounds, shadow.offset_x, shadow.offset_y, expansion);
                let radii = face.radii.map(|radius| radius + expansion);
                context
                    .display_list
                    .push(DrawCommand::FillRoundedCornersRect { rect, radii, color });
            }
        }
    }

    fn paint_face(&self, face: &SplitFace, context: &mut PaintContext<'_>) {
        let SplitFace {
            bounds,
            radii,
            state,
            focus_visible,
        } = *face;
        let theme = context.theme;
        let colors = theme
            .button_design
            .split_appearance(theme, self.style, state);
        context
            .display_list
            .push(DrawCommand::FillRoundedCornersRect {
                rect: bounds,
                radii,
                color: colors.background,
            });
        let resting_outline = theme.show_button_boundaries && state != ControlVisualState::Disabled;
        let default_width = theme.button_design.split(theme, self.size).outline_width;
        let (outline, outline_width) = if resting_outline {
            (
                theme.colors.text_secondary.contrasting_outline_on(context.control_surface()),
                default_width.max(2.0),
            )
        } else {
            (colors.border, default_width)
        };
        if outline.alpha != 0 {
            context
                .display_list
                .push(DrawCommand::StrokeInsideRoundedCornersRect {
                    rect: bounds,
                    radii,
                    color: outline,
                    width: outline_width,
                });
        }
        if focus_visible {
            let ring_width = theme.button_design.tokens(theme).focus_ring_width;
            let inset = if resting_outline
                && bounds.size.width.min(bounds.size.height) > 2.0 * (outline_width + ring_width)
            {
                outline_width
            } else {
                0.0
            };
            context
                .display_list
                .push(DrawCommand::StrokeInsideRoundedCornersRect {
                    rect: bounds.expanded(-inset),
                    radii: radii.map(|radius| (radius - inset).max(0.0)),
                    color: colors.foreground,
                    width: ring_width,
                });
        }
    }

    fn corner_radii(
        &self,
        bounds: Rect,
        trailing: bool,
        state: ControlVisualState,
        theme: &Theme,
        now: Instant,
    ) -> ([f32; 4], Option<Instant>) {
        let tokens = theme.button_design.split(theme, self.size);
        let limit = bounds.size.height.min(bounds.size.width) * 0.5;
        let outer =
            tokens
                .outer_radius
                .resolve(&theme.radius, bounds.size.width, bounds.size.height);
        let target = if trailing && self.menu.is_open() {
            outer
        } else if matches!(
            state,
            ControlVisualState::Hovered | ControlVisualState::Pressed
        ) {
            tokens.active_inner_radius
        } else {
            tokens.inner_radius
        }
        .min(limit);
        let (inner, next) = theme
            .button_design
            .shape_motion(theme)
            .map_or((target, None), |motion| {
                self.face_motion[usize::from(trailing)].animate_radius(target, motion, now)
            });
        let inner = inner.clamp(0.0, limit);
        let radii = if trailing {
            [inner, outer, outer, inner]
        } else {
            [outer, inner, inner, outer]
        };
        (radii, next)
    }
}

impl View for SplitButton {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let tokens = context.theme.button_design.split(context.theme, self.size);
        let menu_extent = tokens.trailing_width + tokens.gap;
        let label = self.primary(context.theme).measure(
            Constraints::loose(Size::new(
                (constraints.maximum.width - menu_extent).max(0.0),
                f32::INFINITY,
            )),
            context,
        );
        constraints.constrain(Size::new(
            label.width.max(tokens.leading_minimum) + menu_extent,
            label
                .height
                .max(tokens.height)
                .max(tokens.minimum_target_height),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let [leading, trailing] = self.bounds(bounds, context.theme);
        let mut group = AccessibilityNode::new(AccessibilityRole::Group, bounds);
        group.enabled = self.enabled;
        context.record_accessibility(group);
        let faces = [
            self.face(leading, false, self.enabled, &self.interaction, context),
            self.face(
                trailing,
                true,
                self.menu_enabled(),
                &self.menu.split_interaction(),
                context,
            ),
        ];
        for face in faces.iter().flatten() {
            self.paint_elevation(face, context);
        }
        for face in faces.iter().flatten() {
            self.paint_face(face, context);
        }
        self.primary(context.theme).paint(leading, context);
        self.trigger(context.theme).paint(trailing, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let [leading, trailing] = self.bounds(bounds, context.theme());
        let primary = self
            .primary(context.theme())
            .handle_event(leading, event, context);
        let trigger = self.trigger(context.theme());
        let options = self
            .menu
            .handle_trigger_event(trailing, event, context, |context| {
                trigger.handle_event(trailing, event, context)
            });
        primary.merge(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_command::DisplayList,
        geometry::Point,
        platform::{Key, KeyModifiers, PointerButton},
        typography::TextMeasurer,
    };
    use std::cell::Cell;

    fn faces(list: &DisplayList) -> Vec<(Rect, [f32; 4], Color)> {
        list.commands()
            .iter()
            .filter_map(|command| match command {
                DrawCommand::FillRoundedCornersRect { rect, radii, color } => {
                    Some((*rect, *radii, *color))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn small_split_button_uses_connected_geometry_and_semantic_colors() {
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for style in [SplitButtonStyle::Filled, SplitButtonStyle::Tonal] {
                let split = SplitButton::new("Build", "Build options")
                    .style(style)
                    .option("Clean build", || {});
                let [leading, trailing] = split.bounds(bounds, &theme);
                let mut text = TextMeasurer::new();
                let mut list = DisplayList::new();
                let mut nodes = Vec::new();
                split.paint(
                    bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                let color = match style {
                    SplitButtonStyle::Filled => theme.colors.accent,
                    _ => theme.button.standard.rest.background,
                };
                assert_eq!(trailing.origin.x - leading.size.width, 2.0);
                assert_eq!(trailing.size.width, 48.0);
                assert_eq!(
                    faces(&list),
                    [
                        (leading, [20.0, 4.0, 4.0, 20.0], color),
                        (trailing, [4.0, 20.0, 20.0, 4.0], color),
                    ]
                );
                assert_eq!(nodes[0].role, AccessibilityRole::Group);
                assert_eq!(nodes[1].label.as_deref(), Some("Build"));
                assert_eq!(nodes[2].label.as_deref(), Some("Build options"));
                assert_ne!(nodes[1].identity, nodes[2].identity);
                assert!(nodes[1].focusable && nodes[2].focusable);
            }
        }
    }

    #[test]
    fn visible_split_button_boundaries_follow_the_faces_at_rest() {
        let bounds = Rect::new(12.0, 12.0, 144.0, 40.0);
        for (mut theme, surface) in [(Theme::MATERIAL_LIGHT, Color::WHITE),
                                     (Theme::MATERIAL_DARK, Color::BLACK)] {
            theme.show_button_boundaries = true;
            for has_menu in [false, true] {
                let mut split = SplitButton::new("Build", "Build options");
                if has_menu {
                    split = split.option("Clean build", || {});
                }
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                let mut context = PaintContext::new(&mut list, &theme, &theme.typography, &mut text);
                context.with_control_surface(surface, |context| split.paint(bounds, context));
                let fills = faces(&list);
                let selected_faces = if has_menu { &fills[..] } else { &fills[..1] };
                let outlines = list.commands().iter().filter_map(|command| match command {
                    DrawCommand::StrokeInsideRoundedCornersRect { rect, radii, color, width } => {
                        Some((*rect, *radii, *color, *width))
                    }
                    DrawCommand::StrokeInsideRoundedRect { .. }
                    | DrawCommand::StrokeRoundedRect { .. } | DrawCommand::StrokeRect { .. } => {
                        panic!("A split button boundary must use the four radii of its face")
                    }
                    _ => None,
                }).collect::<Vec<_>>();
                assert_eq!(outlines.len(), selected_faces.len());
                for ((bounds, radii, _), (outline, corners, color, width)) in selected_faces.iter().zip(outlines) {
                    assert_eq!((outline, corners, width), (*bounds, *radii, 2.0));
                    assert!(color.contrast_ratio(surface) >= 3.0);
                }
            }
        }
    }

    #[test]
    fn material_outlined_split_button_keeps_a_clear_face_and_a_one_unit_outline() {
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for enabled in [true, false] {
                let split = SplitButton::new("Build", "Build options")
                    .style(SplitButtonStyle::Outlined)
                    .option("Clean build", || {})
                    .enabled(enabled);
                let mut list = DisplayList::new();
                let mut text = TextMeasurer::new();
                split.paint(
                    bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
                );
                let faces = faces(&list);
                assert_eq!(faces.len(), 2);
                assert!(faces.iter().all(|(_, _, color)| color.alpha == 0));
                let outlines = list
                    .commands()
                    .iter()
                    .filter_map(|command| match command {
                        DrawCommand::StrokeInsideRoundedCornersRect {
                            rect,
                            radii,
                            color,
                            width,
                        } => Some((*rect, *radii, *color, *width)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let outline = theme
                    .colors
                    .border
                    .with_alpha(if enabled { 255 } else { 26 });
                assert_eq!(
                    outlines,
                    faces
                        .iter()
                        .map(|(rect, radii, _)| (*rect, *radii, outline, 1.0))
                        .collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn material_elevated_split_button_shadows_respect_each_face_and_disabled_state() {
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let split = SplitButton::new("Build", "Build options")
                .style(SplitButtonStyle::Elevated)
                .option("Clean build", || {});
            let mut text = TextMeasurer::new();
            let mut list = DisplayList::new();
            split.paint(
                bounds,
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
            );
            let fills = faces(&list);
            let [leading, trailing] = split.bounds(bounds, &theme);
            let (shadows, visible_faces) = fills.split_at(fills.len() - 2);
            assert!(!shadows.is_empty());
            assert!(shadows.iter().all(|(_, _, color)| color.alpha < 255));
            assert_eq!(
                visible_faces,
                [
                    (leading, [20.0, 4.0, 4.0, 20.0], theme.colors.surface_subtle),
                    (
                        trailing,
                        [4.0, 20.0, 20.0, 4.0],
                        theme.colors.surface_subtle
                    ),
                ]
            );
            let off = split.enabled(false);
            let mut disabled_list = DisplayList::new();
            off.paint(
                bounds,
                &mut PaintContext::new(&mut disabled_list, &theme, &theme.typography, &mut text),
            );
            let disabled = faces(&disabled_list);
            assert_eq!(disabled.len(), 2);
            assert!(
                disabled
                    .iter()
                    .all(|(_, _, color)| *color == theme.colors.text_primary.with_alpha(26))
            );
        }
    }

    #[test]
    fn material_split_button_sizes_keep_visible_faces_and_hit_targets_distinct() {
        let themes = [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK];
        let sizes = [
            (SplitButtonSize::ExtraSmall, 32.0, 48.0, 4.0),
            (SplitButtonSize::Small, 40.0, 48.0, 4.0),
            (SplitButtonSize::Medium, 56.0, 56.0, 4.0),
            (SplitButtonSize::Large, 96.0, 96.0, 8.0),
            (SplitButtonSize::ExtraLarge, 136.0, 136.0, 12.0),
        ];
        for theme in themes {
            let mut text = TextMeasurer::new();
            for (size, height, trailing_width, inner_radius) in sizes {
                let split = SplitButton::new("Open", "Open options")
                    .size(size)
                    .option("Open a copy", || {});
                let natural = split.measure(
                    Constraints::loose(Size::new(600.0, 200.0)),
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text,
                    },
                );
                assert_eq!(natural.height, f32::max(height, 48.0));
                let bounds = Rect::new(0.0, 0.0, natural.width, natural.height);
                let mut list = DisplayList::new();
                let mut nodes = Vec::new();
                split.paint(
                    bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                let faces = faces(&list);
                assert_eq!(faces.len(), 2);
                for (face, _, _) in &faces {
                    assert_eq!(face.size.height, height);
                    assert_eq!(face.origin.y, (natural.height - height) / 2.0);
                }
                assert_eq!(faces[0].1[1], inner_radius);
                assert_eq!(faces[1].1[0], inner_radius);
                assert_eq!(faces[1].0.size.width, trailing_width);
                assert_eq!(nodes[1].bounds.size.height, natural.height);
                assert_eq!(nodes[2].bounds.size.height, natural.height);
                assert_eq!(nodes[2].label.as_deref(), Some("Open options"));
            }
        }
    }

    #[test]
    fn material_split_button_morphs_inner_corners_and_honors_reduced_motion() {
        let split = SplitButton::new("Open", "Open options");
        let theme = Theme::MATERIAL_LIGHT;
        let rect = Rect::new(0.0, 0.0, 96.0, 40.0);
        let now = Instant::now();
        let (rest, _) = split.corner_radii(rect, false, ControlVisualState::Rest, &theme, now);
        let (first, next) =
            split.corner_radii(rect, false, ControlVisualState::Pressed, &theme, now);
        let (last, pending) = split.corner_radii(
            rect,
            false,
            ControlVisualState::Pressed,
            &theme,
            now + 2 * theme.motion.toggle.duration,
        );
        assert_eq!(rest, [20.0, 4.0, 4.0, 20.0]);
        assert_eq!(first, rest);
        assert!(next.is_some());
        assert_eq!(last, [20.0, 12.0, 12.0, 20.0]);
        assert!(pending.is_none());

        let mut reduced = theme;
        reduced.motion = reduced.motion.reduced();
        let (instant, pending) =
            split.corner_radii(rect, false, ControlVisualState::Rest, &reduced, now);
        assert_eq!(instant, rest);
        assert!(pending.is_none());
    }

    #[test]
    fn split_button_keeps_the_primary_action_and_menu_independent() {
        let primary = Rc::new(Cell::new(0));
        let secondary = Rc::new(Cell::new(0));
        let on_click = primary.clone();
        let on_clean = secondary.clone();
        let split = SplitButton::new("Build", "Build options")
            .on_click(move || on_click.set(on_click.get() + 1))
            .disabled_option("Unavailable")
            .option("Clean build", move || on_clean.set(on_clean.get() + 1));
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let bounds = Rect::new(0.0, 0.0, 144.0, 40.0);
        let [_, trailing] = split.bounds(bounds, &theme);
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let position = Point::new(30.0, 20.0);
        split.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        split.handle_event(
            bounds,
            &ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(primary.get(), 1);
        assert!(context.take_context_menu_request().is_none());

        split.handle_event(
            bounds,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(trailing),
            },
            &mut context,
        );
        split.handle_event(
            bounds,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut context,
        );
        let request = context
            .take_context_menu_request()
            .expect("options action opens the menu");
        assert!(split.menu.is_open());
        assert!(!request.items[0].enabled);
        assert_eq!(request.position, Point::new(trailing.origin.x, 40.0));
        split.clone().handle_event(
            bounds,
            &ViewEvent::ContextMenuResult {
                request_id: request.request_id,
                command_id: Some(2),
            },
            &mut context,
        );
        assert!(!split.menu.is_open());
        assert_eq!(primary.get(), 1);
        assert_eq!(secondary.get(), 1);
    }
}

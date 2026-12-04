use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Point, Rect, Size};
use crate::layout::ViewExt;
use crate::platform::PointerButton;
use crate::theme::{Color, ControlAppearance, ControlVisualState, CornerRadius, ShadowStyle, Theme};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::button_feedback::ButtonFeedback;
use super::omochi_shape::{OmochiPreset, OmochiShape};
use super::{
    Button, ButtonInteractionState, ButtonSize, ButtonStyle, Icon, SymbolName, ZStackAlignment,
};

type Callback = Rc<RefCell<Box<dyn FnMut()>>>;

/// Retained interaction state for icon buttons whose action rebuilds the view
/// tree. Reusing this value lets the omochi release contour finish naturally.
#[derive(Clone)]
pub struct IconButtonInteractionState {
    button: ButtonInteractionState,
    surface: OmochiShape,
    shape_feedback: ButtonFeedback,
}

impl IconButtonInteractionState {
    pub(super) fn button_state(&self) -> ButtonInteractionState {
        self.button.clone()
    }
    pub(crate) fn identity(&self) -> crate::accessibility::AccessibilityIdentity {
        self.button.identity()
    }

    pub fn new() -> Self {
        Self {
            button: ButtonInteractionState::new(),
            surface: OmochiShape::displacement(OmochiPreset::CompactControl),
            shape_feedback: ButtonFeedback::default(),
        }
    }
}

impl Default for IconButtonInteractionState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonTone {
    #[default]
    Plain,
    Accent,
    /// Transparent control using the theme's success colour for the glyph.
    /// Hover, pressed, disabled and omochi behaviour remain standard.
    Success,
    /// Transparent control using the theme's destructive colour for the glyph.
    Danger,
}

pub struct IconButton {
    icon: SymbolName,
    tone: IconButtonTone,
    size: Option<ButtonSize>,
    enabled: bool,
    interaction_state: IconButtonInteractionState,
    on_click: Option<Callback>,
    accessibility_label: Option<String>,
    foreground: Option<Color>,
}

impl IconButton {
    pub fn new(icon: SymbolName) -> Self {
        Self::with_interaction(icon, IconButtonInteractionState::new())
    }

    pub fn with_interaction(
        icon: SymbolName,
        interaction_state: IconButtonInteractionState,
    ) -> Self {
        Self {
            icon,
            tone: IconButtonTone::Plain,
            size: None,
            enabled: true,
            interaction_state,
            on_click: None,
            accessibility_label: None,
            foreground: None,
        }
    }

    pub fn tone(mut self, tone: IconButtonTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = Some(size);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn interaction(&self) -> &ButtonInteractionState {
        &self.interaction_state.button
    }

    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub(crate) fn foreground(mut self, foreground: Color) -> Self {
        self.foreground = Some(foreground);
        self
    }

    fn resolved_size(&self) -> ButtonSize {
        self.size.unwrap_or(match self.tone {
            IconButtonTone::Plain | IconButtonTone::Success | IconButtonTone::Danger => {
                ButtonSize::Small
            }
            IconButtonTone::Accent => ButtonSize::Medium,
        })
    }

    fn visual_state(&self) -> ControlVisualState {
        if !self.enabled {
            ControlVisualState::Disabled
        } else if self.interaction_state.button.is_pressed() {
            ControlVisualState::Pressed
        } else if self.interaction_state.button.is_hovered() {
            ControlVisualState::Hovered
        } else if self.interaction_state.button.is_focused() {
            ControlVisualState::Focused
        } else {
            ControlVisualState::Rest
        }
    }

    fn appearance(&self, theme: &Theme) -> ControlAppearance {
        let state = self.visual_state();
        let design = theme.button_design;
        let tokens = design.tokens(theme);
        let palette = match self.tone {
            IconButtonTone::Plain | IconButtonTone::Success | IconButtonTone::Danger => {
                tokens.ghost
            }
            IconButtonTone::Accent => tokens.accent,
        };
        let mut appearance = palette.resolve(state);
        if self.tone == IconButtonTone::Success {
            appearance.foreground = theme.colors.success;
        }
        if self.tone == IconButtonTone::Danger {
            appearance.foreground = theme.colors.destructive;
        }

        if matches!(
            self.tone,
            IconButtonTone::Plain | IconButtonTone::Success | IconButtonTone::Danger
        ) && self.enabled && design.deforms()
            && self.interaction_state.surface.is_animating()
        {
            appearance.background = theme.colors.surface_muted;
            appearance.border = Color::TRANSPARENT;
        }

        if state == ControlVisualState::Disabled {
            if let Some(disabled) =
                design.disabled_appearance(theme, self.tone != IconButtonTone::Accent)
            {
                return disabled;
            }
            appearance.background =
                color_with_opacity(appearance.background, theme.button.disabled_opacity);
            appearance.border =
                color_with_opacity(appearance.border, theme.button.disabled_opacity);
            appearance.foreground = match self.tone {
                IconButtonTone::Plain | IconButtonTone::Success | IconButtonTone::Danger => {
                    theme.colors.text_disabled
                }
                IconButtonTone::Accent => {
                    color_with_opacity(appearance.foreground, theme.button.disabled_opacity)
                }
            };
        } else if let Some(foreground) = self.foreground {
            appearance.foreground = foreground;
        }

        appearance
    }

    fn button(&self, theme: &Theme, icon_color: Color, radius: CornerRadius) -> Button {
        let size = self.resolved_size();
        let control_size = size.height(theme);
        let icon_size = size.icon_size(theme);

        let mut button = Button::with_interaction(self.interaction_state.button.clone())
            .content_padding(false)
            .style(ButtonStyle::Custom {
                background: Color::TRANSPARENT,
                hovered_background: Color::TRANSPARENT,
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground: icon_color,
            })
            .size(size)
            .radius(radius)
            .shadow(ShadowStyle::None)
            .alignment(ZStackAlignment::Center)
            .enabled(self.enabled)
            .accessibility_label_option(self.accessibility_label.clone())
            .content(
                Icon::new(self.icon)
                    .size(icon_size)
                    .color(icon_color)
                    .frame(control_size, control_size),
            );

        if let Some(on_click) = self.on_click.as_ref() {
            let on_click = Rc::clone(on_click);
            button = button.on_click(move || {
                (on_click.borrow_mut())();
            });
        }

        button
    }

    fn local_point(bounds: Rect, point: Point) -> Point {
        Point::new(
            point.x - bounds.origin.x - bounds.size.width / 2.0,
            point.y - bounds.origin.y - bounds.size.height / 2.0,
        )
    }
}

impl View for IconButton {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let appearance = self.appearance(context.theme);

        self.button(context.theme, appearance.foreground, context.theme.button.radius)
            .measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return;
        }

        let design = context.theme.button_design;
        let deforms = design.deforms() && context.theme.motion.omochi.enabled;
        if (!self.enabled || !deforms) && self.interaction_state.surface.is_animating() {
            self.interaction_state.surface.reset();
        }

        let appearance = self.appearance(context.theme);
        let target = design.radius(design.tokens(context.theme), self.visual_state()).resolve(
            &context.theme.radius,
            bounds.size.width,
            bounds.size.height,
        );
        let radius = if let Some(motion) = design.shape_motion(context.theme) {
            let (radius, next) = self.interaction_state.shape_feedback.animate_radius(
                target, motion, Instant::now(),
            );
            if let Some(next) = next {
                context.request_redraw_in_at(bounds, next);
            }
            radius
        } else {
            self.interaction_state.shape_feedback.reset();
            target
        };
        self.interaction_state
            .surface
            .paint(bounds, radius, appearance.background, context);

        self.button(context.theme, appearance.foreground, CornerRadius::Custom(radius))
            .paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if !self.enabled || !context.theme.button_design.deforms() || !context.theme.motion.omochi.enabled {
            if self.interaction_state.surface.is_animating() {
                self.interaction_state.surface.reset();
            }

            return self
                .button(context.theme, self.appearance(context.theme).foreground, context.theme.button.radius)
                .handle_event(bounds, event, context);
        }

        match event {
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if bounds.contains(*position) => {
                self.interaction_state
                    .surface
                    .begin(Self::local_point(bounds, *position));
            }
            ViewEvent::PointerMoved { position } if self.interaction_state.surface.is_active() => {
                self.interaction_state
                    .surface
                    .moved(Self::local_point(bounds, *position));
            }
            ViewEvent::PointerReleased {
                button: PointerButton::Primary,
                ..
            } if self.interaction_state.surface.is_active() => {
                self.interaction_state.surface.end();
            }
            ViewEvent::PointerLeft if self.interaction_state.surface.is_active() => {
                self.interaction_state.surface.end();
            }
            _ => {}
        }

        let appearance = self.appearance(context.theme);
        let result = self
            .button(context.theme, appearance.foreground, context.theme.button.radius)
            .handle_event(bounds, event, context);

        if self.interaction_state.surface.is_animating() {
            context.request_redraw_in(bounds.expanded(24.0));
        }

        result
    }
}

fn color_with_opacity(color: Color, opacity: f32) -> Color {
    let opacity = if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };

    color.with_alpha((color.alpha as f32 * opacity).round() as u8)
}

#[cfg(test)]
mod spacing_tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::typography::TextMeasurer;

    #[test]
    fn symbol_only_button_apis_share_target_and_artwork_padding() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            for size in [ButtonSize::Small, ButtonSize::Medium, ButtonSize::Large] {
                for symbol in [
                    SymbolName::ArrowBackward,
                    SymbolName::Plus,
                    SymbolName::More,
                ] {
                    let mut views: Vec<Box<dyn View>> = vec![
                        Box::new(Button::new("").leading_symbol(symbol).size(size)),
                        Box::new(IconButton::new(symbol).size(size)),
                        Box::new(super::super::MenuButton::new("More", symbol).size(size)),
                    ];
                    if size == ButtonSize::Small {
                        views.push(Box::new(IconButton::new(symbol)));
                    }
                    let mut reference = None;
                    for view in views {
                        let mut text = TextMeasurer::new();
                        let measured = view.measure(
                            Constraints::loose(Size::new(200., 100.)),
                            &mut MeasureContext {
                                theme: &theme,
                                typography: &theme.typography,
                                text_measurer: &mut text,
                            },
                        );
                        assert_eq!(
                            measured,
                            Size::new(size.height(&theme), size.height(&theme))
                        );
                        let bounds = Rect::new(10., 20., measured.width, measured.height);
                        let mut list = DisplayList::new();
                        view.paint(
                            bounds,
                            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
                        );
                        let svg = list
                            .commands()
                            .iter()
                            .find_map(|command| match command {
                                DrawCommand::DrawSvg { command } => Some(command),
                                _ => None,
                            })
                            .expect("symbol must paint");
                        let content = svg.svg.content_bounds();
                        let scale = svg.bounds.size.width / svg.svg.width();
                        let left = svg.bounds.origin.x + content.x * scale - bounds.origin.x;
                        let right = bounds.origin.x + bounds.size.width
                            - (svg.bounds.origin.x + (content.x + content.width) * scale);
                        assert!((left - right).abs() < 0.01);
                        assert!(
                            left >= (size.height(&theme) - size.icon_size(&theme)) * 0.5 - 0.01
                        );
                        if let Some(reference) = reference {
                            assert_eq!(svg.bounds, reference);
                        } else {
                            reference = Some(svg.bounds);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod success_tone_tests {
    use super::*;

    #[test]
    fn success_tone_has_no_rest_background_and_follows_both_themes() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let button = IconButton::new(SymbolName::Play).tone(IconButtonTone::Success);
            let rest = button.appearance(&theme);
            assert_eq!(rest.foreground, theme.colors.success);
            assert_eq!(rest.background.alpha, 0);
            let danger = IconButton::new(SymbolName::Stop)
                .tone(IconButtonTone::Danger)
                .appearance(&theme);
            assert_eq!(danger.foreground, theme.colors.destructive);
            assert_eq!(danger.background.alpha, 0);
            let disabled = button.enabled(false).appearance(&theme);
            assert_eq!(disabled.foreground, theme.colors.text_disabled);
        }
    }
}

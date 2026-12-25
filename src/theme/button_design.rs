use super::{
    ButtonTokens, Color, ControlAppearance, ControlVisualState, CornerRadius, Motion, ShadowSet,
    Theme,
};
use crate::{
    components::{ButtonSize, IconButtonTone, SplitButtonSize, SplitButtonStyle},
    typography::TextStyle,
};

/// Visual provider for ViewKit buttons. Input and accessibility stay on the button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonDesign {
    #[default]
    Omochi,
    Material3Expressive,
}

pub(crate) struct ButtonGroupTokens {
    pub gap: f32,
    pub pressed_width_growth: f32,
    pub overflow_tone: IconButtonTone,
}

pub(crate) struct SplitButtonTokens {
    pub gap: f32,
    pub height: f32,
    pub minimum_target_height: f32,
    pub leading_minimum: f32,
    pub trailing_width: f32,
    pub trailing_icon: f32,
    pub outer_radius: CornerRadius,
    pub inner_radius: f32,
    pub active_inner_radius: f32,
    pub outline_width: f32,
    pub label: Option<SplitButtonLabel>,
}

pub(crate) struct SplitButtonLabel {
    pub start_padding: f32,
    pub end_padding: f32,
    pub style: TextStyle,
}

impl ButtonDesign {
    /// Stable value used in the system appearance settings.
    pub const fn config_value(self) -> &'static str {
        match self {
            Self::Omochi => "omochi",
            Self::Material3Expressive => "material3-expressive",
        }
    }

    pub(crate) fn tokens(self, theme: &Theme) -> ButtonTokens {
        match self {
            Self::Omochi => theme.button,
            Self::Material3Expressive => super::material3::buttons(theme),
        }
    }

    pub(crate) fn radius(self, tokens: ButtonTokens, state: ControlVisualState) -> CornerRadius {
        match self {
            Self::Omochi => tokens.radius,
            Self::Material3Expressive if state == ControlVisualState::Pressed => {
                CornerRadius::Custom(super::material3::SMALL_RADIUS)
            }
            Self::Material3Expressive => CornerRadius::Full,
        }
    }

    pub(crate) fn split(self, theme: &Theme, size: SplitButtonSize) -> SplitButtonTokens {
        match self {
            Self::Omochi => SplitButtonTokens {
                gap: theme.spacing.extra_small,
                height: size.omochi_size().height(theme),
                minimum_target_height: 0.0,
                leading_minimum: theme.controls.touch_height,
                trailing_width: theme.controls.touch_height,
                trailing_icon: theme.layout.control_icon_size,
                outer_radius: theme.button.radius,
                inner_radius: theme.radius.small,
                active_inner_radius: theme.radius.medium,
                outline_width: theme.button.stroke_width,
                label: None,
            },
            Self::Material3Expressive => super::material3::split_button(theme, size),
        }
    }

    pub(crate) fn split_appearance(
        self,
        theme: &Theme,
        style: SplitButtonStyle,
        state: ControlVisualState,
    ) -> ControlAppearance {
        if self == Self::Material3Expressive {
            return super::material3::split_appearance(theme, style, state);
        }
        if state == ControlVisualState::Disabled {
            return ControlAppearance {
                background: if matches!(style, SplitButtonStyle::Outlined) {
                    Color::TRANSPARENT
                } else {
                    theme.colors.text_primary.with_alpha(31)
                },
                border: Color::TRANSPARENT,
                foreground: theme.colors.text_primary,
            };
        }
        match style {
            SplitButtonStyle::Filled => ControlAppearance {
                border: Color::TRANSPARENT,
                ..theme.button.primary.resolve(state)
            },
            SplitButtonStyle::Tonal | SplitButtonStyle::Elevated => ControlAppearance {
                border: Color::TRANSPARENT,
                ..theme.button.standard.resolve(state)
            },
            SplitButtonStyle::Outlined => ControlAppearance {
                border: theme.colors.border,
                ..theme.button.ghost.resolve(state)
            },
        }
    }

    pub(crate) fn split_elevation(
        self,
        theme: &Theme,
        style: SplitButtonStyle,
        state: ControlVisualState,
    ) -> Option<ShadowSet> {
        if !matches!(style, SplitButtonStyle::Elevated) || state == ControlVisualState::Disabled {
            return None;
        }
        Some(match self {
            Self::Omochi => theme.shadows.card,
            Self::Material3Expressive => super::material3::split_elevation(theme, state),
        })
    }

    pub(crate) fn compact_padding(self, theme: &Theme) -> f32 {
        match self {
            Self::Omochi => theme.button.horizontal_padding,
            Self::Material3Expressive => 12.0,
        }
    }

    pub(crate) fn icon_gap(self, theme: &Theme) -> f32 {
        match self {
            Self::Omochi => theme.spacing.extra_small,
            Self::Material3Expressive => 8.0,
        }
    }

    pub(crate) fn standard_group(self, theme: &Theme) -> ButtonGroupTokens {
        match self {
            Self::Omochi => ButtonGroupTokens {
                gap: theme.spacing.small,
                pressed_width_growth: 0.0,
                overflow_tone: IconButtonTone::Plain,
            },
            Self::Material3Expressive => super::material3::STANDARD_BUTTON_GROUP,
        }
    }

    pub(crate) fn deforms(self) -> bool {
        matches!(self, Self::Omochi)
    }

    pub(crate) fn shape_motion(self, theme: &Theme) -> Option<Motion> {
        match self {
            Self::Omochi => None,
            Self::Material3Expressive => Some(theme.motion.toggle),
        }
    }

    pub(crate) fn disabled_appearance(
        self,
        theme: &Theme,
        text_only: bool,
    ) -> Option<ControlAppearance> {
        match self {
            Self::Omochi => None,
            Self::Material3Expressive => {
                let on_surface = theme.colors.text_primary;
                let background = if text_only {
                    Color::TRANSPARENT
                } else {
                    on_surface.with_alpha(31)
                };
                Some(ControlAppearance {
                    background,
                    foreground: on_surface.with_alpha(97),
                    border: Color::TRANSPARENT,
                })
            }
        }
    }
}

impl SplitButtonSize {
    pub(crate) const fn omochi_size(self) -> ButtonSize {
        match self {
            Self::ExtraSmall => ButtonSize::Small,
            Self::Small => ButtonSize::Large,
            Self::Medium | Self::Large | Self::ExtraLarge => ButtonSize::Touch,
        }
    }
}

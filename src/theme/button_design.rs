use super::{ButtonTokens, Color, ControlAppearance, ControlVisualState, CornerRadius, Motion, Theme};

/// Visual provider for ViewKit buttons. Input and accessibility stay on the button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonDesign {
    #[default]
    Omochi,
    Material3Expressive,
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

    pub(crate) fn compact_padding(self, theme: &Theme) -> f32 {
        match self {
            Self::Omochi => theme.spacing.small,
            Self::Material3Expressive => 12.0,
        }
    }

    pub(crate) fn icon_gap(self, theme: &Theme) -> f32 {
        match self {
            Self::Omochi => theme.spacing.extra_small,
            Self::Material3Expressive => 8.0,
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

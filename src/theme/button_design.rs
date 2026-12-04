use std::time::Duration;

use super::{
    ButtonPalette, ButtonTokens, Color, ControlAppearance, ControlVisualState, CornerRadius,
    ShadowStyle, Theme,
};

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
            Self::Material3Expressive => {
                MaterialButtonColors::for_theme(theme).tokens(theme.button)
            }
        }
    }

    pub(crate) fn radius(self, tokens: ButtonTokens, state: ControlVisualState) -> CornerRadius {
        match self {
            Self::Omochi => tokens.radius,
            Self::Material3Expressive if state == ControlVisualState::Pressed => {
                CornerRadius::Custom(8.0)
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

    pub(crate) fn shape_response(self, theme: &Theme) -> Option<Duration> {
        match self {
            Self::Omochi => None,
            Self::Material3Expressive => Some(theme.motion.fast.duration),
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
                Some(appearance(background, on_surface.with_alpha(97)))
            }
        }
    }
}

struct MaterialButtonColors {
    primary: Color,
    on_primary: Color,
    secondary_container: Color,
    on_secondary_container: Color,
    error_container: Color,
    on_error_container: Color,
}

impl MaterialButtonColors {
    fn for_theme(theme: &Theme) -> Self {
        let dark = theme.colors.background == Theme::DARK.colors.background;
        let mut roles = if dark {
            Self {
                primary: Color::rgb(208, 188, 255),
                on_primary: Color::rgb(56, 30, 114),
                secondary_container: Color::rgb(74, 68, 88),
                on_secondary_container: Color::rgb(232, 222, 248),
                error_container: Color::rgb(140, 29, 24),
                on_error_container: Color::rgb(249, 222, 220),
            }
        } else {
            Self {
                primary: Color::rgb(103, 80, 164),
                on_primary: Color::WHITE,
                secondary_container: Color::rgb(232, 222, 248),
                on_secondary_container: Color::rgb(29, 25, 43),
                error_container: Color::rgb(249, 222, 220),
                on_error_container: Color::rgb(65, 14, 11),
            }
        };
        let base = if dark { Theme::DARK } else { Theme::LIGHT };
        if theme.colors.accent != base.colors.accent {
            roles.primary = theme.colors.accent;
            roles.on_primary = roles.primary.readable_foreground();
        }
        roles
    }

    fn tokens(self, base: ButtonTokens) -> ButtonTokens {
        let primary = state_palette(self.primary, self.on_primary);
        ButtonTokens {
            standard: state_palette(self.secondary_container, self.on_secondary_container),
            primary,
            accent: primary,
            ghost: ButtonPalette {
                rest: appearance(Color::TRANSPARENT, self.primary),
                hovered: appearance(self.primary.with_alpha(20), self.primary),
                pressed: appearance(self.primary.with_alpha(26), self.primary),
            },
            danger: state_palette(self.error_container, self.on_error_container),
            horizontal_padding: 16.0,
            stroke_width: 0.0,
            focus_ring: self.primary,
            disabled_opacity: 0.38,
            shadow: ShadowStyle::None,
            pressed_shadow: ShadowStyle::None,
            omochi_shadow: ShadowStyle::None,
            ..base
        }
    }
}

fn appearance(background: Color, foreground: Color) -> ControlAppearance {
    ControlAppearance {
        background,
        foreground,
        border: Color::TRANSPARENT,
    }
}

fn state_palette(background: Color, foreground: Color) -> ButtonPalette {
    ButtonPalette {
        rest: appearance(background, foreground),
        hovered: appearance(state_layer(background, foreground, 8), foreground),
        pressed: appearance(state_layer(background, foreground, 10), foreground),
    }
}

fn state_layer(base: Color, layer: Color, percent: u16) -> Color {
    let blend =
        |a: u8, b: u8| ((u16::from(a) * (100 - percent) + u16::from(b) * percent + 50) / 100) as u8;
    Color::rgb(
        blend(base.red, layer.red),
        blend(base.green, layer.green),
        blend(base.blue, layer.blue),
    )
}

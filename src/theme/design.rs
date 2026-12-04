use super::{Color, CornerRadius, ShadowStyle, Theme};
use crate::components::FloatingToolbarStyle;

pub(crate) struct FloatingToolbarTokens {
    pub thickness: f32,
    pub padding: f32,
    pub surface: Color,
    pub content: Color,
    pub radius: CornerRadius,
    pub shadow: ShadowStyle,
}

pub(crate) struct DockedToolbarTokens {
    pub height: f32,
    pub inset: f32,
    pub spacing: f32,
    pub surface: Color,
}

/// Selects the appearance of the entire ViewKit interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DesignSystem {
    #[default]
    Material3Expressive,
    Omochi,
}

impl DesignSystem {
    pub(crate) fn docked_toolbar(self, theme: &Theme) -> DockedToolbarTokens {
        match self {
            Self::Material3Expressive => super::material3::docked_toolbar(theme),
            Self::Omochi => DockedToolbarTokens {
                height: theme.layout.bottom_bar_height,
                inset: theme.spacing.extra_large,
                spacing: theme.spacing.extra_small,
                surface: theme.colors.surface_subtle,
            },
        }
    }

    pub const fn config_value(self) -> &'static str {
        match self {
            Self::Material3Expressive => "material3-expressive",
            Self::Omochi => "omochi",
        }
    }

    pub fn from_config_value(value: &str) -> Option<Self> {
        match value.trim() {
            "material3-expressive" => Some(Self::Material3Expressive),
            "omochi" => Some(Self::Omochi),
            _ => None,
        }
    }

    pub const fn theme(self, dark: bool) -> Theme {
        match (self, dark) {
            (Self::Material3Expressive, false) => Theme::MATERIAL_LIGHT,
            (Self::Material3Expressive, true) => Theme::MATERIAL_DARK,
            (Self::Omochi, false) => Theme::LIGHT,
            (Self::Omochi, true) => Theme::DARK,
        }
    }

    pub(crate) fn floating_toolbar(
        self,
        theme: &Theme,
        style: FloatingToolbarStyle,
    ) -> FloatingToolbarTokens {
        match self {
            Self::Material3Expressive => super::material3::floating_toolbar(theme, style),
            Self::Omochi => FloatingToolbarTokens {
                thickness: theme.layout.top_bar_height,
                padding: theme.spacing.small,
                surface: match style {
                    FloatingToolbarStyle::Standard => theme.colors.elevated_surface,
                    FloatingToolbarStyle::Vibrant => theme.colors.accent_soft,
                },
                content: theme.colors.text_primary,
                radius: CornerRadius::Large,
                shadow: ShadowStyle::Floating,
            },
        }
    }
}

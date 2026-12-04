use super::Theme;

/// Selects the appearance of the entire ViewKit interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DesignSystem {
    #[default]
    Material3Expressive,
    Omochi,
}

impl DesignSystem {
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
}

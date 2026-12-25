use super::{CornerRadius, FigmaTokens};

/// Shared size categories for controls placed together in native forms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
    /// 指で操作するための最小寸法。
    Touch,
}

impl ControlSize {
    pub const fn height(self, metrics: &ControlMetrics) -> f32 {
        match self {
            Self::Small => metrics.small_height,
            Self::Medium => metrics.height,
            Self::Large => metrics.large_height,
            Self::Touch => metrics.touch_height,
        }
    }
}

/// omochiの独立した操作面（ボタン・入力欄）の寸法。
/// 初期の調整値です。アプリが明示した寸法やシステム装飾の寸法は置き換えません。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlMetrics {
    pub small_height: f32,
    pub height: f32,
    pub large_height: f32,
    pub touch_height: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub button_min_width: f32,
}

impl ControlMetrics {
    pub const HORIZONTAL_PADDING: f32 = FigmaTokens::SPACING.space_12;
    pub const RADIUS: CornerRadius = CornerRadius::Custom(9.0);
    pub const DEFAULT: Self = Self {
        small_height: FigmaTokens::SPACING.space_24,
        height: 30.0, // omochi/playground/button: actual surface height, excluding SVG margins.
        large_height: FigmaTokens::SPACING.space_32,
        touch_height: 44.0,
        font_size: 13.0,
        line_height: 18.0,
        button_min_width: FigmaTokens::SPACING.space_64,
    };
}

/// Density for native rows. Content may grow beyond the minimum when text wraps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowDensity {
    /// Dense pointer-driven lists, never taller than regular rows.
    Compact,
    /// Standard desktop rows, using the theme's list minimum.
    #[default]
    Regular,
    /// Larger touch targets, with 64px minimum height.
    Touch,
}
impl RowDensity {
    /// Resolves the minimum logical height from the common spacing system.
    pub fn minimum_height(self, regular: f32) -> f32 {
        match self {
            Self::Compact => FigmaTokens::SPACING.space_32.min(regular * 0.8),
            Self::Regular => regular,
            Self::Touch => FigmaTokens::SPACING.space_64,
        }
    }
    /// Resolves vertical and horizontal row insets from the base row padding.
    pub fn padding(self, regular: f32) -> f32 {
        regular
            * match self {
                Self::Compact => 0.5,
                Self::Regular => 1.0,
                Self::Touch => 1.5,
            }
    }
}

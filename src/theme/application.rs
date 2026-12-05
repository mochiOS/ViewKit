use super::{Color, ColorTokens, CornerRadius, FigmaTokens, ShadowSet, ShadowStyle, ShadowTokens};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnackbarTokens {
    pub background: Color,
    pub foreground: Color,
    pub action: Color,
    pub radius: CornerRadius,
    pub shadow: ShadowStyle,
    pub maximum_width: f32,
    pub minimum_height: f32,
    pub multiline_height: f32,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
}

impl SnackbarTokens {
    pub(super) const fn from_shell(shell: ShellTokens, inverse_action: Color) -> Self {
        Self {
            background: shell.inverse_surface.with_alpha(255),
            foreground: shell.inverse_text,
            action: inverse_action,
            radius: CornerRadius::Small,
            shadow: ShadowStyle::Floating,
            maximum_width: 600.0,
            minimum_height: 48.0,
            multiline_height: 68.0,
            horizontal_padding: 16.0,
            vertical_padding: 6.0,
        }
    }
}

/// Colors and elevation used by desktop-shell surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellTokens {
    /// ウィンドウとDockなどのデスクトップ面で共通の角丸半径です。
    pub desktop_corner_radius: f32,
    pub bar_background: Color,
    pub window_background: Color,
    pub window_border: Color,
    /// Quiet outline retained when another window owns focus.
    pub inactive_window_border: Color,
    pub title_bar_background: Color,
    pub title_bar_border: Color,
    pub primary_text: Color,
    /// Title foreground when another window owns focus.
    pub inactive_title: Color,
    /// Resting window-control foreground when another window owns focus.
    pub inactive_control: Color,
    pub secondary_text: Color,
    pub tertiary_text: Color,
    pub control: Color,
    pub control_hover: Color,
    pub close_hover: Color,
    pub close_pressed: Color,
    pub content_background: Color,
    /// 互換用の別名。新しいモーダルには `Theme::dialog.backdrop` を使う。
    pub scrim: Color,
    pub panel_background: Color,
    pub panel_border: Color,
    pub field_background: Color,
    pub field_border: Color,
    pub selection_soft: Color,
    pub selection_border: Color,
    pub item_hover: Color,
    pub item_enabled: Color,
    pub item_disabled: Color,
    pub inverse_surface: Color,
    pub inverse_text: Color,
    pub action: Color,
    pub action_hover: Color,
    pub action_pressed: Color,
    pub alert: Color,
    pub inactive_window_shadow: ShadowSet,
    pub active_window_shadow: ShadowSet,
    pub panel_shadow: ShadowSet,
}

impl ShellTokens {
    pub const LIGHT: Self = Self {
        desktop_corner_radius: super::window_elevation::CORNER_RADIUS,
        bar_background: Color::rgba(250, 250, 250, 100),
        window_background: Color::rgb(255, 255, 255),
        window_border: Color::rgba(0, 0, 0, super::window_elevation::BORDER_ALPHA),
        inactive_window_border: Color::rgba(
            0,
            0,
            0,
            super::window_elevation::INACTIVE_BORDER_ALPHA,
        ),
        title_bar_background: FigmaTokens::LIGHT.background.secondary,
        title_bar_border: Color::rgba(0, 0, 0, 12),
        primary_text: Color::from_rgb_hex(0x191919),
        inactive_title: Color::from_rgb_hex(0x707070),
        inactive_control: Color::from_rgb_hex(0x808080),
        secondary_text: Color::from_rgb_hex(0x595959),
        tertiary_text: Color::rgba(60, 60, 67, 190),
        control: Color::from_rgb_hex(0x202020),
        control_hover: Color::rgba(0, 0, 0, 17),
        close_hover: Color::from_rgb_hex(0xe81123),
        close_pressed: Color::from_rgb_hex(0xc50f1f),
        content_background: Color::from_rgb_hex(0xfafafa),
        scrim: super::control::modal_backdrop(FigmaTokens::LIGHT.background.primary),
        panel_background: FigmaTokens::LIGHT.background.elevated,
        panel_border: FigmaTokens::LIGHT.border.default,
        field_background: Color::rgba(255, 255, 255, 232),
        field_border: Color::rgba(0, 0, 0, 30),
        selection_soft: Color::rgba(0, 122, 255, 28),
        selection_border: Color::rgba(0, 122, 255, 72),
        item_hover: Color::rgba(0, 0, 0, 12),
        item_enabled: Color::rgba(0, 0, 0, 14),
        item_disabled: Color::rgba(0, 0, 0, 5),
        inverse_surface: Color::rgba(38, 38, 38, 230),
        inverse_text: Color::WHITE,
        action: Color::from_rgb_hex(0x1a73e8),
        action_hover: Color::from_rgb_hex(0x2878d0),
        action_pressed: Color::from_rgb_hex(0x1557b0),
        alert: Color::from_rgb_hex(0xd93025),
        inactive_window_shadow: ShadowSet::single(super::shadow::window_layer(
            super::window_elevation::INACTIVE[0],
        )),
        active_window_shadow: ShadowTokens::DEFAULT.window,
        panel_shadow: ShadowTokens::DEFAULT.floating,
    };

    pub const DARK: Self = Self {
        desktop_corner_radius: super::window_elevation::CORNER_RADIUS,
        bar_background: Color::rgba(28, 28, 30, 180),
        window_background: Color::rgb(36, 36, 38),
        window_border: Color::rgba(255, 255, 255, 38),
        inactive_window_border: Color::rgba(255, 255, 255, 24),
        title_bar_background: FigmaTokens::DARK.background.secondary,
        title_bar_border: Color::rgba(255, 255, 255, 12),
        primary_text: Color::from_rgb_hex(0xf5f5f7),
        inactive_title: Color::from_rgb_hex(0xa0a0a4),
        inactive_control: Color::from_rgb_hex(0x929296),
        secondary_text: Color::from_rgb_hex(0xb8b8bc),
        tertiary_text: Color::rgba(235, 235, 245, 175),
        control: Color::from_rgb_hex(0xf5f5f7),
        control_hover: Color::rgba(255, 255, 255, 24),
        close_hover: Color::from_rgb_hex(0xff453a),
        close_pressed: Color::from_rgb_hex(0xd9362e),
        content_background: Color::from_rgb_hex(0x242426),
        scrim: super::control::modal_backdrop(FigmaTokens::DARK.background.primary),
        panel_background: FigmaTokens::DARK.background.elevated,
        panel_border: FigmaTokens::DARK.border.default,
        field_background: Color::rgba(58, 58, 60, 232),
        field_border: Color::rgba(255, 255, 255, 35),
        selection_soft: Color::rgba(10, 132, 255, 48),
        selection_border: Color::rgba(10, 132, 255, 112),
        item_hover: Color::rgba(255, 255, 255, 18),
        item_enabled: Color::rgba(255, 255, 255, 22),
        item_disabled: Color::rgba(255, 255, 255, 8),
        inverse_surface: Color::rgba(245, 245, 247, 235),
        inverse_text: Color::from_rgb_hex(0x1d1d1f),
        action: Color::from_rgb_hex(0x409cff),
        action_hover: Color::from_rgb_hex(0x64adff),
        action_pressed: Color::from_rgb_hex(0x0a84ff),
        alert: Color::from_rgb_hex(0xff453a),
        inactive_window_shadow: Self::LIGHT.inactive_window_shadow,
        active_window_shadow: Self::LIGHT.active_window_shadow,
        panel_shadow: Self::LIGHT.panel_shadow,
    };
}

/// Colors used by file and object browsers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrowserTokens {
    pub window_background: Color,
    pub toolbar_background: Color,
    pub sidebar_background: Color,
    pub content_background: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub row_hover: Color,
    pub selection: Color,
    pub on_selection: Color,
    pub field_background: Color,
    pub field_focused: Color,
    pub disabled: Color,
    pub sidebar_selection: Color,
    pub sidebar_hover: Color,
    pub list_header: Color,
    pub control_hover: Color,
    pub control_selection: Color,
    pub control_selection_hover: Color,
}

impl BrowserTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            window_background: colors.background,
            toolbar_background: colors.surface_subtle,
            sidebar_background: colors.surface_subtle,
            content_background: colors.surface,
            border: colors.border,
            text_primary: colors.text_primary,
            text_secondary: colors.text_secondary,
            row_hover: colors.surface_subtle,
            selection: colors.accent,
            on_selection: Color::WHITE,
            field_background: colors.surface_muted,
            field_focused: colors.surface,
            disabled: colors.text_disabled,
            sidebar_selection: colors.accent_soft,
            sidebar_hover: colors.surface_muted,
            list_header: colors.surface_subtle,
            control_hover: colors.surface_muted,
            control_selection: colors.accent_soft,
            control_selection_hover: colors.surface_subtle,
        }
    }
}

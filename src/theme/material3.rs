//! Material color roles and the mochiOS desktop adaptation.
//!
//! Reference: https://m3.material.io/styles/color/the-color-system/
//! Role values were generated with Google Material Color Utilities 0.3.0
//! (Tonal Spot, seed #386b9c, contrast 0). HCT chromas are 36 for primary,
//! 0 in light and 11 in dark for secondary, 16 for tertiary (+40° hue),
//! and 0/5 for neutral/neutral-variant.
//! Sizes below are logical desktop units. Touch controls use a larger target.

use super::button_design::ButtonGroupTokens;
use super::{
    BrowserTokens, ButtonDesign, Color, ColorTokens, ControlAppearance, ControlMetrics,
    ControlVisualState, CornerRadius, DesignSystem, Motion, MotionTokens, RadiusTokens, Shadow,
    ShadowSet, ShadowStyle, ShellTokens, SnackbarTokens, Theme,
};
use crate::{
    components::{
        FloatingToolbarStyle, IconButtonTone, NavigationPresentation, SplitButtonSize,
        SplitButtonStyle, SymbolSet,
    },
    geometry::Size,
    typography::{FontFamily, FontWeight, TextRole, TextStyle, Typography},
};

pub(super) const SMALL_RADIUS: f32 = 8.0;
// StandardButtonGroupSmallTokens 41.1.19 uses Space150 and 15% expansion.
pub(super) const STANDARD_BUTTON_GROUP: ButtonGroupTokens = ButtonGroupTokens {
    gap: 12.0,
    pressed_width_growth: 0.15,
    overflow_tone: IconButtonTone::Accent,
};

pub(super) fn navigation_tabs(theme: &Theme) -> super::design::NavigationTabTokens {
    // Reference: https://m3.material.io/components/tabs/specs
    // AndroidX PrimaryNavigationTabTokens v0_162 and TabRowDefaults.PrimaryIndicator.
    super::design::NavigationTabTokens {
        height: 48.0,
        surface: theme.colors.background,
        divider: theme.colors.border,
        selected: theme.colors.accent,
        unselected: theme.colors.text_secondary,
        disabled: theme.colors.text_disabled,
        minimum_indicator_width: 24.0,
        indicator_height: 3.0,
        indicator_radius: 3.0,
        hover_opacity: 20,
        press_opacity: 26,
    }
}

pub(super) fn navigation(theme: &Theme, presentation: NavigationPresentation) -> super::design::NavigationTokens {
    use NavigationPresentation::*;
    let roles = roles(theme.is_dark());
    // NavigationRail and NavigationDrawer tokens. The standard drawer is inline.
    let (width, minimum_item_height, top, horizontal_inset, icon_label_gap) = match presentation {
        CollapsedRail => (96.0, 64.0, 44.0, 16.0, 4.0),
        ExpandedRail => (220.0, 56.0, 44.0, 20.0, 8.0),
        Drawer => (360.0, 56.0, 12.0, 12.0, 12.0),
    };
    super::design::NavigationTokens {
        width,
        minimum_item_height,
        top,
        gap: 4.0,
        horizontal_inset,
        icon_size: 24.0,
        icon_label_gap,
        collapsed_indicator: Size::new(56.0, 32.0),
        surface: roles.surface,
        indicator: roles.secondary_container,
        selected_icon: roles.on_secondary_container,
        selected_label: if matches!(presentation, CollapsedRail) {
            roles.secondary
        } else {
            roles.on_secondary_container
        },
        inactive: roles.on_surface_variant,
        indicator_radius: CornerRadius::Full,
        container_radii: if matches!(presentation, Drawer) {
            [0.0, 16.0, 16.0, 0.0]
        } else {
            [0.0; 4]
        },
    }
}

pub(super) fn modal_wide_navigation_rail(
    theme: &Theme,
    mut navigation: super::design::NavigationTokens,
) -> super::design::ModalRailTokens {
    // NavigationRailExpandedTokens 41.1.19 and the wide rail's modal behavior.
    navigation.surface = roles(theme.is_dark()).container;
    navigation.container_radii = [16.0; 4];
    super::design::ModalRailTokens {
        maximum_width: 360.0,
        toggle_size: 48.0,
        toggle_inset: 24.0,
        header_gap: 4.0,
        label_transition: 0.3,
        shadow: ShadowStyle::Custom(ShadowSet::double(
            Shadow::new(Color::BLACK.with_alpha(38), 0.0, 2.0, 6.0, 2.0),
            Shadow::new(Color::BLACK.with_alpha(77), 0.0, 1.0, 2.0, 0.0),
        )),
        panel: super::design::ModalDrawerTokens {
            navigation,
            scrim: Color::BLACK.with_alpha(82),
            open: theme.motion.menu,
            close: theme.motion.menu_dismiss,
        },
    }
}

pub(super) fn modal_navigation_drawer(
    theme: &Theme,
    mut navigation: super::design::NavigationTokens,
) -> super::design::ModalDrawerTokens {
    navigation.surface = roles(theme.is_dark()).container_low;
    super::design::ModalDrawerTokens {
        navigation,
        // Material uses the Scrim role at 32% opacity.
        scrim: Color::BLACK.with_alpha(82),
        open: theme.motion.menu,
        close: theme.motion.menu_dismiss,
    }
}

pub(super) fn docked_toolbar(theme: &Theme) -> super::design::DockedToolbarTokens {
    // AndroidX DockedToolbarTokens 14_0_0. AppCore retains desktop-sized actions.
    super::design::DockedToolbarTokens {
        height: 64.0,
        inset: 16.0,
        spacing: 4.0,
        surface: roles(theme.is_dark()).container,
    }
}

pub(super) fn floating_toolbar(
    theme: &Theme,
    style: FloatingToolbarStyle,
) -> super::design::FloatingToolbarTokens {
    let roles = roles(theme.is_dark());
    let (surface, content) = match style {
        FloatingToolbarStyle::Standard => (roles.container, roles.on_surface_variant),
        FloatingToolbarStyle::Vibrant => {
            let surface = theme.colors.accent_soft;
            let foreground = roles.on_primary_container;
            let foreground = if foreground.contrast_ratio(surface) >= 4.5 {
                foreground
            } else {
                surface.readable_foreground()
            };
            (surface, foreground)
        }
    };
    // FloatingToolbarTokens 41.1.19 uses 64 logical units with Space100 insets.
    super::design::FloatingToolbarTokens {
        thickness: 64.0,
        padding: 8.0,
        surface,
        content,
        radius: CornerRadius::Full,
        shadow: ShadowStyle::Floating,
    }
}

/// Desktop system-keyboard adaptation using the Material surface and emphasis roles.
/// The installed layout still owns symbols, input mapping and hit geometry.
pub(super) fn software_keyboard(theme: &Theme) -> super::design::SoftwareKeyboardTokens {
    let roles = roles(theme.is_dark());
    super::design::SoftwareKeyboardTokens {
        tray: roles.container_high,
        floating_radius: CornerRadius::ExtraLarge,
        floating_shadow: ShadowStyle::Floating,
        key_radius: CornerRadius::Medium,
        pressed_radius: CornerRadius::Small,
        key: palette(roles.container_lowest, roles.on_surface),
        modifier: palette(roles.secondary_container, roles.on_secondary_container),
        latched_shift: appearance(roles.primary_container, roles.on_primary_container),
        key_label: TextRole::TitleMedium,
        wide_key_label: TextRole::Label,
        modifier_label: TextRole::TitleSmall,
        outline: theme.show_button_boundaries.then_some(roles.outline),
    }
}

pub(super) fn search_bar(theme: &Theme) -> super::design::SearchBarTokens {
    let roles = roles(theme.is_dark());
    // SearchBarTokens 41.1.19. Use the desktop body style with enough height
    // for the same capsule and leading icon at large accessibility text sizes.
    let border = if theme.show_button_boundaries { roles.outline } else { Color::TRANSPARENT };
    super::design::SearchBarTokens {
        height: 56.0,
        icon_size: 24.0,
        icon_gap: 16.0,
        hovered_surface: Some(roles.on_surface.with_alpha(20).over(roles.container_high)),
        // SearchViewTokens 41.1.19: Space25 and CornerMedium for docked results.
        docked_results: Some(crate::components::DockedSearchResultsStyle {
            gap: 2.0,
            corner_radius: CornerRadius::Medium,
        }),
        field: super::TextFieldTokens {
            background: roles.container_high,
            disabled_background: roles.on_surface.with_alpha(31),
            border,
            hovered_border: border,
            focused_border: border,
            foreground: roles.on_surface,
            leading_foreground: roles.on_surface,
            placeholder_foreground: roles.on_surface_variant,
            disabled_foreground: roles.on_surface.with_alpha(97),
            focus_ring: roles.secondary,
            horizontal_padding: 16.0,
            text_offset_y: 0.0,
            radius: CornerRadius::Full,
            ..theme.text_field
        },
    }
}

pub(super) fn chip(theme: &Theme) -> super::design::ChipTokens {
    let roles = roles(theme.is_dark());
    // AndroidX ChipsTokens 37.2.1 and the Material elevated chip levels.
    // The 32-unit face has a separate 48-unit accessible activation target.
    super::design::ChipTokens {
        height: 32.0,
        target: 48.0,
        label_inset: 16.0,
        icon_inset: 8.0,
        vertical_padding: 6.0,
        icon_gap: 8.0,
        icon_size: 18.0,
        label: roles.on_surface_variant,
        container: roles.container_low,
        selected_label: roles.on_secondary_container,
        selected_container: roles.secondary_container,
        outline: roles.outline_variant,
        disabled: roles.on_surface,
        focus: roles.secondary,
        rest_radius: CornerRadius::Medium,
        selected_radius: CornerRadius::Full,
        pressed_radius: CornerRadius::Small,
        elevation: ShadowStyle::Custom(ShadowSet::double(
            Shadow::new(Color::BLACK.with_alpha(38), 0.0, 1.0, 3.0, 1.0),
            Shadow::new(Color::BLACK.with_alpha(77), 0.0, 1.0, 2.0, 0.0),
        )),
        hover_elevation: ShadowStyle::Custom(ShadowSet::double(
            Shadow::new(Color::BLACK.with_alpha(38), 0.0, 2.0, 6.0, 2.0),
            Shadow::new(Color::BLACK.with_alpha(77), 0.0, 1.0, 2.0, 0.0),
        )),
    }
}

pub(super) fn split_button(
    theme: &Theme,
    size: SplitButtonSize,
) -> super::button_design::SplitButtonTokens {
    use super::button_design::{SplitButtonLabel, SplitButtonTokens};
    // AndroidX SplitButton tokens, v18_0_18. Typography follows ButtonDefaults.textStyleFor.
    let (height, trailing_width, trailing_icon, (inner_radius, active_inner_radius), padding) =
        match size {
            SplitButtonSize::ExtraSmall => (32.0, 48.0, 22.0, (4.0, 8.0), (12.0, 10.0)),
            SplitButtonSize::Small => (40.0, 48.0, 22.0, (4.0, 12.0), (16.0, 12.0)),
            SplitButtonSize::Medium => (56.0, 56.0, 26.0, (4.0, 12.0), (24.0, 24.0)),
            SplitButtonSize::Large => (96.0, 96.0, 38.0, (8.0, 20.0), (48.0, 48.0)),
            SplitButtonSize::ExtraLarge => (136.0, 136.0, 50.0, (12.0, 20.0), (64.0, 64.0)),
        };
    let label_style = match size {
        SplitButtonSize::ExtraSmall | SplitButtonSize::Small => theme.typography.label,
        SplitButtonSize::Medium => theme.typography.title_medium,
        SplitButtonSize::Large => style(24.0, 32.0, FontWeight::REGULAR, 0.0),
        SplitButtonSize::ExtraLarge => style(32.0, 40.0, FontWeight::REGULAR, 0.0),
    };
    SplitButtonTokens {
        gap: 2.0,
        height,
        minimum_target_height: 48.0,
        leading_minimum: 48.0,
        trailing_width,
        trailing_icon,
        outer_radius: CornerRadius::Full,
        inner_radius,
        active_inner_radius,
        outline_width: 1.0,
        label: Some(SplitButtonLabel {
            start_padding: padding.0,
            end_padding: padding.1,
            style: label_style,
        }),
    }
}

pub(super) fn split_appearance(
    theme: &Theme,
    style: SplitButtonStyle,
    state: ControlVisualState,
) -> ControlAppearance {
    let colors = theme.colors;
    if state == ControlVisualState::Disabled {
        return match style {
            SplitButtonStyle::Outlined => ControlAppearance {
                border: colors.border.with_alpha(26),
                ..appearance(Color::TRANSPARENT, colors.text_secondary)
            },
            SplitButtonStyle::Elevated => {
                appearance(colors.text_primary.with_alpha(26), colors.text_secondary)
            }
            _ => appearance(colors.text_primary.with_alpha(31), colors.text_primary),
        };
    }
    let opacity = match state {
        ControlVisualState::Hovered => 20,
        ControlVisualState::Pressed | ControlVisualState::Focused => 26,
        _ => 0,
    };
    match style {
        SplitButtonStyle::Filled => buttons(theme).primary.resolve(state),
        SplitButtonStyle::Tonal => buttons(theme).standard.resolve(state),
        SplitButtonStyle::Outlined => ControlAppearance {
            border: colors.border,
            ..appearance(colors.text_secondary.with_alpha(opacity), colors.text_secondary)
        },
        SplitButtonStyle::Elevated => appearance(
            colors.accent.with_alpha(opacity).over(colors.surface_subtle),
            colors.accent,
        ),
    }
}

pub(super) fn split_elevation(theme: &Theme, state: ControlVisualState) -> ShadowSet {
    // AndroidX ElevatedButtonTokens uses level 1 at rest/press and level 2 on hover.
    if state == ControlVisualState::Hovered {
        ShadowSet::double(
            Shadow::new(Color::BLACK.with_alpha(28), 0.0, 1.0, 3.0, 0.0),
            Shadow::new(Color::BLACK.with_alpha(16), 0.0, 3.0, 5.0, 0.0),
        )
    } else {
        theme.shadows.card
    }
}

#[derive(Clone, Copy)]
struct Roles {
    primary: Color,
    on_primary: Color,
    primary_container: Color,
    on_primary_container: Color,
    secondary: Color,
    secondary_container: Color,
    on_secondary_container: Color,
    tertiary: Color,
    tertiary_container: Color,
    on_tertiary_container: Color,
    error: Color,
    on_error: Color,
    error_container: Color,
    on_error_container: Color,
    surface: Color,
    container_lowest: Color,
    container_low: Color,
    container: Color,
    container_high: Color,
    container_highest: Color,
    on_surface: Color,
    on_surface_variant: Color,
    outline: Color,
    outline_variant: Color,
    inverse_surface: Color,
    inverse_on_surface: Color,
    inverse_primary: Color,
}

const fn rgb(value: u32) -> Color {
    Color::from_rgb_hex(value)
}

const LIGHT: Roles = Roles {
    primary: rgb(0x34618d),
    on_primary: rgb(0xffffff),
    primary_container: rgb(0xd0e4ff),
    on_primary_container: rgb(0x164974),
    secondary: rgb(0x5e5e5e),
    secondary_container: rgb(0xe2e2e2),
    on_secondary_container: rgb(0x474747),
    tertiary: rgb(0x5f5c71),
    tertiary_container: rgb(0xe5dff9),
    on_tertiary_container: rgb(0x474459),
    error: rgb(0xba1a1a),
    on_error: rgb(0xffffff),
    error_container: rgb(0xffdad6),
    on_error_container: rgb(0x93000a),
    surface: rgb(0xf9f9f9),
    container_lowest: rgb(0xffffff),
    container_low: rgb(0xf3f3f3),
    container: rgb(0xeeeeee),
    container_high: rgb(0xe8e8e8),
    container_highest: rgb(0xe2e2e2),
    on_surface: rgb(0x1b1b1b),
    on_surface_variant: rgb(0x45474b),
    outline: rgb(0x75777b),
    outline_variant: rgb(0xc5c6cb),
    inverse_surface: rgb(0x303030),
    inverse_on_surface: rgb(0xf1f1f1),
    inverse_primary: rgb(0x9fcafc),
};
const DARK: Roles = Roles {
    primary: rgb(0x9fcafc),
    on_primary: rgb(0x003256),
    primary_container: rgb(0x164974),
    on_primary_container: rgb(0xd0e4ff),
    secondary: rgb(0xbfc7d3),
    secondary_container: rgb(0x404751),
    on_secondary_container: rgb(0xdce3ef),
    tertiary: rgb(0xc9c3dc),
    tertiary_container: rgb(0x474459),
    on_tertiary_container: rgb(0xe5dff9),
    error: rgb(0xffb4ab),
    on_error: rgb(0x690005),
    error_container: rgb(0x93000a),
    on_error_container: rgb(0xffdad6),
    surface: rgb(0x131313),
    container_lowest: rgb(0x0e0e0e),
    container_low: rgb(0x1b1b1b),
    container: rgb(0x1f1f1f),
    container_high: rgb(0x2a2a2a),
    container_highest: rgb(0x353535),
    on_surface: rgb(0xe2e2e2),
    on_surface_variant: rgb(0xc5c6cb),
    outline: rgb(0x8f9195),
    outline_variant: rgb(0x45474b),
    inverse_surface: rgb(0xe2e2e2),
    inverse_on_surface: rgb(0x303030),
    inverse_primary: rgb(0x34618d),
};

const fn style(size: f32, height: f32, weight: FontWeight, tracking: f32) -> TextStyle {
    TextStyle { family: FontFamily::Sans, size, weight, line_height: height, letter_spacing: tracking }
}

const TYPOGRAPHY: Typography = Typography {
    display_large: style(36.0, 44.0, FontWeight::REGULAR, 0.0),
    display_medium: style(28.0, 36.0, FontWeight::REGULAR, 0.0),
    title_large: style(22.0, 28.0, FontWeight::REGULAR, 0.0),
    title_medium: style(16.0, 24.0, FontWeight::MEDIUM, 0.15),
    title_small: style(14.0, 20.0, FontWeight::MEDIUM, 0.1),
    body: style(14.0, 20.0, FontWeight::REGULAR, 0.25),
    label: style(14.0, 20.0, FontWeight::MEDIUM, 0.1),
    caption: style(12.0, 16.0, FontWeight::REGULAR, 0.4),
    code: TextStyle { family: FontFamily::Monospace, ..style(13.0, 20.0, FontWeight::REGULAR, 0.0) },
};

pub(super) const fn theme(mut base: Theme) -> Theme {
    base.design_system = DesignSystem::Material3Expressive;
    base.button_design = ButtonDesign::Material3Expressive;
    base.symbols = SymbolSet::MaterialSymbols;
    base.typography = TYPOGRAPHY;
    base.controls = ControlMetrics {
        small_height: 28.0,
        height: 36.0,
        large_height: 40.0,
        touch_height: 48.0,
        font_size: 14.0,
        line_height: 20.0,
        ..base.controls
    };
    base.radius = RadiusTokens {
        small: SMALL_RADIUS,
        medium: 12.0,
        large: 16.0,
        extra_large: 28.0,
        card: 16.0,
        ..base.radius
    };
    base.motion = MotionTokens {
        omochi: crate::omochi::OmochiMotion { enabled: false, ..base.motion.omochi },
        fast: Motion::spring(180, 100, 3800),
        standard: Motion::spring(250, 100, 1600),
        slow: Motion::spring(350, 100, 800),
        selection: Motion::spring(250, 80, 380),
        toggle: Motion::spring(240, 60, 800),
        menu: Motion::spring(240, 80, 380),
        menu_dismiss: Motion::spring(160, 100, 3800),
        menu_closed_scale: 0.96,
    };
    let roles = if base.is_dark() { DARK } else { LIGHT };
    apply_roles(base, roles)
}

pub(super) fn with_accent(theme: Theme, accent: Color) -> Theme {
    let mut roles = roles(theme.is_dark());
    if accent.alpha != 0 {
        let mut foreground = accent.over(roles.surface);
        for strength in [0, 20, 40, 60, 80, 100] {
            foreground = layer(accent.over(roles.surface), roles.on_surface, strength);
            if foreground.contrast_ratio(roles.container_high) >= 4.5 {
                break;
            }
        }
        roles.primary = foreground;
        roles.on_primary = foreground.readable_foreground();
        roles.primary_container = layer(roles.container, foreground, 18);
        for strength in [0, 20, 40, 60, 80, 100] {
            let candidate = layer(accent.over(roles.inverse_surface), roles.inverse_on_surface, strength);
            if candidate.contrast_ratio(roles.inverse_surface) >= 4.5 {
                roles.inverse_primary = candidate;
                break;
            }
        }
    }
    apply_roles(theme, roles)
}

const fn roles(dark: bool) -> Roles {
    if dark { DARK } else { LIGHT }
}

const fn apply_roles(mut theme: Theme, roles: Roles) -> Theme {
    theme.colors = ColorTokens {
        background: roles.surface,
        surface: roles.container_lowest,
        surface_subtle: roles.container_low,
        surface_muted: roles.container_highest,
        elevated_surface: roles.container_high,
        text_primary: roles.on_surface,
        text_secondary: roles.on_surface_variant,
        text_tertiary: roles.on_surface_variant,
        text_disabled: roles.on_surface.with_alpha(97),
        accent: roles.primary,
        accent_hovered: layer(roles.primary, roles.on_primary, 8),
        accent_pressed: layer(roles.primary, roles.on_primary, 10),
        accent_soft: roles.primary_container,
        border: roles.outline_variant,
        border_strong: roles.outline,
        focus_ring: roles.primary,
        destructive: roles.error,
        destructive_hovered: layer(roles.error, roles.on_error, 8),
        destructive_soft: roles.error_container,
        ..theme.colors
    };
    theme = theme.recolor_components();
    theme.button = button_tokens(theme, roles);
    theme.text_field.background = roles.container_highest;
    theme.text_field.disabled_background = roles.container_low;
    theme.text_field.border = roles.outline;
    theme.dialog.background = roles.container_high;
    theme.dialog.border = roles.outline_variant;
    theme.dialog.radius = CornerRadius::ExtraLarge;
    theme.dialog.padding = 24.0;
    theme.list.selected_foreground = roles.on_secondary_container;
    theme.list.selected_background = roles.secondary_container;
    theme.list.status_marker = roles.tertiary;
    theme.switch.knob = roles.on_primary;
    theme.switch.off_knob = roles.outline;
    theme.switch.off_border = roles.outline;
    theme.switch.knob_shadow = ShadowStyle::None;
    theme.slider.track = roles.secondary_container;
    theme.slider.knob = roles.primary;
    theme.slider.hovered_knob = roles.primary;
    theme.slider.knob_shadow = ShadowStyle::None;
    theme.segmented_control.background = roles.container;
    theme.segmented_control.border = roles.outline_variant;
    theme.segmented_control.foreground = roles.on_surface_variant;
    theme.segmented_control.indicator_background = roles.secondary_container;
    theme.segmented_control.indicator_border = Color::TRANSPARENT;
    theme.segmented_control.selected_foreground = roles.on_secondary_container;
    theme.segmented_control.focus_ring = roles.primary;
    theme.segmented_control.indicator_shadow = ShadowStyle::None;
    theme.segmented_control.radius = CornerRadius::Full;
    theme.segmented_control.connected = Some(super::ConnectedSelectionTokens {
        spacing: 2.0,
        inner_radius: SMALL_RADIUS,
        pressed_inner_radius: 4.0,
        selected_symbol: crate::components::SymbolName::Checkmark,
    });
    theme.tabs.selected_background = roles.secondary_container;
    theme.tabs.selected_foreground = roles.on_secondary_container;
    theme.tabs.tongue_depth = 0.0;
    theme.tabs.tongue_width = 0.0;
    // AndroidX Material 3 card tokens 41.1.19. Level 1 uses the desktop card shadow.
    theme.card.background = roles.container_highest;
    theme.card.radius = CornerRadius::Medium;
    theme.card.stroke_width = 0.0;
    theme.card.shadow = ShadowStyle::None;
    theme.card.elevated = super::CardSurfaceTokens {
        background: roles.container_low,
        border: Color::TRANSPARENT,
        shadow: ShadowStyle::Card,
        stroke_width: 0.0,
    };
    theme.card.outlined = super::CardSurfaceTokens {
        background: roles.surface,
        border: roles.outline_variant,
        shadow: ShadowStyle::None,
        stroke_width: 1.0,
    };
    theme.progress_bar.track = roles.secondary_container;
    theme.progress_bar.track_height = Some(4.0);
    theme.progress_bar.track_gap = 4.0;
    theme.progress_bar.stop_size = 4.0;
    // Expressive progress keyframes and easing from AndroidX Material 3 (tokens 41.1.19).
    // https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ProgressIndicator.kt
    let accelerate = [0.3, 0.0, 0.8, 0.15];
    theme.progress_bar.linear_motion = super::LinearProgressMotion {
        cycle_ms: 1750,
        segments: [
            [super::ProgressKeyframe::new(900, 850, accelerate), super::ProgressKeyframe::new(650, 850, accelerate)],
            [super::ProgressKeyframe::new(250, 1000, accelerate), super::ProgressKeyframe::new(0, 1000, accelerate)],
        ],
    };
    theme.progress_bar.linear_wave = Some(super::LinearProgressWave {
        height: 10.0,
        wavelength: 40.0,
        indeterminate_wavelength: 20.0,
        cycle_ms: 1000,
        progress_range: [0.1, 0.95],
    });
    theme.progress_bar.circular = super::CircularProgressTokens {
        diameter: 40.0,
        stroke_width: 4.0,
        track_gap: 4.0,
        show_indeterminate_track: false,
        wave: Some(super::CircularProgressWave {
            diameter: 48.0,
            wavelength: 15.0,
            inner_radius: 0.75,
            corner_radii: [0.35, 0.5],
            tip_smoothing: 0.4,
            cycle_ms: 1000,
            progress_range: [0.1, 0.95],
        }),
        motion: super::CircularProgressMotion {
            cycle_ms: 6000,
            rotation_degrees: 1080.0,
            turn_steps: 4,
            turn_step_ms: 300,
            sweep: [0.1, 0.87],
            contraction_easing: [0.2, 0.0, 0.0, 1.0],
        },
    };
    // PlainTooltipTokens 41.1.19: inverse colors, CornerExtraSmall, and Space100/50 insets.
    theme.tooltip.minimum_width = 40.0;
    theme.tooltip.maximum_width = 320.0;
    theme.tooltip.minimum_height = 24.0;
    theme.tooltip.horizontal_padding = 8.0;
    theme.tooltip.vertical_padding = 4.0;
    theme.tooltip.radius = CornerRadius::Custom(4.0);
    theme.tooltip.background = roles.inverse_surface;
    theme.tooltip.foreground = roles.inverse_on_surface;
    theme.tooltip.stroke_width = 0.0;
    theme.tooltip.shadow = ShadowStyle::None;
    theme.menu.compact_radius = SMALL_RADIUS;
    theme.scrollbar.track_color = roles.on_surface.with_alpha(16);
    theme.scrollbar.thumb_color = roles.on_surface.with_alpha(112);
    theme.message_bubble.sent_foreground = roles.on_primary;
    theme.badge.accent_foreground = roles.on_tertiary_container;
    theme.badge.accent_background = roles.tertiary_container;
    // AndroidX Material BadgeTokens: error/on-error with LabelSmall and full corners.
    theme.badge.notification = Some(super::NotificationBadgeTokens {
        background: roles.error,
        foreground: roles.on_error,
        dot_diameter: 6.0,
        count_minimum: 16.0,
        count_padding: 4.0,
        label: super::TypographyToken {
            font_size: 11.0,
            line_height: 16.0,
            font_weight: 500,
        },
        radius: CornerRadius::Full,
    });
    theme.shell = ShellTokens {
        bar_background: roles.container.with_alpha(244),
        window_background: roles.surface,
        window_border: roles.outline,
        inactive_window_border: roles.outline_variant,
        title_bar_background: roles.container_low,
        title_bar_border: roles.outline_variant,
        primary_text: roles.on_surface,
        inactive_title: roles.on_surface_variant,
        inactive_control: roles.on_surface_variant,
        secondary_text: roles.on_surface_variant,
        tertiary_text: roles.on_surface_variant,
        control: roles.on_surface,
        control_hover: roles.on_surface.with_alpha(20),
        close_hover: roles.error,
        close_pressed: layer(roles.error, roles.on_error, 10),
        content_background: roles.surface,
        scrim: theme.dialog.backdrop,
        panel_background: theme.surface.floating_background,
        panel_border: theme.surface.floating_border,
        field_background: roles.container_highest,
        field_border: roles.outline_variant,
        selection_soft: roles.secondary_container,
        selection_border: roles.secondary,
        item_hover: roles.on_surface.with_alpha(20),
        item_enabled: roles.primary_container,
        item_disabled: roles.on_surface.with_alpha(12),
        inverse_surface: roles.inverse_surface,
        inverse_text: roles.inverse_on_surface,
        action: roles.primary,
        action_hover: theme.colors.accent_hovered,
        action_pressed: theme.colors.accent_pressed,
        alert: roles.error,
        ..theme.shell
    };
    theme.browser = BrowserTokens {
        selection: roles.primary,
        on_selection: roles.on_primary,
        sidebar_selection: roles.secondary_container,
        ..BrowserTokens::from_colors(theme.colors)
    };
    theme.snackbar = SnackbarTokens::from_shell(theme.shell, roles.inverse_primary);
    // SnackbarTokens.ContainerShape is the Material extra-small 4-unit radius.
    theme.snackbar.radius = CornerRadius::Custom(4.0);
    theme
}

pub(super) fn buttons(theme: &Theme) -> super::ButtonTokens {
    if theme.design_system == DesignSystem::Material3Expressive {
        return theme.button;
    }
    let mut roles = roles(theme.is_dark());
    let base = if theme.is_dark() { Theme::DARK } else { Theme::LIGHT };
    if theme.colors.accent != base.colors.accent {
        roles.primary = theme.colors.accent;
        roles.on_primary = roles.primary.readable_foreground();
    }
    button_tokens(*theme, roles)
}

const fn button_tokens(theme: Theme, roles: Roles) -> super::ButtonTokens {
    let primary = palette(roles.primary, roles.on_primary);
    super::ButtonTokens {
        standard: palette(roles.secondary_container, roles.on_secondary_container),
        primary,
        accent: primary,
        ghost: super::ButtonPalette {
            rest: appearance(Color::TRANSPARENT, roles.primary),
            hovered: appearance(roles.primary.with_alpha(20), roles.primary),
            pressed: appearance(roles.primary.with_alpha(26), roles.primary),
        },
        danger: palette(roles.error_container, roles.on_error_container),
        focus_ring: roles.primary,
        height: theme.controls.height,
        horizontal_padding: 16.0,
        stroke_width: 0.0,
        disabled_opacity: 0.38,
        shadow: ShadowStyle::None,
        pressed_shadow: ShadowStyle::None,
        omochi_shadow: ShadowStyle::None,
        ..theme.button
    }
}

const fn appearance(background: Color, foreground: Color) -> super::ControlAppearance {
    super::ControlAppearance { background, foreground, border: Color::TRANSPARENT }
}

const fn palette(background: Color, foreground: Color) -> super::ButtonPalette {
    super::ButtonPalette {
        rest: appearance(background, foreground),
        hovered: appearance(layer(background, foreground, 8), foreground),
        pressed: appearance(layer(background, foreground, 10), foreground),
    }
}

const fn layer(base: Color, color: Color, percent: u16) -> Color {
    const fn blend(a: u8, b: u8, percent: u16) -> u8 {
        ((a as u16 * (100 - percent) + b as u16 * percent + 50) / 100) as u8
    }
    Color::rgb(
        blend(base.red, color.red, percent),
        blend(base.green, color.green, percent),
        blend(base.blue, color.blue, percent),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_cards_use_semantic_colors_and_desktop_elevation() {
        for (theme, roles) in [(Theme::MATERIAL_LIGHT, LIGHT), (Theme::MATERIAL_DARK, DARK)] {
            assert_eq!(theme.card.background, roles.container_highest);
            assert_eq!(theme.card.elevated.background, roles.container_low);
            assert_eq!(theme.card.elevated.shadow, ShadowStyle::Card);
            assert_eq!(theme.card.outlined.background, roles.surface);
            assert_eq!(theme.card.outlined.border, roles.outline_variant);
            assert_eq!(theme.card.outlined.stroke_width, 1.0);
        }
    }

    #[test]
    fn light_selection_surfaces_are_grayscale() {
        let theme = Theme::MATERIAL_LIGHT;
        for color in [
            theme.segmented_control.indicator_background,
            theme.tabs.selected_background,
            theme.list.selected_background,
        ] {
            assert_eq!(color.red, color.green);
            assert_eq!(color.red, color.blue);
        }
    }

    #[test]
    fn semantic_text_pairs_meet_normal_text_contrast() {
        for roles in [LIGHT, DARK] {
            for (on, surface) in [
                (roles.on_primary, roles.primary),
                (roles.on_secondary_container, roles.secondary_container),
                (roles.on_tertiary_container, roles.tertiary_container),
                (roles.on_error_container, roles.error_container),
                (roles.on_surface, roles.surface),
                (roles.on_surface_variant, roles.container_highest),
                (roles.inverse_on_surface, roles.inverse_surface),
            ] {
                assert!(on.contrast_ratio(surface) >= 4.5, "{on:?} on {surface:?}");
            }
        }
    }

    #[test]
    fn user_accents_preserve_text_and_focus_contrast_in_both_appearances() {
        for base in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for accent in [rgb(0x16242e), rgb(0xffffaa), rgb(0xff6464)] {
                let theme = with_accent(base, accent);
                let primary = theme.button.primary.rest;
                assert!(primary.foreground.contrast_ratio(primary.background) >= 4.5);
                assert!(theme.colors.focus_ring.contrast_ratio(theme.colors.elevated_surface) >= 4.5);
            }
        }
    }
}

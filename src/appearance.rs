use crate::components::SymbolSet;
use crate::theme::{ButtonDesign, Color, DesignSystem, Theme};

#[cfg(target_os = "mochios")]
const SETTINGS_PATH: &str = "/var/config/appearance/settings.conf";

const DEFAULT_FONT_SIZE: f32 = Theme::DEFAULT.controls.font_size;

pub const UI_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.75..=2.0;
pub const UI_SCALE_STEP: f32 = 0.05;
pub const FONT_SIZE_RANGE: std::ops::RangeInclusive<f32> = 10.0..=24.0;
pub const FONT_SIZE_STEP: f32 = 1.0;

/// Starting values only. Users can override every preference separately.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccessibilityPreset {
    pub font_size: f32,
    pub ui_scale: f32,
    pub emphasize_controls: bool,
    pub simplify_interaction: bool,
}

impl AccessibilityPreset {
    pub const STANDARD: Self = Self {
        font_size: DEFAULT_FONT_SIZE,
        ui_scale: 1.0,
        emphasize_controls: false,
        simplify_interaction: false,
    };
    pub const VISIBILITY: Self = Self {
        font_size: 15.0,
        emphasize_controls: true,
        ..Self::STANDARD
    };
    pub const INTERACTION: Self = Self {
        font_size: 16.0,
        ui_scale: 1.1,
        simplify_interaction: true,
        ..Self::VISIBILITY
    };
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AppearanceSettings {
    appearance: usize,
    accent: Option<usize>,
    wallpaper: String,
    ui_scale: f32,
    font_size: f32,
    design_system: Option<DesignSystem>,
    button_design: Option<ButtonDesign>,
    symbols: Option<SymbolSet>,
    reduced_motion: bool,
    prominent_window_controls: bool,
    high_contrast: bool,
    large_targets: bool,
    show_button_boundaries: bool,
    // The desktop shell consumes this setting in its appearance hook, so a
    // change must invalidate this snapshot even when the theme is identical.
    show_focus_feedback: bool,
    dock_always_visible: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            appearance: 2,
            accent: None,
            wallpaper: String::from("/system/libraries/wallpapers/default.png"),
            ui_scale: 1.0,
            font_size: DEFAULT_FONT_SIZE,
            design_system: None,
            button_design: None,
            symbols: None,
            reduced_motion: false,
            prominent_window_controls: false,
            high_contrast: false,
            large_targets: false,
            show_button_boundaries: false,
            show_focus_feedback: false,
            dock_always_visible: true,
        }
    }
}

/// Read at desktop startup and when the appearance snapshot changes.
pub fn dock_always_visible() -> bool {
    AppearanceSettings::load().dock_always_visible
}

#[test]
fn dock_is_persistent_unless_explicitly_disabled() {
    assert!(AppearanceSettings::parse("").dock_always_visible);
    assert!(!AppearanceSettings::parse("dock_always_visible=false").dock_always_visible);
}

impl AppearanceSettings {
    pub(crate) fn load() -> Self {
        #[cfg(target_os = "mochios")]
        {
            return std::fs::read_to_string(SETTINGS_PATH)
                .ok()
                .map_or_else(Self::default, |text| Self::parse(&text));
        }

        #[cfg(not(target_os = "mochios"))]
        {
            if let Some(root) = std::env::var_os("MOCHIOS_PREVIEW_CONFIG_ROOT") {
                let path = std::path::PathBuf::from(root).join("appearance/settings.conf");
                return std::fs::read_to_string(path)
                    .ok()
                    .map_or_else(Self::default, |text| Self::parse(&text));
            }
            Self::default()
        }
    }

    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "appearance" => settings.appearance = parse_usize(value, 2, 2),
                "accent" => settings.accent = value.trim().parse().ok().filter(|value| *value <= 5),
                "wallpaper" => settings.wallpaper = value.trim().chars().take(256).collect(),
                "ui_scale" => settings.ui_scale = parse_f32(value, AccessibilityPreset::STANDARD.ui_scale, *UI_SCALE_RANGE.start(), *UI_SCALE_RANGE.end()),
                "font_size" => settings.font_size = parse_f32(value, DEFAULT_FONT_SIZE, *FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end()),
                "design_system" => settings.design_system = DesignSystem::from_config_value(value),
                "button_design" => {
                    settings.button_design = [ButtonDesign::Omochi, ButtonDesign::Material3Expressive]
                        .into_iter()
                        .find(|design| design.config_value() == value.trim());
                }
                "symbols" => {
                    settings.symbols = [SymbolSet::VkSymbols, SymbolSet::MaterialSymbols]
                        .into_iter()
                        .find(|symbols| symbols.config_value() == value.trim());
                }
                "reduced_motion" => settings.reduced_motion = value.trim() == "true",
                "prominent_window_controls" => {
                    settings.prominent_window_controls = value.trim() == "true";
                }
                "high_contrast" => settings.high_contrast = value.trim() == "true",
                "large_targets" => settings.large_targets = value.trim() == "true",
                "show_button_boundaries" => {
                    settings.show_button_boundaries = value.trim() == "true";
                }
                "dock_always_visible" => settings.dock_always_visible = value.trim() != "false",
                "show_focus_feedback" => settings.show_focus_feedback = value.trim() == "true",
                _ => {}
            }
        }
        settings
    }

    pub(crate) fn theme(&self) -> Theme {
        let mut theme = self.design_system.unwrap_or_default().theme(self.appearance == 1);
        if let Some(accent) = self.accent.and_then(accent_color) {
            theme = theme.with_accent(accent);
        }
        if self.design_system.is_none()
            && let Some(button_design) = self.button_design
        {
            theme = theme.with_button_design(button_design);
        }
        if let Some(symbols) = self.symbols {
            theme = theme.with_symbols(symbols);
        }
        self.adapt(theme)
    }

    pub(crate) fn resolve_theme(&self, app_theme: Option<Theme>) -> Theme {
        app_theme.map_or_else(|| self.theme(), |theme| self.adapt(theme))
    }

    fn adapt(&self, mut theme: Theme) -> Theme {
        if self.reduced_motion {
            theme.motion = theme.motion.reduced();
        }
        theme.prominent_window_controls = self.prominent_window_controls;
        theme.show_button_boundaries = self.show_button_boundaries;
        if self.high_contrast {
            let ink = theme.colors.text_primary;
            let edge = ink.with_alpha(180);
            theme.colors.text_secondary = ink;
            theme.colors.text_tertiary = ink;
            theme.colors.border = edge;
            theme.colors.border_strong = ink;
            theme.text_field.border = edge;
            theme.text_field.placeholder_foreground = ink;
            theme.list.secondary_foreground = ink;
            theme.shell.secondary_text = ink;
            theme.shell.panel_border = edge;
            theme.surface.floating_border = edge;
            theme.button.focus_ring = ink;
            theme.text_field.focus_ring = ink;
        }
        if self.large_targets {
            let min = theme.controls.touch_height.max(crate::theme::ControlMetrics::DEFAULT.touch_height);
            theme.controls.small_height = min;
            theme.controls.height = min;
            theme.controls.large_height = theme.controls.large_height.max(min);
            theme.controls.button_min_width = theme.controls.button_min_width.max(min);
            theme.button.height = min;
            theme.tabs.height = theme.tabs.height.max(min);
            theme.menu.compact_row_height = min;
            let l = &mut theme.layout;
            l.control_height = min;
            l.compact_control_height = min;
            l.large_control_height = l.large_control_height.max(min);
            l.icon_button_size = min;
            l.range_control_height = min;
            l.segmented_control_height = min;
            l.top_bar_height = min + theme.spacing.small * 2.;
            l.list_row_height = l.list_row_height.max(min);
            l.settings_row_height = l.settings_row_height.max(min);
        }
        theme
    }

    pub(crate) fn ui_scale(&self) -> f64 {
        self.ui_scale as f64
    }

    pub(crate) fn font_scale(&self) -> f32 {
        self.font_size / DEFAULT_FONT_SIZE
    }
}

#[cfg(test)]
#[test]
fn prominent_window_controls_are_opt_in_and_follow_the_system_setting() {
    let enabled = AppearanceSettings::parse("prominent_window_controls=true\n");
    let disabled = AppearanceSettings::parse("prominent_window_controls=invalid\n");
    assert!(enabled.resolve_theme(Some(Theme::DARK)).prominent_window_controls);
    assert!(!disabled.theme().prominent_window_controls);
    assert!(!AppearanceSettings::default().theme().prominent_window_controls);
}

#[cfg(test)]
#[test]
fn button_boundaries_follow_the_system_setting_in_custom_themes() {
    let enabled = AppearanceSettings::parse("show_button_boundaries=true\n");
    assert!(enabled.theme().show_button_boundaries);
    assert!(enabled.resolve_theme(Some(Theme::MATERIAL_DARK)).show_button_boundaries);
    assert!(!enabled.theme().prominent_window_controls);
    assert!(!AppearanceSettings::default().theme().show_button_boundaries);
    assert!(!AppearanceSettings::parse("show_button_boundaries=off\n").theme().show_button_boundaries);
}

#[cfg(test)]
#[test]
fn keyboard_focus_feedback_refreshes_the_application_without_a_theme_change() {
    let disabled = AppearanceSettings::parse("appearance=1\nshow_focus_feedback=false\n");
    let enabled = AppearanceSettings::parse("appearance=1\nshow_focus_feedback=true\n");
    let invalid = AppearanceSettings::parse("appearance=1\nshow_focus_feedback=invalid\n");
    // The runtime only calls the application's appearance hook when this
    // snapshot changes. A visual theme change must not be required.
    assert_ne!(disabled, enabled, "the shell must reload the saved focus setting");
    assert_eq!(disabled, invalid);
    assert_eq!(disabled.theme().colors.text_primary, enabled.theme().colors.text_primary);
}

/// Notifies running ViewKit applications that the persisted appearance changed.
///
/// The notification is authenticated by compositor.service using the caller's
/// `settings.write` capability. The settings file remains the source of truth.
pub fn notify_changed() -> bool {
    #[cfg(target_os = "mochios")]
    {
        crate::platform::mochios::notify_appearance_changed().is_ok()
    }

    #[cfg(not(target_os = "mochios"))]
    {
        true
    }
}

fn accent_color(accent: usize) -> Option<Color> {
    match accent {
        0 => Some(Color::from_rgb_hex(0x0a84ff)),
        1 => Some(Color::from_rgb_hex(0xaf52de)),
        2 => Some(Color::from_rgb_hex(0xff2d55)),
        3 => Some(Color::from_rgb_hex(0xff3b30)),
        4 => Some(Color::from_rgb_hex(0x34c759)),
        5 => Some(Color::from_rgb_hex(0x6e6e73)),
        _ => None,
    }
}

fn parse_usize(value: &str, fallback: usize, maximum: usize) -> usize {
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|value| *value <= maximum)
        .unwrap_or(fallback)
}

fn parse_f32(value: &str, fallback: f32, minimum: f32, maximum: f32) -> f32 {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(minimum, maximum))
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omochi_and_material_symbols_are_the_system_defaults() {
        assert_eq!(DesignSystem::default(), DesignSystem::Omochi);
        assert_eq!(SymbolSet::default(), SymbolSet::MaterialSymbols);
        assert_eq!(Theme::DEFAULT, AppearanceSettings::default().theme());
        for (mode, expected) in [(0, Theme::LIGHT), (1, Theme::DARK), (2, Theme::LIGHT)] {
            let settings = AppearanceSettings::parse(&format!("appearance={mode}\nsymbols=default\n"));
            let theme = settings.theme();
            assert_eq!(theme, expected);
            assert_eq!(theme.design_system, DesignSystem::Omochi);
            assert_eq!(theme.button_design, ButtonDesign::Omochi);
            assert_eq!(theme.symbols, SymbolSet::MaterialSymbols);
        }
        let saved = AppearanceSettings::parse("design_system=material3-expressive\n");
        assert_eq!(saved.theme(), Theme::MATERIAL_LIGHT);
    }

    #[test]
    fn parses_persisted_appearance_values() {
        let settings = AppearanceSettings::parse(
            "appearance=1\naccent=4\nwallpaper=/wall.png\nui_scale=1.5\nfont_size=18\n",
        );

        assert_eq!(
            settings.theme(),
            Theme::DARK.with_accent(accent_color(4).unwrap())
        );
        assert_eq!(settings.wallpaper, "/wall.png");
        assert_eq!(settings.ui_scale(), 1.5);
        assert_eq!(settings.font_scale(), 18.0 / DEFAULT_FONT_SIZE);
    }

    #[test]
    fn malformed_values_fall_back_or_clamp() {
        let settings =
            AppearanceSettings::parse("appearance=9\ndesign_system=invalid\nsymbols=invalid\naccent=invalid\nui_scale=8\nfont_size=2\n");

        assert_eq!(settings.theme(), Theme::DEFAULT);
        assert_eq!(settings.ui_scale(), 2.0);
        assert_eq!(settings.font_scale(), 10.0 / DEFAULT_FONT_SIZE);
    }

    #[test]
    fn wallpaper_participates_in_change_detection() {
        let first = AppearanceSettings::parse("wallpaper=/first.png\n");
        let second = AppearanceSettings::parse("wallpaper=/second.png\n");

        assert_ne!(first, second);
    }

    #[test]
    fn providers_are_independent_from_theme_and_each_other() {
        let settings = AppearanceSettings::parse("appearance=1\ndesign_system=material3-expressive\nsymbols=vk\n");
        assert_eq!(settings.theme(), Theme::MATERIAL_DARK.with_symbols(SymbolSet::VkSymbols));

        let settings = AppearanceSettings::parse(
            "design_system=omochi\nbutton_design=material3-expressive\nsymbols=material\n",
        );
        assert_eq!(
            settings.theme(),
            Theme::LIGHT.with_symbols(SymbolSet::MaterialSymbols)
        );

        let legacy = AppearanceSettings::parse("button_design=omochi\nreduced_motion=true\n");
        assert_eq!(legacy.theme().button_design, ButtonDesign::Omochi);
        assert!(legacy.theme().motion.fast.duration.is_zero());
    }
}

#[test]
fn accessibility_adjustments_apply_to_custom_and_default_themes() {
    let s = AppearanceSettings::parse("large_targets=true\nhigh_contrast=true\n");
    for t in [s.theme(), s.resolve_theme(Some(Theme::MATERIAL_DARK))] {
        assert!(t.controls.small_height >= 44. && t.layout.icon_button_size >= 44.);
        assert_eq!(t.colors.text_secondary, t.colors.text_primary);
    }
    assert_eq!(AppearanceSettings::default().theme().controls.height, 24.);
}

#[cfg(test)]
#[test]
fn accessibility_presets_survive_settings_decode_in_both_themes() {
    for (preset, emphasis, touch) in [
        (AccessibilityPreset::STANDARD, false, false),
        (AccessibilityPreset::VISIBILITY, true, false),
        (AccessibilityPreset::INTERACTION, true, true),
    ] {
        let settings = AppearanceSettings::parse(&format!(
            "ui_scale={}\nfont_size={}\nhigh_contrast={}\nshow_button_boundaries={}\nlarge_targets={}\n",
            preset.ui_scale, preset.font_size, preset.emphasize_controls,
            preset.emphasize_controls, preset.simplify_interaction,
        ));
        assert_eq!(settings.ui_scale(), f64::from(preset.ui_scale));
        assert_eq!(settings.font_scale(), preset.font_size / DEFAULT_FONT_SIZE);
        for base in [Theme::LIGHT, Theme::DARK] {
            let theme = settings.resolve_theme(Some(base));
            assert_eq!(theme.show_button_boundaries, emphasis);
            if emphasis {
                assert_eq!(theme.colors.text_secondary, theme.colors.text_primary);
            }
            if touch {
                assert!(theme.controls.height >= base.controls.touch_height);
                assert!(theme.button.height >= base.controls.touch_height);
            } else {
                assert_eq!(theme.controls.height, base.controls.height);
            }
        }
    }
}

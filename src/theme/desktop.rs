use super::{Color, ControlVisualState, CornerRadius, DesignSystem, Theme};
use crate::typography::TextRole;

/// Appearance of the shell title bar for the selected desktop theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowCaptionStyle {
    pub background: Color,
    pub foreground: Color,
    pub separator: Option<Color>,
    pub title_role: TextRole,
    pub single_line: bool,
}

/// Appearance of one system window button. The shell owns the glyph and hit area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowControlStyle {
    pub foreground: Color,
    pub background: Color,
    pub outline: Option<(Color, f32)>,
    pub face_inset: f32,
    pub radius: CornerRadius,
}

impl Theme {
    pub fn window_caption_style(&self, active: bool, integrated: bool) -> WindowCaptionStyle {
        let shell = self.shell;
        let foreground = if active { shell.primary_text } else { shell.inactive_title };
        match self.design_system {
            DesignSystem::Material3Expressive => WindowCaptionStyle {
                background: if active { shell.title_bar_background } else { shell.window_background },
                foreground,
                separator: integrated.then(|| shell.control.with_alpha(26)),
                title_role: TextRole::TitleSmall,
                single_line: true,
            },
            DesignSystem::Omochi => WindowCaptionStyle {
                background: shell.title_bar_background,
                foreground,
                separator: Some(shell.title_bar_border),
                title_role: TextRole::Label,
                single_line: false,
            },
        }
    }

    pub fn window_control_style(
        &self,
        surface: Color,
        active: bool,
        state: ControlVisualState,
        destructive: bool,
    ) -> WindowControlStyle {
        let shell = self.shell;
        let hovered = matches!(state, ControlVisualState::Hovered | ControlVisualState::Pressed);
        let pressed = state == ControlVisualState::Pressed;
        let prominent = self.prominent_window_controls;
        let mut foreground = if prominent {
            surface.readable_foreground()
        } else if active || hovered {
            shell.control
        } else {
            shell.inactive_control
        };

        let (mut background, face_inset, radius) = match self.design_system {
            DesignSystem::Material3Expressive => {
                if foreground.contrast_ratio(surface) < 4.5 {
                    foreground = surface.readable_foreground();
                }
                let face = if pressed && destructive {
                    let danger = self.button.danger.pressed;
                    foreground = danger.foreground;
                    danger.background
                } else if pressed {
                    foreground.with_alpha(26)
                } else if hovered {
                    foreground.with_alpha(20)
                } else {
                    Color::TRANSPARENT
                };
                let radius = if pressed { CornerRadius::Small } else { CornerRadius::Full };
                (face, 2.0, radius)
            }
            DesignSystem::Omochi => {
                let face = if destructive && hovered {
                    let fill = if pressed { shell.close_pressed } else { shell.close_hover };
                    foreground = fill.readable_foreground();
                    fill
                } else if pressed {
                    shell.title_bar_border
                } else if hovered {
                    shell.control_hover
                } else {
                    Color::TRANSPARENT
                };
                (face, 0.0, CornerRadius::Full)
            }
        };
        if prominent && !(pressed && destructive) {
            let opacity = if pressed { 80 } else if hovered { 60 } else { 32 };
            background = foreground.with_alpha(opacity);
        }

        let outline = if prominent || self.show_button_boundaries {
            let button_surface = background.over(surface);
            if foreground.contrast_ratio(button_surface) < 4.5 {
                foreground = button_surface.readable_foreground();
            }
            let width = if self.show_button_boundaries { 2.0 } else { 1.0 };
            Some((Color::TRANSPARENT.contrasting_outline_on(surface), width))
        } else {
            None
        };
        WindowControlStyle { foreground, background, outline, face_inset, radius }
    }

    /// Resolves the dock surface palette against its wallpaper when the provider calls for it.
    pub fn dock_theme_for_backdrop(&self, wallpaper: Color) -> Self {
        match self.design_system {
            DesignSystem::Material3Expressive => *self,
            DesignSystem::Omochi => self
                .design_system
                .theme(wallpaper.readable_foreground() == Color::WHITE)
                .with_symbols(self.symbols),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_caption_uses_provider_surface_type_and_separator() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let caption = theme.window_caption_style(true, false);
            assert_eq!(caption.background, theme.shell.title_bar_background);
            assert_eq!(caption.foreground, theme.shell.primary_text);
            assert_eq!(caption.title_role, TextRole::TitleSmall);
            assert!(caption.single_line);
            assert_eq!(caption.separator, None);
            let inactive = theme.window_caption_style(false, true);
            assert_eq!(inactive.background, theme.shell.window_background);
            assert_eq!(inactive.foreground, theme.shell.inactive_title);
            assert_eq!(inactive.separator, Some(theme.shell.control.with_alpha(26)));
        }
        for theme in [Theme::LIGHT, Theme::DARK] {
            let inactive = theme.window_caption_style(false, false);
            assert_eq!(inactive.background, theme.shell.title_bar_background);
            assert_eq!(inactive.title_role, TextRole::Label);
            assert!(!inactive.single_line);
            assert_eq!(inactive.separator, Some(theme.shell.title_bar_border));
        }
    }

    #[test]
    fn dock_can_follow_wallpaper_or_keep_the_selected_appearance() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            assert_eq!(theme.dock_theme_for_backdrop(Color::WHITE), theme);
            assert_eq!(theme.dock_theme_for_backdrop(Color::BLACK), theme);
        }
        for theme in [Theme::LIGHT, Theme::DARK] {
            assert_eq!(theme.dock_theme_for_backdrop(Color::WHITE), Theme::LIGHT);
            assert_eq!(theme.dock_theme_for_backdrop(Color::BLACK), Theme::DARK);
            let custom = theme.with_symbols(crate::components::SymbolSet::VkSymbols);
            assert_eq!(custom.dock_theme_for_backdrop(Color::BLACK).symbols, custom.symbols);
        }
    }
}

/// The same dimensions drive layout, invalidation, pointer and keyboard targets.
#[derive(Clone, Copy, Debug)]
pub struct BannerMetrics {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub radius: CornerRadius,
    pub icon: f32,
    pub padding: f32,
}

impl Theme {
    pub fn banner_metrics(&self) -> BannerMetrics {
        match self.design_system {
            DesignSystem::Omochi => BannerMetrics {
                width: 300.0,
                height: 92.0,
                margin: 10.0,
                radius: CornerRadius::Custom(14.0),
                icon: self.layout.control_icon_size,
                padding: self.spacing.medium,
            },
            DesignSystem::Material3Expressive => BannerMetrics {
                width: 370.0,
                height: 92.0,
                margin: 14.0,
                radius: self.surface.floating_radius,
                icon: 44.0,
                padding: 14.0,
            },
        }
    }

    pub fn toolbar_inset(&self) -> f32 {
        match self.design_system {
            DesignSystem::Omochi => self.button.horizontal_padding,
            DesignSystem::Material3Expressive => self.spacing.extra_large,
        }
    }

    pub fn context_menu_min_width(&self) -> f32 {
        match self.design_system {
            DesignSystem::Omochi => 202.0,
            DesignSystem::Material3Expressive => 220.0,
        }
    }
}

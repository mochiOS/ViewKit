use super::{ButtonPalette, Color, ControlAppearance, ControlVisualState, CornerRadius, ShadowStyle, Theme};
use crate::typography::TextRole;
use crate::components::{DockedSearchResultsStyle, FloatingToolbarStyle, NavigationPresentation};

pub(crate) struct SoftwareKeyboardTokens {
    pub tray: Color,
    pub floating_radius: CornerRadius,
    pub floating_shadow: ShadowStyle,
    pub key_radius: CornerRadius,
    pub pressed_radius: CornerRadius,
    pub key: ButtonPalette,
    pub modifier: ButtonPalette,
    pub latched_shift: ControlAppearance,
    pub key_label: TextRole,
    pub wide_key_label: TextRole,
    pub modifier_label: TextRole,
    pub outline: Option<Color>,
}

impl SoftwareKeyboardTokens {
    pub(crate) fn key_appearance(
        &self,
        regular: bool,
        latched: bool,
        state: ControlVisualState,
    ) -> ControlAppearance {
        let mut appearance = if latched {
            self.latched_shift
        } else if regular {
            self.key.resolve(state)
        } else {
            self.modifier.resolve(state)
        };
        if let Some(outline) = self.outline {
            let outline = outline.contrasting_outline_on(appearance.background);
            appearance.border = if outline.contrast_ratio(self.tray) < 3.0 {
                self.tray.readable_foreground()
            } else {
                outline
            };
        }
        appearance
    }
}

pub(crate) struct SearchBarTokens {
    pub height: f32,
    pub icon_size: f32,
    pub icon_gap: f32,
    pub hovered_surface: Option<Color>,
    pub docked_results: Option<DockedSearchResultsStyle>,
    pub field: super::TextFieldTokens,
}

pub(crate) struct ChipTokens {
    pub height: f32,
    pub target: f32,
    pub label_inset: f32,
    pub icon_inset: f32,
    pub vertical_padding: f32,
    pub icon_gap: f32,
    pub icon_size: f32,
    pub label: Color,
    pub container: Color,
    pub selected_label: Color,
    pub selected_container: Color,
    pub outline: Color,
    pub disabled: Color,
    pub focus: Color,
    pub rest_radius: CornerRadius,
    pub selected_radius: CornerRadius,
    pub pressed_radius: CornerRadius,
    pub elevation: ShadowStyle,
    pub hover_elevation: ShadowStyle,
}

impl ChipTokens {
    pub(crate) fn appearance(
        &self,
        state: ControlVisualState,
        selected: bool,
        elevated: bool,
    ) -> ControlAppearance {
        if state == ControlVisualState::Disabled {
            return ControlAppearance {
                background: if selected || elevated { self.disabled.with_alpha(31) } else { Color::TRANSPARENT },
                border: if selected || elevated { Color::TRANSPARENT } else { self.disabled.with_alpha(26) },
                foreground: self.disabled.with_alpha(97),
            };
        }
        let (face, label) = match (selected, elevated) {
            (true, _) => (self.selected_container, self.selected_label),
            (false, true) => (self.container, self.label),
            (false, false) => (Color::TRANSPARENT, self.label),
        };
        let opacity = match state {
            ControlVisualState::Hovered => 20,
            ControlVisualState::Pressed | ControlVisualState::Focused => 26,
            _ => 0,
        };
        ControlAppearance {
            background: label.with_alpha(opacity).over(face),
            border: if selected || elevated { Color::TRANSPARENT } else { self.outline },
            foreground: label,
        }
    }
}

pub(crate) struct FloatingToolbarTokens {
    pub thickness: f32,
    pub padding: f32,
    pub surface: Color,
    pub content: Color,
    pub radius: CornerRadius,
    pub shadow: ShadowStyle,
}

#[derive(Clone, Copy)]
pub(crate) struct NavigationTabTokens {
    pub height: f32,
    pub surface: Color,
    pub divider: Color,
    pub selected: Color,
    pub unselected: Color,
    pub disabled: Color,
    pub minimum_indicator_width: f32,
    pub indicator_height: f32,
    pub indicator_radius: f32,
    pub hover_opacity: u8,
    pub press_opacity: u8,
}

pub(crate) struct DockedToolbarTokens {
    pub height: f32,
    pub inset: f32,
    pub spacing: f32,
    pub surface: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct NavigationTokens {
    pub width: f32,
    pub minimum_item_height: f32,
    pub top: f32,
    pub gap: f32,
    pub horizontal_inset: f32,
    pub icon_size: f32,
    pub icon_label_gap: f32,
    pub collapsed_indicator: crate::geometry::Size,
    pub surface: Color,
    pub indicator: Color,
    pub selected_icon: Color,
    pub selected_label: Color,
    pub inactive: Color,
    pub indicator_radius: CornerRadius,
    pub container_radii: [f32; 4],
}

#[derive(Clone, Copy)]
pub(crate) struct ModalDrawerTokens {
    pub(crate) navigation: NavigationTokens,
    pub(crate) scrim: Color,
    pub(crate) open: super::Motion,
    pub(crate) close: super::Motion,
}

pub(crate) struct ModalRailTokens {
    pub panel: ModalDrawerTokens,
    pub maximum_width: f32,
    pub toggle_size: f32,
    pub toggle_inset: f32,
    pub header_gap: f32,
    pub label_transition: f32,
    pub shadow: ShadowStyle,
}

/// Selects the appearance of the entire ViewKit interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DesignSystem {
    Material3Expressive,
    #[default]
    Omochi,
}

impl DesignSystem {
    pub(crate) fn navigation_tabs(self, theme: &Theme) -> Option<NavigationTabTokens> {
        match self {
            Self::Material3Expressive => Some(super::material3::navigation_tabs(theme)),
            Self::Omochi => None,
        }
    }

    pub(crate) fn software_keyboard(self, theme: &Theme) -> SoftwareKeyboardTokens {
        match self {
            Self::Material3Expressive => super::material3::software_keyboard(theme),
            Self::Omochi => {
                let colors = theme.colors;
                let ink = colors.text_primary;
                let tray = ink.with_alpha(36).over(colors.surface);
                let modifier = ink.with_alpha(16).over(tray);
                let key_palette = |background| {
                    let rest = ControlAppearance {
                        background, border: Color::TRANSPARENT, foreground: ink,
                    };
                    ButtonPalette {
                        rest,
                        hovered: rest,
                        pressed: ControlAppearance {
                            background: ink.with_alpha(48).over(background), ..rest
                        },
                    }
                };
                SoftwareKeyboardTokens {
                    tray,
                    floating_radius: CornerRadius::ExtraLarge,
                    floating_shadow: ShadowStyle::Card,
                    key_radius: CornerRadius::Medium,
                    pressed_radius: CornerRadius::Medium,
                    key: key_palette(colors.surface),
                    modifier: key_palette(modifier),
                    latched_shift: key_palette(modifier).pressed,
                    key_label: TextRole::TitleMedium,
                    wide_key_label: TextRole::Label,
                    modifier_label: TextRole::TitleSmall,
                    outline: theme.show_button_boundaries.then_some(colors.border_strong),
                }
            }
        }
    }

    pub(crate) fn search_bar(self, theme: &Theme) -> SearchBarTokens {
        match self {
            Self::Material3Expressive => super::material3::search_bar(theme),
            Self::Omochi => SearchBarTokens {
                height: theme.layout.large_control_height,
                icon_size: theme.layout.compact_icon_size,
                icon_gap: theme.spacing.small,
                hovered_surface: None,
                field: theme.text_field,
                docked_results: None,
            },
        }
    }
    pub(crate) fn chip(self, theme: &Theme) -> ChipTokens {
        match self {
            Self::Material3Expressive => super::material3::chip(theme),
            Self::Omochi => ChipTokens {
                height: theme.controls.height,
                target: theme.controls.touch_height,
                label_inset: theme.spacing.medium,
                icon_inset: theme.spacing.small,
                vertical_padding: theme.spacing.extra_small,
                icon_gap: theme.spacing.small,
                icon_size: theme.layout.compact_icon_size,
                label: theme.colors.text_primary,
                container: theme.colors.elevated_surface,
                selected_label: theme.list.selected_foreground,
                selected_container: theme.list.selected_background,
                outline: theme.colors.border,
                disabled: theme.colors.text_primary,
                focus: theme.colors.accent,
                rest_radius: theme.button.radius,
                selected_radius: theme.button.radius,
                pressed_radius: theme.button.radius,
                elevation: ShadowStyle::Card,
                hover_elevation: ShadowStyle::Card,
            },
        }
    }
    pub(crate) fn modal_navigation_drawer(self, theme: &Theme) -> ModalDrawerTokens {
        let navigation = self.navigation(theme, NavigationPresentation::Drawer);
        match self {
            Self::Material3Expressive => {
                super::material3::modal_navigation_drawer(theme, navigation)
            }
            Self::Omochi => ModalDrawerTokens {
                navigation,
                scrim: theme.dialog.backdrop,
                open: theme.motion.menu,
                close: theme.motion.menu_dismiss,
            },
        }
    }

    pub(crate) fn modal_wide_navigation_rail(self, theme: &Theme) -> ModalRailTokens {
        let navigation = self.navigation(theme, NavigationPresentation::ExpandedRail);
        match self {
            Self::Material3Expressive => {
                super::material3::modal_wide_navigation_rail(theme, navigation)
            }
            Self::Omochi => ModalRailTokens {
                maximum_width: navigation.width,
                toggle_size: theme.controls.touch_height,
                toggle_inset: theme.spacing.medium,
                header_gap: theme.spacing.small,
                label_transition: 0.35,
                shadow: ShadowStyle::Floating,
                panel: ModalDrawerTokens {
                    navigation: NavigationTokens {
                        container_radii: [theme.radius.large; 4],
                        ..navigation
                    },
                    scrim: theme.dialog.backdrop,
                    open: theme.motion.menu,
                    close: theme.motion.menu_dismiss,
                },
            },
        }
    }

    pub(crate) fn navigation(
        self,
        theme: &Theme,
        presentation: NavigationPresentation,
    ) -> NavigationTokens {
        match self {
            Self::Material3Expressive => super::material3::navigation(theme, presentation),
            Self::Omochi => NavigationTokens {
                width: match presentation {
                    NavigationPresentation::CollapsedRail => 84.0,
                    NavigationPresentation::ExpandedRail | NavigationPresentation::Drawer => {
                        theme.layout.navigation_sidebar_width
                    }
                },
                minimum_item_height: theme.controls.touch_height,
                top: theme.spacing.large,
                gap: theme.spacing.extra_small,
                horizontal_inset: theme.spacing.medium,
                icon_size: theme.layout.control_icon_size,
                icon_label_gap: theme.spacing.small,
                collapsed_indicator: crate::geometry::Size::new(48.0, 30.0),
                surface: theme.colors.surface_subtle,
                indicator: theme.list.selected_background,
                selected_icon: theme.list.selected_foreground,
                selected_label: theme.list.selected_foreground,
                inactive: theme.colors.text_primary,
                indicator_radius: theme.button.radius,
                container_radii: if presentation == NavigationPresentation::Drawer {
                    let radius = theme.radius.large;
                    [0.0, radius, radius, 0.0]
                } else {
                    [0.0; 4]
                },
            },
        }
    }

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

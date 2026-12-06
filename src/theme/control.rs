use super::{Color, ColorTokens, CornerRadius, FigmaTokens, Shadow, ShadowSet, ShadowStyle};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlVisualState {
    #[default]
    Rest,
    Hovered,
    Pressed,
    Focused,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlAppearance {
    pub background: Color,
    pub border: Color,
    pub foreground: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonPalette {
    pub rest: ControlAppearance,
    pub hovered: ControlAppearance,
    pub pressed: ControlAppearance,
}

impl ButtonPalette {
    pub const fn resolve(self, state: ControlVisualState) -> ControlAppearance {
        match state {
            ControlVisualState::Pressed => self.pressed,
            ControlVisualState::Hovered => self.hovered,
            ControlVisualState::Rest
            | ControlVisualState::Focused
            | ControlVisualState::Disabled => self.rest,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonTokens {
    pub standard: ButtonPalette,
    pub primary: ButtonPalette,
    pub accent: ButtonPalette,
    pub ghost: ButtonPalette,
    pub danger: ButtonPalette,
    pub horizontal_padding: f32,
    pub height: f32,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub focus_ring: Color,
    pub focus_ring_width: f32,
    pub disabled_opacity: f32,
    pub shadow: ShadowStyle,
    pub pressed_shadow: ShadowStyle,
    pub omochi_shadow: ShadowStyle,
}

impl ButtonTokens {
    pub const fn from_colors(colors: ColorTokens, dark: bool) -> Self {
        let transparent = Color::TRANSPARENT;
        // Primary actions use the application accent so they remain immediately
        // identifiable without adding extra weight or decoration.
        let primary_rest = colors.accent;
        let primary_hover = colors.accent_hovered;
        let primary_pressed = colors.accent_pressed;
        let primary_foreground = Color::WHITE;
        let standard_rest = if dark {
            colors.elevated_surface
        } else {
            colors.surface
        };
        let standard_hover = if dark {
            colors.border
        } else {
            colors.surface_muted
        };
        let standard_pressed = if dark {
            colors.border_strong
        } else {
            colors.border
        };
        let ghost_hover = colors.text_primary.with_alpha(if dark { 24 } else { 14 });
        let ghost_pressed = colors.text_primary.with_alpha(if dark { 40 } else { 28 });

        Self {
            standard: ButtonPalette {
                rest: ControlAppearance {
                    background: standard_rest,
                    border: colors.border,
                    foreground: colors.text_primary,
                },
                hovered: ControlAppearance {
                    background: standard_hover,
                    border: colors.border,
                    foreground: colors.text_primary,
                },
                pressed: ControlAppearance {
                    background: standard_pressed,
                    border: colors.border,
                    foreground: colors.text_primary,
                },
            },
            primary: solid_palette(
                primary_rest,
                primary_hover,
                primary_pressed,
                primary_foreground,
            ),
            accent: solid_palette(
                colors.accent,
                colors.accent_hovered,
                colors.accent_pressed,
                Color::WHITE,
            ),
            ghost: ButtonPalette {
                rest: ControlAppearance {
                    background: transparent,
                    border: transparent,
                    foreground: colors.text_primary,
                },
                hovered: ControlAppearance {
                    background: ghost_hover,
                    border: transparent,
                    foreground: colors.text_primary,
                },
                pressed: ControlAppearance {
                    background: ghost_pressed,
                    border: transparent,
                    foreground: colors.text_primary,
                },
            },
            danger: ButtonPalette {
                rest: ControlAppearance {
                    background: standard_rest,
                    border: colors.border,
                    foreground: colors.destructive,
                },
                hovered: ControlAppearance {
                    background: standard_hover,
                    border: colors.border,
                    foreground: colors.destructive,
                },
                pressed: ControlAppearance {
                    background: standard_pressed,
                    border: colors.border,
                    foreground: colors.destructive,
                },
            },
            horizontal_padding: super::ControlMetrics::HORIZONTAL_PADDING,
            height: super::ControlMetrics::DEFAULT.height,
            radius: super::ControlMetrics::RADIUS,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            focus_ring: colors.focus_ring,
            focus_ring_width: 2.0,
            disabled_opacity: 0.42,
            shadow: ShadowStyle::Custom(ShadowSet::single(Shadow::new(
                Color::rgba(0, 0, 0, if dark { 22 } else { 14 }),
                0.0,
                1.0,
                1.0,
                0.0,
            ))),
            pressed_shadow: ShadowStyle::Custom(ShadowSet::single(Shadow::new(
                Color::rgba(0, 0, 0, if dark { 16 } else { 10 }),
                0.0,
                0.5,
                0.0,
                0.0,
            ))),
            omochi_shadow: ShadowStyle::Custom(ShadowSet::double(
                Shadow::new(
                    Color::rgba(0, 0, 0, if dark { 24 } else { 16 }),
                    0.0,
                    1.0,
                    1.5,
                    0.0,
                ),
                Shadow::new(
                    Color::rgba(0, 0, 0, if dark { 12 } else { 7 }),
                    0.0,
                    1.5,
                    3.0,
                    0.0,
                ),
            )),
        }
    }
}

/// Visual and dimensional recipe shared by every standard text field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFieldTokens {
    pub background: Color,
    pub disabled_background: Color,
    pub border: Color,
    pub hovered_border: Color,
    pub focused_border: Color,
    pub invalid_border: Color,
    pub foreground: Color,
    pub leading_foreground: Color,
    pub placeholder_foreground: Color,
    pub disabled_foreground: Color,
    pub focus_ring: Color,
    pub selection: Color,
    pub caret: Color,
    pub horizontal_padding: f32,
    /// Optical correction applied after geometric vertical centering.
    pub text_offset_y: f32,
    pub min_width: f32,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub focus_ring_width: f32,
    pub selection_radius: f32,
    pub caret_width: f32,
}

impl TextFieldTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.surface,
            disabled_background: colors.surface_subtle,
            border: colors.border,
            hovered_border: colors.text_secondary,
            focused_border: colors.accent,
            invalid_border: colors.destructive,
            foreground: colors.text_primary,
            leading_foreground: colors.text_secondary,
            placeholder_foreground: colors.text_tertiary,
            disabled_foreground: colors.text_disabled,
            focus_ring: colors.focus_ring,
            selection: colors.accent_soft,
            caret: colors.accent,
            horizontal_padding: super::ControlMetrics::HORIZONTAL_PADDING,
            text_offset_y: 0.0,
            min_width: 100.0,
            radius: CornerRadius::Small,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            focus_ring_width: 2.0,
            selection_radius: 3.0,
            caret_width: 2.0,
        }
    }
}

/// Standard list-row recipe, including selection and secondary content colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListTokens {
    pub background: Color,
    pub hovered_background: Color,
    pub selected_background: Color,
    pub inactive_selected_background: Color,
    pub inactive_selected_foreground: Color,
    pub disabled_foreground: Color,
    pub foreground: Color,
    pub selected_foreground: Color,
    pub secondary_foreground: Color,
    pub leading_foreground: Color,
    pub status_marker: Color,
    pub row_padding: f32,
}

impl ListTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: Color::TRANSPARENT,
            hovered_background: colors.surface_muted,
            selected_background: colors.accent_soft,
            inactive_selected_background: colors.surface_muted,
            inactive_selected_foreground: colors.text_primary,
            disabled_foreground: colors.text_disabled,
            foreground: colors.text_primary,
            selected_foreground: colors.accent,
            secondary_foreground: colors.text_secondary,
            leading_foreground: colors.text_secondary,
            status_marker: colors.accent,
            row_padding: FigmaTokens::SPACING.space_8,
        }
    }
}

/// Standard modal surface recipe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogTokens {
    pub background: Color,
    /// モーダル表示時に背後のコンテンツを覆う共通の背景色。
    pub backdrop: Color,
    pub border: Color,
    pub padding: f32,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub shadow: ShadowStyle,
}

impl DialogTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.elevated_surface,
            backdrop: modal_backdrop(colors.background),
            border: colors.border_strong,
            padding: FigmaTokens::SPACING.space_16,
            radius: CornerRadius::Large,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            shadow: ShadowStyle::Window,
        }
    }
}

pub(super) const fn modal_backdrop(background: Color) -> Color {
    let brightness = background.red as u32 * 299
        + background.green as u32 * 587
        + background.blue as u32 * 114;
    Color::rgba(0, 0, 0, if brightness < 128_000 { 112 } else { 72 })
}

/// Shared recipe for checkbox and radio interaction surfaces and indicators.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionControlTokens {
    pub interaction_background: Color,
    pub interaction_hovered_background: Color,
    pub foreground: Color,
    pub disabled_foreground: Color,
    pub selected: Color,
    pub disabled_selected: Color,
    pub indicator_background: Color,
    pub disabled_indicator_background: Color,
    pub border: Color,
    pub disabled_border: Color,
    pub content_padding: f32,
    pub interaction_radius: CornerRadius,
    pub stroke_width: f32,
}

impl SelectionControlTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            interaction_background: Color::TRANSPARENT,
            interaction_hovered_background: colors.text_primary.with_alpha(14),
            foreground: colors.text_primary,
            disabled_foreground: colors.text_disabled,
            selected: colors.accent,
            disabled_selected: colors.accent.with_alpha(107),
            indicator_background: colors.surface,
            disabled_indicator_background: colors.surface_subtle,
            border: colors.border_strong,
            disabled_border: colors.border,
            content_padding: FigmaTokens::SPACING.space_4,
            interaction_radius: CornerRadius::Small,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchTokens {
    pub interaction_background: Color,
    pub foreground: Color,
    pub disabled_foreground: Color,
    pub off: Color,
    pub off_hovered: Color,
    pub off_pressed: Color,
    pub on: Color,
    pub on_hovered: Color,
    pub on_pressed: Color,
    pub knob: Color,
    pub off_knob: Color,
    pub off_border: Color,
    pub disabled_knob: Color,
    pub knob_border: Color,
    pub knob_shadow: ShadowStyle,
    pub stroke_width: f32,
    pub disabled_opacity: f32,
    pub content_padding: f32,
}

impl SwitchTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            interaction_background: Color::TRANSPARENT,
            foreground: colors.text_primary,
            disabled_foreground: colors.text_disabled,
            off: colors.surface_muted,
            off_hovered: colors.border,
            off_pressed: colors.border_strong,
            on: colors.accent,
            on_hovered: colors.accent_hovered,
            on_pressed: colors.accent_pressed,
            knob: Color::WHITE,
            off_knob: Color::WHITE,
            off_border: Color::TRANSPARENT,
            disabled_knob: Color::rgba(255, 255, 255, 170),
            knob_border: colors.border_strong,
            knob_shadow: ShadowStyle::Custom(ShadowSet::double(
                Shadow::new(Color::rgba(0, 0, 0, 18), 0.0, 1.0, 1.5, 0.0),
                Shadow::new(Color::rgba(0, 0, 0, 8), 0.0, 1.5, 3.0, 0.0),
            )),
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            disabled_opacity: 0.45,
            content_padding: FigmaTokens::SPACING.space_4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderTokens {
    pub level_track: Color,
    pub level_fill: Color,
    pub label: Color,
    pub disabled_label: Color,
    pub track: Color,
    pub fill: Color,
    pub hovered_fill: Color,
    pub pressed_fill: Color,
    pub knob: Color,
    pub hovered_knob: Color,
    pub disabled_knob: Color,
    pub knob_border: Color,
    pub hovered_knob_border: Color,
    pub knob_shadow: ShadowStyle,
    pub knob_radius: CornerRadius,
    pub focus_ring: Color,
    pub disabled_opacity: f32,
    pub stroke_width: f32,
    pub focus_ring_width: f32,
}

impl SliderTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            level_track: if colors.background.red < 128 {
                Color::rgb(76, 76, 78)
            } else {
                Color::rgb(216, 216, 216)
            },
            level_fill: Color::WHITE,
            label: colors.text_primary,
            disabled_label: colors.text_disabled,
            track: colors.border,
            fill: colors.accent,
            hovered_fill: colors.accent_hovered,
            pressed_fill: colors.accent_pressed,
            knob: Color::WHITE,
            hovered_knob: Color::WHITE,
            disabled_knob: Color::rgba(255, 255, 255, 170),
            knob_border: colors.border,
            hovered_knob_border: colors.border_strong,
            knob_shadow: ShadowStyle::Custom(ShadowSet::double(
                Shadow::new(Color::rgba(0, 0, 0, 16), 0.0, 1.0, 1.5, 0.0),
                Shadow::new(Color::rgba(0, 0, 0, 7), 0.0, 1.5, 3.0, 0.0),
            )),
            knob_radius: CornerRadius::ExtraLarge,
            focus_ring: colors.focus_ring,
            disabled_opacity: 0.45,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            focus_ring_width: 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectedSelectionTokens {
    pub spacing: f32,
    pub inner_radius: f32,
    pub pressed_inner_radius: f32,
    pub selected_symbol: crate::components::SymbolName,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedControlTokens {
    pub background: Color,
    pub border: Color,
    pub indicator_background: Color,
    pub indicator_border: Color,
    pub foreground: Color,
    pub selected_foreground: Color,
    pub disabled_foreground: Color,
    pub focus_ring: Color,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub focus_ring_width: f32,
    pub indicator_shadow: ShadowStyle,
    pub connected: Option<ConnectedSelectionTokens>,
}

impl SegmentedControlTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        let dark = colors.background.red < 80;
        Self {
            background: if dark {
                colors.surface_muted
            } else {
                Color::rgb(232, 234, 237)
            },
            border: if dark {
                colors.border.with_alpha(150)
            } else {
                Color::rgba(23, 24, 26, 15)
            },
            indicator_background: if dark { colors.surface } else { Color::WHITE },
            indicator_border: if dark {
                colors.border.with_alpha(190)
            } else {
                Color::rgba(23, 24, 26, 20)
            },
            foreground: if dark {
                colors.text_secondary
            } else {
                Color::rgb(98, 102, 108)
            },
            selected_foreground: if dark {
                colors.text_primary
            } else {
                Color::rgb(23, 24, 26)
            },
            disabled_foreground: colors.text_disabled,
            focus_ring: colors.focus_ring.with_alpha(158),
            radius: CornerRadius::Full,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            focus_ring_width: 3.0,
            indicator_shadow: ShadowStyle::Custom(ShadowSet::single(Shadow::new(
                Color::rgba(0, 0, 0, if dark { 24 } else { 14 }),
                0.0,
                1.0,
                3.0,
                0.0,
            ))),
            connected: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverTokens {
    pub background: Color,
    pub border: Color,
    pub padding: f32,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub shadow: ShadowStyle,
}

impl PopoverTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.elevated_surface,
            border: colors.border_strong,
            padding: FigmaTokens::SPACING.space_8,
            radius: CornerRadius::Medium,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            shadow: ShadowStyle::Floating,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerTokens {
    pub background: Color,
    pub hovered_background: Color,
    pub border: Color,
    pub hovered_border: Color,
    pub foreground: Color,
    pub disabled_foreground: Color,
    pub indicator: Color,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub radius: CornerRadius,
}

impl PickerTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.elevated_surface,
            hovered_background: colors.surface_subtle,
            border: colors.border,
            hovered_border: colors.border_strong,
            foreground: colors.text_primary,
            disabled_foreground: colors.text_disabled,
            indicator: colors.text_secondary,
            horizontal_padding: super::ControlMetrics::HORIZONTAL_PADDING,
            vertical_padding: FigmaTokens::SPACING.space_2,
            radius: CornerRadius::Small,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTokens {
    pub compact_row_height: f32,
    pub compact_font_size: f32,
    pub compact_padding: f32,
    pub compact_group_gap: f32,
    pub compact_radius: f32,
    pub item_background: Color,
    pub item_hovered_background: Color,
    pub danger_hovered_background: Color,
    pub foreground: Color,
    pub secondary_foreground: Color,
    pub disabled_foreground: Color,
    pub danger_foreground: Color,
    pub item_horizontal_padding: f32,
    pub item_vertical_padding: f32,
    pub item_radius: CornerRadius,
    pub surface_radius: CornerRadius,
    pub surface_stroke_width: f32,
    pub surface_shadow: ShadowStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsTokens {
    pub background: Color,
    pub strip_background: Color,
    pub content_background: Color,
    pub hovered_background: Color,
    pub selected_background: Color,
    pub foreground: Color,
    pub selected_foreground: Color,
    pub disabled_foreground: Color,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub radius: CornerRadius,
    pub height: f32,
    pub indicator_inset: f32,
    pub tongue_depth: f32,
    pub tongue_width: f32,
}

impl TabsTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        let dark = colors.background.red < 80;
        Self {
            background: Color::TRANSPARENT,
            strip_background: if dark {
                colors.surface_muted
            } else {
                Color::rgb(232, 234, 237)
            },
            content_background: if dark {
                colors.background
            } else {
                Color::WHITE
            },
            hovered_background: Color::TRANSPARENT,
            selected_background: if dark {
                colors.elevated_surface
            } else {
                Color::WHITE
            },
            foreground: if dark {
                colors.text_secondary
            } else {
                Color::rgb(98, 102, 108)
            },
            selected_foreground: if dark {
                colors.text_primary
            } else {
                Color::rgb(23, 24, 26)
            },
            disabled_foreground: colors.text_disabled,
            horizontal_padding: FigmaTokens::SPACING.space_8,
            vertical_padding: FigmaTokens::SPACING.space_2,
            radius: CornerRadius::Custom(15.0),
            height: 45.0,
            indicator_inset: 4.0,
            tongue_depth: 6.0,
            tongue_width: 68.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepperTokens {
    pub background: Color,
    pub hovered_background: Color,
    pub border: Color,
    pub hovered_border: Color,
    pub foreground: Color,
    pub disabled_foreground: Color,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub radius: CornerRadius,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressKeyframe {
    pub delay_ms: u32,
    pub duration_ms: u32,
    pub easing: [f32; 4],
}

impl ProgressKeyframe {
    pub(crate) const fn new(delay_ms: u32, duration_ms: u32, easing: [f32; 4]) -> Self {
        Self { delay_ms, duration_ms, easing }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearProgressMotion {
    pub cycle_ms: u32,
    /// Start and end keyframes for each moving segment, ordered left to right.
    pub segments: [[ProgressKeyframe; 2]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircularProgressMotion {
    pub cycle_ms: u32,
    pub rotation_degrees: f32,
    pub turn_steps: u32,
    pub turn_step_ms: u32,
    pub sweep: [f32; 2],
    pub contraction_easing: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircularProgressWave {
    pub diameter: f32,
    pub wavelength: f32,
    pub inner_radius: f32,
    pub corner_radii: [f32; 2],
    pub tip_smoothing: f32,
    pub cycle_ms: u32,
    pub progress_range: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircularProgressTokens {
    pub diameter: f32,
    pub stroke_width: f32,
    pub track_gap: f32,
    pub show_indeterminate_track: bool,
    pub motion: CircularProgressMotion,
    pub wave: Option<CircularProgressWave>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearProgressWave {
    pub height: f32,
    pub wavelength: f32,
    pub indeterminate_wavelength: f32,
    pub cycle_ms: u32,
    pub progress_range: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressBarTokens {
    pub track: Color,
    pub disabled_track: Color,
    pub fill: Color,
    pub disabled_fill: Color,
    pub radius: CornerRadius,
    pub track_height: Option<f32>,
    pub track_gap: f32,
    pub stop_size: f32,
    pub circular: CircularProgressTokens,
    pub linear_wave: Option<LinearProgressWave>,
    pub linear_motion: LinearProgressMotion,
}

impl ProgressBarTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            track: colors.surface_subtle,
            disabled_track: colors.border,
            fill: colors.accent,
            disabled_fill: colors.text_tertiary,
            radius: CornerRadius::Full,
            track_height: None,
            track_gap: 0.0,
            stop_size: 0.0,
            linear_wave: None,
            linear_motion: LinearProgressMotion {
                cycle_ms: 1800,
                segments: [
                    [
                        ProgressKeyframe::new(1267, 533, [0.1, 0.0, 0.45, 1.0]),
                        ProgressKeyframe::new(1000, 567, [0.0, 0.0, 0.65, 1.0]),
                    ],
                    [
                        ProgressKeyframe::new(333, 850, [0.4, 0.0, 1.0, 1.0]),
                        ProgressKeyframe::new(0, 750, [0.2, 0.0, 0.8, 1.0]),
                    ],
                ],
            },
            circular: CircularProgressTokens {
                diameter: 32.0,
                stroke_width: 3.0,
                track_gap: 0.0,
                show_indeterminate_track: true,
                wave: None,
                motion: CircularProgressMotion {
                    cycle_ms: 1100,
                    rotation_degrees: 360.0,
                    turn_steps: 0,
                    turn_step_ms: 0,
                    sweep: [0.25, 0.25],
                    contraction_easing: [0.0, 0.0, 1.0, 1.0],
                },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipTokens {
    pub minimum_width: f32,
    pub maximum_width: f32,
    pub background: Color,
    pub foreground: Color,
    pub border: Color,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub minimum_height: f32,
    pub radius: CornerRadius,
    pub stroke_width: f32,
    pub shadow: ShadowStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MessageBubbleTokens {
    pub received_background: Color,
    pub received_foreground: Color,
    pub sent_background: Color,
    pub sent_foreground: Color,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub radius: CornerRadius,
}

/// Material notification indicators. The label grows with accessibility text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotificationBadgeTokens {
    pub background: Color,
    pub foreground: Color,
    pub dot_diameter: f32,
    pub count_minimum: f32,
    pub count_padding: f32,
    pub label: super::TypographyToken,
    pub radius: CornerRadius,
}

/// Visual recipe for compact, non-interactive status badges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeTokens {
    pub neutral_background: Color,
    pub neutral_foreground: Color,
    pub accent_background: Color,
    pub accent_foreground: Color,
    pub success_background: Color,
    pub warning_background: Color,
    pub error_background: Color,
    pub semantic_foreground: Color,
    pub notification: Option<NotificationBadgeTokens>,
    pub horizontal_padding: f32,
    pub vertical_padding: f32,
    pub radius: CornerRadius,
}

impl BadgeTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            neutral_background: colors.surface_subtle,
            neutral_foreground: colors.text_secondary,
            accent_background: colors.accent_soft,
            accent_foreground: colors.accent,
            success_background: colors.success_soft,
            warning_background: colors.warning_soft,
            error_background: colors.destructive_soft,
            semantic_foreground: colors.text_primary,
            notification: None,
            horizontal_padding: FigmaTokens::SPACING.space_8,
            vertical_padding: FigmaTokens::SPACING.space_2,
            radius: CornerRadius::Small,
        }
    }
}

/// Default presentation for identity avatars. Explicit component colors can
/// still override this recipe when an application has a meaningful identity
/// color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarTokens {
    pub background: Color,
    pub foreground: Color,
}

/// Surface appearance for a semantic card variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardSurfaceTokens {
    pub background: Color,
    pub border: Color,
    pub shadow: ShadowStyle,
    pub stroke_width: f32,
}

/// Default chrome and spacing for standard cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardTokens {
    pub elevated: CardSurfaceTokens,
    pub outlined: CardSurfaceTokens,
    pub background: Color,
    pub border: Color,
    pub padding: f32,
    pub compact_padding: f32,
    pub radius: CornerRadius,
    pub shadow: ShadowStyle,
    pub stroke_width: f32,
}

impl CardTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        let outlined = CardSurfaceTokens {
            background: colors.surface,
            border: colors.border,
            shadow: ShadowStyle::None,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
        };
        Self {
            elevated: CardSurfaceTokens { shadow: ShadowStyle::Card, ..outlined },
            outlined,
            background: colors.surface,
            border: colors.border,
            padding: FigmaTokens::SPACING.space_16,
            compact_padding: FigmaTokens::SPACING.space_8,
            radius: CornerRadius::Card,
            shadow: ShadowStyle::None,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
        }
    }
}

/// Semantic backgrounds and floating chrome used by standard surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceTokens {
    pub app_background: Color,
    pub pane_background: Color,
    pub sidebar_background: Color,
    pub floating_background: Color,
    pub floating_border: Color,
    pub floating_radius: CornerRadius,
    pub floating_shadow: ShadowStyle,
    pub floating_stroke_width: f32,
}

impl SurfaceTokens {
    /// 浮遊面の影が外形から広がる最大距離を返します。
    ///
    /// `shadows`には描画時と同じテーマの影トークンを渡します。描画後の消し残しを
    /// 防ぐため、ポップアップの再描画範囲・アニメーション範囲の計算に使用します。
    pub fn shadow_outset(&self, shadows: &super::ShadowTokens) -> f32 {
        self.floating_shadow.resolve(shadows).map_or(0.0, |set| {
            set.layers
                .iter()
                .flatten()
                .map(|shadow| {
                    shadow.blur_radius.max(0.0)
                        + shadow.spread.max(0.0)
                        + shadow.offset_x.abs().max(shadow.offset_y.abs())
                })
                .fold(0.0_f32, f32::max)
        })
    }

    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            app_background: colors.background,
            pane_background: colors.surface,
            sidebar_background: colors.surface_subtle,
            floating_background: colors.elevated_surface,
            floating_border: colors.border,
            floating_radius: CornerRadius::Card,
            floating_shadow: ShadowStyle::Floating,
            floating_stroke_width: FigmaTokens::SHAPE.stroke_default,
        }
    }
}

impl AvatarTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.surface_subtle,
            foreground: colors.text_secondary,
        }
    }
}

impl MessageBubbleTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            received_background: colors.surface_subtle,
            received_foreground: colors.text_primary,
            sent_background: colors.accent,
            sent_foreground: Color::WHITE,
            horizontal_padding: FigmaTokens::SPACING.space_12,
            vertical_padding: FigmaTokens::SPACING.space_8,
            radius: CornerRadius::ExtraLarge,
        }
    }
}

impl TooltipTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            minimum_width: 0.0,
            maximum_width: 320.0,
            background: colors.elevated_surface,
            foreground: colors.text_primary,
            border: colors.border,
            horizontal_padding: FigmaTokens::SPACING.space_8 + FigmaTokens::SHAPE.stroke_default,
            vertical_padding: FigmaTokens::SPACING.space_2,
            minimum_height: 24.0,
            radius: CornerRadius::Small,
            stroke_width: FigmaTokens::SHAPE.stroke_default,
            shadow: ShadowStyle::Card,
        }
    }
}

impl StepperTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            background: colors.surface,
            hovered_background: colors.surface_subtle,
            border: colors.border,
            hovered_border: colors.border_strong,
            foreground: colors.text_primary,
            disabled_foreground: colors.text_disabled,
            horizontal_padding: FigmaTokens::SPACING.space_8,
            vertical_padding: FigmaTokens::SPACING.space_2,
            radius: CornerRadius::Small,
        }
    }
}

impl MenuTokens {
    pub const fn from_colors(colors: ColorTokens) -> Self {
        Self {
            compact_row_height: super::ControlMetrics::DEFAULT.small_height,
            compact_font_size: super::ControlMetrics::DEFAULT.font_size,
            compact_padding: FigmaTokens::SPACING.space_8,
            compact_group_gap: FigmaTokens::SPACING.space_8,
            compact_radius: 14.0,
            item_background: Color::TRANSPARENT,
            item_hovered_background: colors.surface_subtle,
            danger_hovered_background: colors.destructive_soft,
            foreground: colors.text_primary,
            secondary_foreground: colors.text_tertiary,
            disabled_foreground: colors.text_disabled,
            danger_foreground: colors.destructive,
            item_horizontal_padding: FigmaTokens::SPACING.space_8,
            item_vertical_padding: FigmaTokens::SPACING.space_2,
            item_radius: CornerRadius::Small,
            surface_radius: CornerRadius::Medium,
            surface_stroke_width: FigmaTokens::SHAPE.stroke_default,
            surface_shadow: ShadowStyle::Floating,
        }
    }
}

const fn solid_palette(
    rest: Color,
    hovered: Color,
    pressed: Color,
    foreground: Color,
) -> ButtonPalette {
    ButtonPalette {
        rest: ControlAppearance {
            background: rest,
            border: rest,
            foreground,
        },
        hovered: ControlAppearance {
            background: hovered,
            border: hovered,
            foreground,
        },
        pressed: ControlAppearance {
            background: pressed,
            border: pressed,
            foreground,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_buttons_use_the_accent_with_readable_contrast() {
        let light = ButtonTokens::from_colors(super::super::theme::Theme::LIGHT.colors, false);
        let dark = ButtonTokens::from_colors(super::super::theme::Theme::DARK.colors, true);

        assert_eq!(
            light.primary.rest.background,
            super::super::theme::Theme::LIGHT.colors.accent
        );
        assert_eq!(light.primary.rest.foreground, Color::WHITE);
        assert_eq!(
            dark.primary.rest.background,
            super::super::theme::Theme::DARK.colors.accent
        );
        assert_eq!(dark.primary.rest.foreground, Color::WHITE);
    }

    #[test]
    fn control_focus_ring_uses_the_semantic_focus_color() {
        let colors = super::super::theme::Theme::LIGHT.colors;
        assert_eq!(
            ButtonTokens::from_colors(colors, false).focus_ring,
            colors.focus_ring
        );
    }

    #[test]
    fn slider_thumb_stays_white_in_both_appearances() {
        for theme in [
            super::super::theme::Theme::LIGHT,
            super::super::theme::Theme::DARK,
        ] {
            let slider = SliderTokens::from_colors(theme.colors);
            assert_eq!(slider.knob, Color::WHITE);
            assert_eq!(slider.hovered_knob, Color::WHITE);
        }
    }

    #[test]
    fn switch_thumb_stays_white_in_both_appearances() {
        for theme in [
            super::super::theme::Theme::LIGHT,
            super::super::theme::Theme::DARK,
        ] {
            let switch = SwitchTokens::from_colors(theme.colors);
            assert_eq!(switch.knob, Color::WHITE);
        }
    }

    #[test]
    fn segmented_indicator_shadow_stays_compact() {
        for theme in [
            super::super::theme::Theme::LIGHT,
            super::super::theme::Theme::DARK,
        ] {
            let segmented = SegmentedControlTokens::from_colors(theme.colors);
            let ShadowStyle::Custom(shadows) = segmented.indicator_shadow else {
                panic!("segmented indicator should use its compact shadow recipe");
            };
            let shadow = shadows.layers[0].expect("indicator shadow should have one layer");
            assert!(shadow.color.alpha <= 24);
            assert!(shadow.offset_y <= 1.0);
            assert!(shadow.blur_radius <= 3.0);
            assert_eq!(shadows.layers[1], None);
        }
    }

    #[test]
    fn standard_buttons_keep_theme_specific_surface_depth() {
        let light_theme = super::super::theme::Theme::LIGHT;
        let dark_theme = super::super::theme::Theme::DARK;
        let light = ButtonTokens::from_colors(light_theme.colors, false);
        let dark = ButtonTokens::from_colors(dark_theme.colors, true);

        assert_eq!(light.standard.rest.background, light_theme.colors.surface);
        assert_eq!(
            light.standard.hovered.background,
            light_theme.colors.surface_muted
        );
        assert_eq!(light.standard.pressed.background, light_theme.colors.border);
        assert_eq!(
            dark.standard.rest.background,
            dark_theme.colors.elevated_surface
        );
        assert_eq!(dark.standard.hovered.background, dark_theme.colors.border);
        assert_eq!(
            dark.standard.pressed.background,
            dark_theme.colors.border_strong
        );
        assert_eq!(light.standard.rest.border, light_theme.colors.border);
        assert_eq!(dark.standard.rest.border, dark_theme.colors.border);
    }
}

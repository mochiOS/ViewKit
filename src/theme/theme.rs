#![allow(clippy::missing_const_for_thread_local)]

//! ViewKit全体の外観テーマを定義

use super::{
    AvatarTokens, BadgeTokens, BrowserTokens, ButtonDesign, ButtonTokens, CardTokens, Color, ColorTokens,
    ControlMetrics, DesignSystem, DialogTokens, DividerTokens, FigmaColorTokens, FigmaTokens, LayoutTokens,
    ListTokens, MenuTokens, MessageBubbleTokens, MotionTokens, PickerTokens, PopoverTokens,
    ProgressBarTokens, RadiusTokens, ScrollBarTokens, SegmentedControlTokens,
    SelectionControlTokens, ShadowTokens, ShellTokens, SliderTokens, SnackbarTokens, SpacingTokens, StepperTokens,
    SurfaceTokens, SwitchTokens, TabsTokens, TextFieldTokens, TooltipTokens,
};
use crate::{components::SymbolSet, typography::Typography};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub design_system: DesignSystem,
    dark: bool,
    /// Use larger, more distinct system window controls.
    pub prominent_window_controls: bool,
    /// Keep the edges of enabled buttons visible without pointer hover.
    pub show_button_boundaries: bool,
    pub symbols: SymbolSet,
    pub button_design: ButtonDesign,
    pub colors: ColorTokens,
    pub typography: Typography,
    pub controls: ControlMetrics,
    pub button: ButtonTokens,
    pub text_field: TextFieldTokens,
    pub list: ListTokens,
    pub dialog: DialogTokens,
    pub selection_control: SelectionControlTokens,
    pub switch: SwitchTokens,
    pub slider: SliderTokens,
    pub segmented_control: SegmentedControlTokens,
    pub popover: PopoverTokens,
    pub picker: PickerTokens,
    pub menu: MenuTokens,
    pub tabs: TabsTokens,
    pub stepper: StepperTokens,
    pub progress_bar: ProgressBarTokens,
    pub tooltip: TooltipTokens,
    pub snackbar: SnackbarTokens,
    pub message_bubble: MessageBubbleTokens,
    pub badge: BadgeTokens,
    pub avatar: AvatarTokens,
    pub card: CardTokens,
    pub surface: SurfaceTokens,
    pub radius: RadiusTokens,
    pub spacing: SpacingTokens,
    pub shadows: ShadowTokens,
    pub divider: DividerTokens,
    pub layout: LayoutTokens,
    pub scrollbar: ScrollBarTokens,
    pub motion: MotionTokens,
    pub shell: ShellTokens,
    pub browser: BrowserTokens,
}

impl Theme {
    pub const LIGHT: Self = Self {
        design_system: DesignSystem::Omochi,
        prominent_window_controls: false,
        show_button_boundaries: false,
        dark: false,
        symbols: SymbolSet::MaterialSymbols,
        button_design: ButtonDesign::Omochi,
        colors: colors_from_figma(FigmaTokens::LIGHT, false),
        typography: Typography::DEFAULT,
        controls: ControlMetrics::DEFAULT,
        button: ButtonTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false), false),
        text_field: TextFieldTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        list: ListTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        dialog: DialogTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        selection_control: SelectionControlTokens::from_colors(colors_from_figma(
            FigmaTokens::LIGHT,
            false,
        )),
        switch: SwitchTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        slider: SliderTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        segmented_control: SegmentedControlTokens::from_colors(colors_from_figma(
            FigmaTokens::LIGHT,
            false,
        )),
        popover: PopoverTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        picker: PickerTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        menu: MenuTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        tabs: TabsTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        stepper: StepperTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        progress_bar: ProgressBarTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        tooltip: TooltipTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        snackbar: SnackbarTokens::from_shell(ShellTokens::LIGHT, ShellTokens::DARK.action),
        message_bubble: MessageBubbleTokens::from_colors(colors_from_figma(
            FigmaTokens::LIGHT,
            false,
        )),
        badge: BadgeTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        avatar: AvatarTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        card: CardTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
        surface: SurfaceTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),

        radius: RadiusTokens::DEFAULT,
        spacing: SpacingTokens::DEFAULT,
        shadows: ShadowTokens::DEFAULT,
        divider: DividerTokens::DEFAULT,
        layout: LayoutTokens::DEFAULT,
        scrollbar: ScrollBarTokens::DEFAULT,
        motion: MotionTokens::DEFAULT,
        shell: ShellTokens::LIGHT,
        browser: BrowserTokens::from_colors(colors_from_figma(FigmaTokens::LIGHT, false)),
    };
    pub const DARK: Self = Self {
        design_system: DesignSystem::Omochi,
        prominent_window_controls: false,
        show_button_boundaries: false,
        dark: true,
        symbols: SymbolSet::MaterialSymbols,
        button_design: ButtonDesign::Omochi,
        colors: colors_from_figma(FigmaTokens::DARK, true),
        typography: Typography::DEFAULT,
        controls: ControlMetrics::DEFAULT,
        button: ButtonTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true), true),
        text_field: TextFieldTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        list: ListTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        dialog: DialogTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        selection_control: SelectionControlTokens::from_colors(colors_from_figma(
            FigmaTokens::DARK,
            true,
        )),
        switch: SwitchTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        slider: SliderTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        segmented_control: SegmentedControlTokens::from_colors(colors_from_figma(
            FigmaTokens::DARK,
            true,
        )),
        popover: PopoverTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        picker: PickerTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        menu: MenuTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        tabs: TabsTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        stepper: StepperTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        progress_bar: ProgressBarTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        tooltip: TooltipTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        snackbar: SnackbarTokens::from_shell(ShellTokens::DARK, ShellTokens::LIGHT.action_pressed),
        message_bubble: MessageBubbleTokens::from_colors(colors_from_figma(
            FigmaTokens::DARK,
            true,
        )),
        badge: BadgeTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        avatar: AvatarTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        card: CardTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
        surface: SurfaceTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),

        radius: RadiusTokens::DEFAULT,
        spacing: SpacingTokens::DEFAULT,
        shadows: ShadowTokens::DEFAULT,
        divider: DividerTokens::DEFAULT,
        layout: LayoutTokens::DEFAULT,
        scrollbar: ScrollBarTokens::DEFAULT,
        motion: MotionTokens::DEFAULT,
        shell: ShellTokens::DARK,
        browser: BrowserTokens::from_colors(colors_from_figma(FigmaTokens::DARK, true)),
    };
    pub const MATERIAL_LIGHT: Self = super::material3::theme(Self::LIGHT);
    pub const MATERIAL_DARK: Self = super::material3::theme(Self::DARK);
    pub const DEFAULT: Self = Self::LIGHT;

    pub const fn is_dark(self) -> bool {
        self.dark
    }

    /// Chooses tintable interface icons independently of the control design.
    #[must_use]
    pub const fn with_symbols(mut self, symbols: SymbolSet) -> Self {
        self.symbols = symbols;
        self
    }

    /// Chooses button presentation while keeping the selected theme and glyph family.
    #[must_use]
    pub const fn with_button_design(mut self, design: ButtonDesign) -> Self {
        self.button_design = design;
        self
    }

    #[must_use]
    pub fn with_accent(mut self, accent: Color) -> Self {
        if self.design_system == DesignSystem::Material3Expressive {
            return super::material3::with_accent(self, accent);
        }
        let dark = self.dark;
        self.colors.accent = accent;
        self.colors.accent_hovered = mix(accent, Color::WHITE, 36);
        self.colors.accent_pressed = mix(accent, Color::BLACK, 28);
        self.colors.accent_soft = accent.with_alpha(if dark { 38 } else { 25 });
        self.colors.focus_ring = accent.with_alpha(if dark { 102 } else { 71 });
        self.shell.action = accent;
        self.shell.action_hover = self.colors.accent_hovered;
        self.shell.action_pressed = self.colors.accent_pressed;
        self.shell.selection_soft = accent.with_alpha(if dark { 48 } else { 28 });
        self.shell.selection_border = accent.with_alpha(if dark { 112 } else { 72 });
        self.browser.selection = accent;
        self.recolor_components()
    }

    pub(super) const fn recolor_components(mut self) -> Self {
        self.button = ButtonTokens::from_colors(self.colors, self.dark);
        self.text_field = TextFieldTokens::from_colors(self.colors);
        self.list = ListTokens::from_colors(self.colors);
        self.dialog = DialogTokens::from_colors(self.colors);
        self.selection_control = SelectionControlTokens::from_colors(self.colors);
        self.switch = SwitchTokens::from_colors(self.colors);
        self.slider = SliderTokens::from_colors(self.colors);
        self.segmented_control = SegmentedControlTokens::from_colors(self.colors);
        self.popover = PopoverTokens::from_colors(self.colors);
        self.picker = PickerTokens::from_colors(self.colors);
        self.menu = MenuTokens::from_colors(self.colors);
        self.tabs = TabsTokens::from_colors(self.colors);
        self.stepper = StepperTokens::from_colors(self.colors);
        self.progress_bar = ProgressBarTokens::from_colors(self.colors);
        self.tooltip = TooltipTokens::from_colors(self.colors);
        self.message_bubble = MessageBubbleTokens::from_colors(self.colors);
        self.badge = BadgeTokens::from_colors(self.colors);
        self.avatar = AvatarTokens::from_colors(self.colors);
        self.card = CardTokens::from_colors(self.colors);
        self.surface = SurfaceTokens::from_colors(self.colors);
        self
    }

    /// Returns the theme currently used while constructing a View tree.
    #[must_use]
    pub fn current() -> Self {
        CURRENT_THEME.with(Cell::get)
    }

    pub(crate) fn set_current(theme: Self) {
        CURRENT_THEME.with(|current| current.set(theme));
    }
}

const fn colors_from_figma(tokens: FigmaColorTokens, dark: bool) -> ColorTokens {
    let soft_alpha = if dark { 48 } else { 24 };
    let focus_alpha = if dark { 102 } else { 72 };
    ColorTokens {
        background: tokens.background.primary,
        surface: tokens.background.primary,
        surface_subtle: tokens.background.secondary,
        surface_muted: tokens.border.subtle,
        elevated_surface: tokens.background.elevated,
        text_primary: tokens.text.primary,
        text_secondary: tokens.text.secondary,
        text_tertiary: tokens.text.tertiary,
        text_disabled: tokens.text.disabled,
        accent: tokens.accent.primary,
        accent_hovered: tokens.accent.hover,
        accent_pressed: tokens.accent.pressed,
        accent_soft: tokens.accent.subtle,
        border: tokens.border.default,
        border_strong: tokens.border.strong,
        focus_ring: tokens.accent.primary.with_alpha(focus_alpha),
        success: tokens.semantic.success,
        success_soft: tokens.semantic.success.with_alpha(soft_alpha),
        warning: tokens.semantic.warning,
        warning_soft: tokens.semantic.warning.with_alpha(soft_alpha),
        destructive: tokens.semantic.error.base,
        destructive_hovered: tokens.semantic.error.hover,
        destructive_soft: tokens.semantic.error.base.with_alpha(soft_alpha),
    }
}

thread_local! {
    static CURRENT_THEME: Cell<Theme> = const { Cell::new(Theme::DEFAULT) };
}

fn mix(base: Color, other: Color, other_weight: u8) -> Color {
    let weight = u16::from(other_weight.min(100));
    let base_weight = 100 - weight;
    let channel = |base: u8, other: u8| {
        ((u16::from(base) * base_weight + u16::from(other) * weight) / 100) as u8
    };
    Color::rgba(
        channel(base.red, other.red),
        channel(base.green, other.green),
        channel(base.blue, other.blue),
        base.alpha,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_backdrop_is_shared_and_preserved_when_accent_changes() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            assert_eq!(theme.dialog.backdrop, theme.shell.scrim);
            assert_eq!(theme.dialog.backdrop,
                theme.with_accent(Color::rgb(120, 60, 180)).dialog.backdrop);
            assert_eq!(theme.dialog.backdrop.red, 0);
            assert!(theme.dialog.backdrop.alpha > 0);
        }
        assert!(Theme::DARK.dialog.backdrop.alpha > Theme::LIGHT.dialog.backdrop.alpha);
    }

    #[test]
    fn shell_and_floating_surfaces_share_material_and_elevation() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            assert_eq!(theme.shell.panel_background, theme.surface.floating_background);
            assert_eq!(theme.shell.panel_border, theme.surface.floating_border);
            assert_eq!(Some(theme.shell.panel_shadow), theme.surface.floating_shadow.resolve(&theme.shadows));
            assert!(theme.surface.shadow_outset(&theme.shadows) >= 16.0);
            assert_eq!(theme.shell.window_background.alpha, 255);
        }
    }

    #[test]
    fn accent_is_applied_to_application_tokens() {
        let accent = Color::from_rgb_hex(0x7651c9);
        let theme = Theme::LIGHT.with_accent(accent);

        assert_eq!(theme.colors.accent, accent);
        assert_eq!(theme.shell.action, accent);
        assert_eq!(theme.shell.selection_soft, accent.with_alpha(28));
        assert_eq!(theme.shell.selection_border, accent.with_alpha(72));
        assert_eq!(theme.browser.selection, accent);
    }

    #[test]
    fn dark_accent_uses_dark_selection_opacity() {
        let accent = Color::from_rgb_hex(0x7651c9);
        let theme = Theme::DARK.with_accent(accent);

        assert_eq!(theme.shell.selection_soft, accent.with_alpha(48));
        assert_eq!(theme.shell.selection_border, accent.with_alpha(112));
    }
}

//! Presentation of the layout resources supplied by installed keyboard apps.

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::event::ViewEvent;
use crate::platform::{PlatformEvent, PointerButton, TouchPhase};
use crate::prelude::*;
use crate::theme::ControlVisualState;
use crate::view::PaintContext;
use std::{fs, io, io::Read, path::PathBuf};

fn preference_path() -> Option<PathBuf> {
    std::env::var_os("MOCHIOS_PREVIEW_CONFIG_ROOT")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("mochios/keyboard-layout"))
}

/// 現在のキーボード配列を、提供元のアプリIDを含む識別子で読み込みます。
pub fn preferred_layout() -> Option<String> {
    let mut id = String::new();
    fs::File::open(preference_path()?)
        .ok()?
        .take(513)
        .read_to_string(&mut id)
        .ok()?;
    (id.len() <= 512).then_some(id)
}

/// 選択したキーボード配列を、次の入力セッションでも使えるように保存します。
pub fn save_preferred_layout(id: &str) -> io::Result<()> {
    if id.is_empty() || id.len() > 512 || id.chars().any(char::is_control) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let path = preference_path().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::NotFound)?)?;
    let pending = path.with_extension(format!("{}.new", std::process::id()));
    fs::write(&pending, id)?;
    fs::rename(pending, path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardAction {
    Key(char),
    ToggleIme,
    Dismiss,
}

/// ソフトウェアキーを、通常の入力欄が処理するプラットフォームイベントに変換します。
pub fn software_key_event(key: char) -> PlatformEvent {
    match key {
        '\u{8}' => PlatformEvent::Backspace,
        '\n' | '\t' => PlatformEvent::KeyPressed {
            key: if key == '\n' {
                crate::platform::Key::Enter
            } else {
                crate::platform::Key::Tab
            },
            modifiers: crate::platform::KeyModifiers::default(),
        },
        key => PlatformEvent::TextInput {
            text: key.to_string(),
        },
    }
}

#[derive(Clone, Copy)]
enum Key {
    Text(char, char),
    Flick([char; 5]),
    Shift,
    Space,
    Return,
    Erase,
    Ime,
    Dismiss,
    Layout,
}

/// Accessible names from the interface language, independently of input mode.
#[derive(Clone, Copy)]
pub struct KeyboardLabels {
    pub shift: &'static str,
    pub space: &'static str,
    pub convert: &'static str,
    pub enter: &'static str,
    pub backspace: &'static str,
    pub switch_input: &'static str,
    pub switch_layout: &'static str,
    pub hide: &'static str,
    pub latin_input: &'static str,
    pub japanese_input: &'static str,
}

impl KeyboardLabels {
    pub const ENGLISH: Self = Self {
        shift: "Shift",
        space: "Space",
        convert: "Convert",
        enter: "Enter",
        backspace: "Backspace",
        switch_input: "Switch input mode",
        switch_layout: "Switch keyboard layout",
        hide: "Hide keyboard",
        latin_input: "Latin input",
        japanese_input: "Japanese input",
    };
}

#[derive(Clone, Copy)]
pub enum KeyboardTray {
    Docked { footer: f32 },
    Floating { bounds: Rect },
}

pub struct KeyboardLayout {
    pub name: String,
    rows: Vec<Vec<Key>>,
    pub kana: bool,
}

impl KeyboardLayout {
    pub fn preferred_width(&self, available: f32, theme: &Theme) -> f32 {
        let units = if self.kana { 8.5 } else { 36.0 };
        available.min(theme.controls.touch_height * units)
    }

    pub fn preferred_height(&self, width: f32, theme: &Theme) -> f32 {
        let touch = theme.controls.touch_height;
        let key = (width / if self.kana { 7.0 } else { 22.0 }).clamp(touch, touch * 1.35);
        let rows = self.rows.len() as f32;
        rows * key + (rows - 1.0) * theme.spacing.extra_small + 2.0 * theme.spacing.medium
    }
}

/// The control tokens begin with '@'. Flick keys list center, left, up,
/// right and down. A dash in a flick slot repeats the center.
pub fn parse_layouts(text: &str) -> Option<Vec<KeyboardLayout>> {
    if text.len() > 16 * 1024 {
        return None;
    }
    let mut layouts: Vec<KeyboardLayout> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            continue;
        }
        if let Some(title) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            if title.is_empty() || title.chars().count() > 24 || layouts.len() >= 8 {
                return None;
            }
            layouts.push(KeyboardLayout {
                name: title.into(),
                rows: Vec::new(),
                kana: false,
            });
            continue;
        }
        let layout = layouts.last_mut()?;
        let row = line
            .split_ascii_whitespace()
            .map(parse_key)
            .collect::<Option<Vec<_>>>()?;
        if row.is_empty() || row.len() > 16 || layout.rows.len() >= 6 {
            return None;
        }
        layout.kana |= row.iter().any(|key| matches!(key, Key::Flick(_)));
        layout.rows.push(row);
    }
    (!layouts.is_empty() && layouts.iter().all(|layout| !layout.rows.is_empty())).then_some(layouts)
}

fn character(value: &str) -> Option<char> {
    let key = if let Some(hex) = value.strip_prefix("U+") {
        char::from_u32(u32::from_str_radix(hex, 16).ok()?)?
    } else {
        let mut chars = value.chars();
        let key = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        key
    };
    (!key.is_control()).then_some(key)
}

fn parse_key(token: &str) -> Option<Key> {
    Some(match token {
        "@layout" => Key::Layout,
        "@shift" => Key::Shift,
        "@space" => Key::Space,
        "@return" => Key::Return,
        "@erase" => Key::Erase,
        "@ime" => Key::Ime,
        "@hide" => Key::Dismiss,
        _ if token.starts_with('+') && token.len() > 1 => {
            let mut chars = token[1..].chars();
            let center = chars.next()?;
            let mut choices = [center; 5];
            for choice in &mut choices[1..] {
                let value = chars.next()?;
                if value != '-' {
                    *choice = value;
                }
            }
            if chars.next().is_some() || choices.iter().any(|choice| choice.is_control()) {
                return None;
            }
            Key::Flick(choices)
        }
        _ => {
            if let Some((normal, shifted)) = token.split_once('|') {
                Key::Text(character(normal)?, character(shifted)?)
            } else {
                let key = character(token)?;
                Key::Text(key, key.to_ascii_uppercase())
            }
        }
    })
}

impl Key {
    fn weight(self) -> f32 {
        match self {
            Self::Space => 4.5,
            Self::Return | Self::Erase | Self::Shift | Self::Layout => 1.5,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Press {
    id: u64,
    index: usize,
    origin: Point,
    point: Point,
}

#[derive(Default)]
pub struct SoftwareKeyboard {
    pub selected: usize,
    shifted: bool,
    press: Option<Press>,
}

impl SoftwareKeyboard {
    pub fn cancel(&mut self) {
        self.press = None;
        self.shifted = false;
    }

    pub fn height(layouts: &[KeyboardLayout], theme: &Theme) -> f32 {
        let rows = layouts
            .iter()
            .map(|layout| layout.rows.len())
            .max()
            .unwrap_or(0);
        if rows == 0 {
            return 0.0;
        }
        let gap = theme.spacing.extra_small;
        rows as f32 * (theme.controls.touch_height + gap) + gap
    }

    fn keys(&self, layouts: &[KeyboardLayout], bounds: Rect, theme: &Theme) -> Vec<(Key, Rect)> {
        let Some(layout) = layouts.get(self.selected) else {
            return Vec::new();
        };
        let width = if layout.kana {
            bounds.size.width
        } else {
            layout.preferred_width(bounds.size.width, theme)
        };
        let gap = theme.spacing.extra_small.min(width / 70.0);
        let inset = theme.spacing.medium.min(width / 28.0);
        let x = bounds.origin.x + (bounds.size.width - width) / 2.0 + inset;
        let vertical_inset = theme.spacing.medium.min(bounds.size.height / 8.0);
        let rows = layout.rows.len() as f32;
        let height = (bounds.size.height - 2.0 * vertical_inset + gap) / rows;
        let mut keys = Vec::new();
        for (row_index, row) in layout.rows.iter().enumerate() {
            let weight = |key: Key| if layout.kana { 1.0 } else { key.weight() };
            let total = row.iter().copied().map(weight).sum::<f32>();
            let unit = (width - 2.0 * inset - (row.len() - 1) as f32 * gap).max(0.0) / total;
            let mut left = x;
            for key in row.iter().copied() {
                let width = unit * weight(key);
                keys.push((
                    key,
                    Rect::new(
                        left,
                        bounds.origin.y + vertical_inset + row_index as f32 * height,
                        width,
                        (height - gap).max(0.0),
                    ),
                ));
                left += width + gap;
            }
        }
        keys
    }

    pub fn paint(
        &self,
        layouts: &[KeyboardLayout],
        bounds: Rect,
        japanese: bool,
        context: &mut PaintContext<'_>,
    ) {
        self.paint_with_footer(layouts, bounds, 0.0, japanese, context);
    }

    /// Shows the current arrangement as a single read-only preview.
    ///
    /// Use `paint` for an interactive keyboard that dispatches key actions.
    pub fn paint_preview(
        &self,
        layouts: &[KeyboardLayout],
        bounds: Rect,
        japanese: bool,
        label: &str,
        context: &mut PaintContext<'_>,
    ) {
        if layouts.get(self.selected).is_none() {
            return;
        }
        context.without_accessibility(|context| self.paint(layouts, bounds, japanese, context));
        let mut node = AccessibilityNode::new(AccessibilityRole::Image, bounds);
        node.label = Some(label.to_owned());
        context.record_accessibility(node);
    }

    /// Paints a docked keyboard tray through the navigation area. Keys occupy
    /// only `bounds`, so pointer contacts that start in the footer remain free.
    pub fn paint_with_footer(
        &self,
        layouts: &[KeyboardLayout],
        bounds: Rect,
        footer: f32,
        japanese: bool,
        context: &mut PaintContext<'_>,
    ) {
        self.paint_labeled(
            layouts,
            bounds,
            KeyboardTray::Docked { footer },
            japanese,
            KeyboardLabels::ENGLISH,
            context,
        );
    }

    /// Paints a floating tray with room for caller-owned controls outside the key area.
    pub fn paint_floating(
        &self,
        layouts: &[KeyboardLayout],
        keys: Rect,
        panel: Rect,
        japanese: bool,
        context: &mut PaintContext<'_>,
    ) {
        self.paint_labeled(
            layouts,
            keys,
            KeyboardTray::Floating { bounds: panel },
            japanese,
            KeyboardLabels::ENGLISH,
            context,
        );
    }

    /// Draws the given placement and names its controls for the selected UI language.
    pub fn paint_labeled(
        &self,
        layouts: &[KeyboardLayout],
        bounds: Rect,
        tray: KeyboardTray,
        japanese: bool,
        labels: KeyboardLabels,
        context: &mut PaintContext<'_>,
    ) {
        let (panel, docked) = match tray {
            KeyboardTray::Docked { footer } => (
                Rect::new(
                    bounds.origin.x,
                    bounds.origin.y,
                    bounds.size.width,
                    bounds.size.height + footer,
                ),
                footer > 0.0,
            ),
            KeyboardTray::Floating { bounds } => (bounds, false),
        };
        let Some(layout) = layouts.get(self.selected) else {
            return;
        };
        let style = context.theme.design_system.software_keyboard(context.theme);
        let label_scale = if layout.kana && bounds.size.width > 0.0 {
            (bounds.size.width / layout.preferred_width(bounds.size.width, context.theme)).min(1.4)
        } else {
            1.0
        };
        let background = Rectangle::new().color(RectangleColor::Custom(style.tray));
        if docked {
            background.paint(panel, context);
        } else {
            background
                .radius(style.floating_radius)
                .shadow(style.floating_shadow)
                .paint(panel, context);
        }
        for (index, (key, rect)) in self
            .keys(layouts, bounds, context.theme)
            .into_iter()
            .enumerate()
        {
            let pressed = self.press.filter(|press| press.index == index);
            let label = match key {
                Key::Text(normal, shifted) => {
                    if self.shifted { shifted } else { normal }.to_string()
                }
                Key::Flick(choices) => {
                    choices[pressed.map_or(0, |press| flick(press, rect))].to_string()
                }
                Key::Shift => if self.shifted { "⬆" } else { "⇧" }.into(),
                Key::Space => if japanese { "変換" } else { "Space" }.into(),
                Key::Return => "↵".into(),
                Key::Erase => "⌫".into(),
                Key::Ime => if japanese { "あ" } else { "A" }.into(),
                Key::Dismiss => String::new(),
                Key::Layout => layout.name.clone(),
            };
            let regular = matches!(key, Key::Text(..) | Key::Flick(..) | Key::Space);
            let latched = matches!(key, Key::Shift) && self.shifted;
            let state = if pressed.is_some() {
                ControlVisualState::Pressed
            } else {
                ControlVisualState::Rest
            };
            let appearance = style.key_appearance(regular, latched, state);
            let radius = if pressed.is_some() || latched {
                style.pressed_radius
            } else {
                style.key_radius
            };
            Rectangle::new()
                .radius(radius)
                .color(RectangleColor::Custom(appearance.background))
                .border(BorderStyle::custom(appearance.border, 1.0))
                .paint(rect, context);
            if matches!(key, Key::Dismiss) {
                Icon::new(SymbolName::ChevronDown)
                    .size(context.theme.typography.body.size * label_scale)
                    .color(appearance.foreground)
                    .paint(rect, context);
            } else {
                let role = match key {
                    Key::Text(..) | Key::Flick(_) => style.key_label,
                    Key::Layout | Key::Space => style.wide_key_label,
                    _ => style.modifier_label,
                };
                let style = context.theme.typography.style(role);
                let line_height = style.line_height * label_scale;
                let text_rect = Rect::new(
                    rect.origin.x,
                    rect.origin.y + (rect.size.height - line_height).max(0.0) * 0.5,
                    rect.size.width,
                    line_height,
                );
                context
                    .display_list
                    .push(crate::draw_command::DrawCommand::PushClip { rect });
                Text::styled(&label, role)
                    .color(appearance.foreground)
                    .font_size(style.size * label_scale)
                    .line_height(line_height)
                    .alignment(TextAlignment::Center)
                    .paint(text_rect, context);
                context
                    .display_list
                    .push(crate::draw_command::DrawCommand::PopClip);
            }
            let mut node = AccessibilityNode::new(AccessibilityRole::Button, rect);
            node.label = Some(match key {
                Key::Text(..) | Key::Flick(..) => label,
                Key::Shift => labels.shift.into(),
                Key::Space if japanese => labels.convert.into(),
                Key::Space => labels.space.into(),
                Key::Return => labels.enter.into(),
                Key::Erase => labels.backspace.into(),
                Key::Ime => {
                    node.value = Some(
                        if japanese {
                            labels.japanese_input
                        } else {
                            labels.latin_input
                        }
                        .into(),
                    );
                    labels.switch_input.into()
                }
                Key::Dismiss => labels.hide.into(),
                Key::Layout => {
                    node.value = Some(label);
                    labels.switch_layout.into()
                }
            });
            node.selected = latched;
            context.record_accessibility(node);
        }
    }

    /// Returns whether this contact belongs to the keyboard and its action,
    /// if the primary pointer or touch has just released a key.
    pub fn handle(
        &mut self,
        layouts: &[KeyboardLayout],
        bounds: Rect,
        event: &ViewEvent,
        theme: &Theme,
    ) -> (bool, Option<KeyboardAction>) {
        let (id, phase, point) = match *event {
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } => (u64::MAX, TouchPhase::Started, position),
            ViewEvent::PointerMoved { position } => (u64::MAX, TouchPhase::Moved, position),
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } => (u64::MAX, TouchPhase::Ended, position),
            ViewEvent::Touch {
                id,
                phase,
                position,
            } => (id, phase, position),
            ViewEvent::PointerLeft | ViewEvent::FocusChanged { focused: false } => {
                return (self.press.take().is_some(), None);
            }
            _ => return (false, None),
        };
        if phase == TouchPhase::Started {
            if !bounds.contains(point) {
                return (false, None);
            }
            if self.press.is_none() {
                self.press = self
                    .keys(layouts, bounds, theme)
                    .iter()
                    .position(|(_, rect)| rect.contains(point))
                    .map(|index| Press {
                        id,
                        index,
                        origin: point,
                        point,
                    });
            }
            return (true, None);
        }
        let Some(press) = self.press.as_mut().filter(|press| press.id == id) else {
            return (bounds.contains(point), None);
        };
        press.point = point;
        if phase == TouchPhase::Moved {
            return (true, None);
        }
        let press = self.press.take().unwrap();
        if phase == TouchPhase::Cancelled {
            return (true, None);
        }
        let keys = self.keys(layouts, bounds, theme);
        let Some(&(key, rect)) = keys.get(press.index) else {
            return (true, None);
        };
        let action = match key {
            Key::Flick(choices) => Some(KeyboardAction::Key(choices[flick(press, rect)])),
            _ if !rect.contains(point) => None,
            Key::Shift => {
                self.shifted = !self.shifted;
                None
            }
            Key::Layout => {
                self.selected = (self.selected + 1) % layouts.len();
                self.shifted = false;
                None
            }
            Key::Ime => Some(KeyboardAction::ToggleIme),
            Key::Dismiss => Some(KeyboardAction::Dismiss),
            Key::Erase => Some(KeyboardAction::Key('\u{8}')),
            Key::Space => Some(KeyboardAction::Key(' ')),
            Key::Return => Some(KeyboardAction::Key('\n')),
            Key::Text(normal, shifted) => {
                Some(KeyboardAction::Key(if std::mem::take(&mut self.shifted) {
                    shifted
                } else {
                    normal
                }))
            }
        };
        (true, action)
    }
}

fn flick(press: Press, key: Rect) -> usize {
    let dx = press.point.x - press.origin.x;
    let dy = press.point.y - press.origin.y;
    let slop = (key.size.height * 0.23).max(8.0);
    if dx.hypot(dy) < slop {
        0
    } else if dx.abs() > dy.abs() {
        if dx < 0.0 { 1 } else { 3 }
    } else if dy < 0.0 {
        2
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::{DisplayList, DrawCommand};
    use crate::typography::TextMeasurer;

    const BOUNDS: Rect = Rect::new(12.0, 12.0, 408.0, 206.0);

    fn layouts() -> Vec<KeyboardLayout> {
        parse_layouts("[US]\nq w @erase\n@shift @space @return\n").unwrap()
    }

    fn draw(
        keyboard: &SoftwareKeyboard,
        layouts: &[KeyboardLayout],
        theme: &Theme,
    ) -> (DisplayList, Vec<AccessibilityNode>) {
        let mut list = DisplayList::new();
        let mut text = TextMeasurer::new();
        let mut nodes = Vec::new();
        keyboard.paint(
            layouts,
            BOUNDS,
            false,
            &mut PaintContext::new(&mut list, theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        (list, nodes)
    }

    fn key_face(list: &DisplayList, key: Rect) -> (f32, Color) {
        list.commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } if *rect == key => Some((*radius, *color)),
                _ => None,
            })
            .expect("the key must have a native rounded face")
    }

    #[test]
    fn configured_button_boundaries_are_visible_on_resting_keyboard_keys() {
        let keyboard = SoftwareKeyboard::default();
        let layouts = layouts();
        for mut theme in [
            Theme::MATERIAL_LIGHT,
            Theme::MATERIAL_DARK,
            Theme::LIGHT,
            Theme::DARK,
        ] {
            let (plain, _) = draw(&keyboard, &layouts, &theme);
            let tray = key_face(&plain, BOUNDS).1;
            theme.show_button_boundaries = true;
            let (outlined, _) = draw(&keyboard, &layouts, &theme);
            for (_, bounds) in keyboard.keys(&layouts, BOUNDS, &theme) {
                let face = key_face(&plain, bounds).1;
                assert_eq!(key_face(&outlined, bounds).1, face);
                assert!(!plain.commands().iter().any(|command| matches!(
                    command, DrawCommand::StrokeInsideRoundedRect { rect, .. } if *rect == bounds
                )));
                assert!(
                    outlined.commands().iter().any(|command| matches!(
                        command, DrawCommand::StrokeInsideRoundedRect { rect, color, width, .. }
                            if *rect == bounds && *width == 1.0
                                && color.contrast_ratio(face) >= 3.0
                                && color.contrast_ratio(tray) >= 3.0
                    )),
                    "requested keyboard key outline is missing or has insufficient contrast"
                );
            }
        }
    }

    #[test]
    fn material_press_changes_shape_without_changing_touch_hit_regions() {
        let layouts = layouts();
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let mut keyboard = SoftwareKeyboard::default();
            let keys = keyboard.keys(&layouts, BOUNDS, &theme);
            let q = keys[0].1;
            let shift = keys[3].1;
            let center = |r: Rect| {
                Point::new(
                    r.origin.x + r.size.width * 0.5,
                    r.origin.y + r.size.height * 0.5,
                )
            };
            let (base, _) = draw(&keyboard, &layouts, &theme);
            assert_eq!(
                keyboard.handle(
                    &layouts,
                    BOUNDS,
                    &ViewEvent::Touch {
                        id: 0,
                        phase: TouchPhase::Started,
                        position: center(q),
                    },
                    &theme
                ),
                (true, None)
            );
            let (pressed, _) = draw(&keyboard, &layouts, &theme);
            assert!(key_face(&pressed, q).0 < key_face(&base, q).0);
            assert_ne!(key_face(&pressed, q).1, key_face(&base, q).1);
            assert_eq!(
                keyboard.handle(
                    &layouts,
                    BOUNDS,
                    &ViewEvent::Touch {
                        id: 0,
                        phase: TouchPhase::Ended,
                        position: center(q),
                    },
                    &theme
                ),
                (true, Some(KeyboardAction::Key('q')))
            );
            assert_eq!(
                key_face(&draw(&keyboard, &layouts, &theme).0, q),
                key_face(&base, q)
            );

            keyboard.handle(
                &layouts,
                BOUNDS,
                &ViewEvent::PointerPressed {
                    position: center(shift),
                    button: PointerButton::Primary,
                },
                &theme,
            );
            assert_eq!(
                keyboard.handle(
                    &layouts,
                    BOUNDS,
                    &ViewEvent::PointerReleased {
                        position: center(shift),
                        button: PointerButton::Primary,
                    },
                    &theme
                ),
                (true, None)
            );
            let (latched, nodes) = draw(&keyboard, &layouts, &theme);
            assert_ne!(key_face(&latched, shift).1, key_face(&base, shift).1);
            assert!(
                nodes
                    .iter()
                    .any(|node| node.role == AccessibilityRole::Button
                        && node.bounds == shift
                        && node.selected)
            );
            assert_eq!(keyboard.keys(&layouts, BOUNDS, &theme).len(), keys.len());
        }
    }

    #[test]
    fn the_default_labels_name_actions_instead_of_their_glyphs() {
        let keyboard = SoftwareKeyboard::default();
        let layouts =
            parse_layouts("[US]\nq @erase @shift @space @return @ime @layout @hide\n").unwrap();
        let (_, mut nodes) = draw(&keyboard, &layouts, &Theme::MATERIAL_LIGHT);
        nodes.retain(|node| node.role == AccessibilityRole::Button);
        let names: Vec<_> = nodes
            .iter()
            .map(|node| node.label.as_deref().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "q",
                "Backspace",
                "Shift",
                "Space",
                "Enter",
                "Switch input mode",
                "Switch keyboard layout",
                "Hide keyboard"
            ]
        );
        assert_eq!(nodes[5].value.as_deref(), Some("Latin input"));
        assert_eq!(nodes[6].value.as_deref(), Some("US"));
    }

    #[test]
    fn interface_labels_are_independent_of_latin_and_japanese_input() {
        let labels = KeyboardLabels {
            shift: "シフト",
            space: "スペース",
            convert: "変換",
            enter: "エンター",
            backspace: "バックスペース",
            switch_input: "入力モードを切り替え",
            switch_layout: "キーボード配列を切り替え",
            hide: "キーボードを隠す",
            latin_input: "英数字入力",
            japanese_input: "日本語入力",
        };
        let keyboard = SoftwareKeyboard::default();
        let layouts = parse_layouts("[US]\nq @space @ime @layout @hide\n").unwrap();
        for theme in [
            Theme::MATERIAL_LIGHT,
            Theme::MATERIAL_DARK,
            Theme::LIGHT,
            Theme::DARK,
        ] {
            for (japanese, space, input) in [
                (false, "スペース", "英数字入力"),
                (true, "変換", "日本語入力"),
            ] {
                let mut text = TextMeasurer::new();
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                keyboard.paint_labeled(
                    &layouts,
                    BOUNDS,
                    KeyboardTray::Docked { footer: 20.0 },
                    japanese,
                    labels,
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                nodes.retain(|node| node.role == AccessibilityRole::Button);
                let names: Vec<_> = nodes
                    .iter()
                    .map(|node| node.label.as_deref().unwrap())
                    .collect();
                assert_eq!(
                    names,
                    [
                        "q",
                        space,
                        "入力モードを切り替え",
                        "キーボード配列を切り替え",
                        "キーボードを隠す"
                    ]
                );
                assert_eq!(nodes[2].value.as_deref(), Some(input));
                assert_eq!(nodes[3].value.as_deref(), Some("US"));
            }
        }
    }

    #[test]
    fn both_design_providers_keep_key_labels_readable() {
        for mut theme in [
            Theme::MATERIAL_LIGHT,
            Theme::MATERIAL_DARK,
            Theme::LIGHT,
            Theme::DARK,
        ] {
            theme.show_button_boundaries = true;
            let tokens = theme.design_system.software_keyboard(&theme);
            for (regular, latched) in [(true, false), (false, false), (false, true)] {
                for state in [ControlVisualState::Rest, ControlVisualState::Pressed] {
                    let key = tokens.key_appearance(regular, latched, state);
                    assert!(key.foreground.contrast_ratio(key.background) >= 4.5);
                    assert!(key.border.contrast_ratio(key.background) >= 3.0);
                    assert!(key.border.contrast_ratio(tokens.tray) >= 3.0);
                }
            }
        }
    }
}

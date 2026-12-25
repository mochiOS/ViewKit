mod reorder;

use crate::accessibility::{AccessibilityIdentity, AccessibilityNode, AccessibilityRole};
use crate::animation::Animation;
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Point, Rect, Size};
use crate::layout::{IntoStackChild, StackAlignment, StackGap, ViewExt};
use crate::platform::{Key, PointerButton};
use crate::state::Binding;
use crate::theme::{Color, ControlSize, CornerRadius, NavigationTabTokens, ShadowStyle, Theme};
use crate::typography::{TextRole, Typography};
use crate::view::{Constraints, MeasureContext, PaintContext, View};
use std::time::{Duration, Instant};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use super::omochi_shape::{MagneticSelectionMotion, OmochiPreset, OmochiShape};
use super::{
    Button, ButtonInteractionState, ButtonStyle, HStack, Icon, Padding, Rectangle, RectangleColor,
    Spacer, SymbolName, Text, ZStackAlignment,
};

struct TabItem {
    value: usize,
    label: String,
    symbol: Option<SymbolName>,
    leading: Option<Rc<dyn View>>,
    modified: bool,
    enabled: bool,
    interaction: ButtonInteractionState,
    close: Option<Rc<RefCell<Box<dyn FnMut()>>>>,
    close_interaction: ButtonInteractionState,
    close_label: Option<String>,
}

const INDICATOR_DEFORMATION_ALLOWANCE: f32 = 34.0;

#[derive(Clone)]
pub struct TabsInteractionState {
    identity: AccessibilityIdentity,
    indicator_shape: OmochiShape,
    selection_motion: MagneticSelectionMotion,
    items: Rc<RefCell<BTreeMap<usize, (ButtonInteractionState, ButtonInteractionState)>>>,
    activation_origin: Rc<std::cell::Cell<Option<Point>>>,
    document_order: Rc<RefCell<Vec<usize>>>,
    document_drag: Rc<std::cell::Cell<Option<reorder::DocumentDrag>>>,
}

impl TabsInteractionState {
    /// Requests keyboard focus for a tab already registered in this strip.
    /// The dispatcher resolves the target in the next layout and focus scope.
    pub fn request_item_focus(&self, value: usize, context: &mut EventContext<'_>) -> bool {
        let Some((tab, _)) = self.items.borrow().get(&value).cloned() else {
            return false;
        };
        context.request_keyboard_focus_after_layout(tab.identity());
        true
    }

    /// Visual index of the focused document tab or its close button.
    pub fn focused_document_index(&self) -> Option<usize> {
        let items = self.items.borrow();
        self.document_order.borrow().iter().position(|value| {
            items.get(value).is_some_and(|(tab, close)| tab.is_focused() || close.is_focused())
        })
    }

    /// Current visual document order, using stable item values rather than indices.
    /// Values are reconciled when the rebuilt tab strip is painted.
    pub fn ordered_values(&self) -> Vec<usize> {
        self.document_order.borrow().clone()
    }

    pub fn new() -> Self {
        Self {
            identity: AccessibilityIdentity::default(),
            indicator_shape: OmochiShape::displacement(OmochiPreset::SelectionIndicator),
            selection_motion: MagneticSelectionMotion::default(),
            items: Rc::new(RefCell::new(BTreeMap::new())),
            activation_origin: Rc::new(std::cell::Cell::new(None)),
            document_order: Rc::new(RefCell::new(Vec::new())),
            document_drag: Rc::new(std::cell::Cell::new(None)),
        }
    }
}

impl Default for TabsInteractionState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Tabs {
    selection: Binding<usize>,
    items: Vec<TabItem>,
    enabled: bool,
    accessibility_label: Option<String>,
    interaction_state: TabsInteractionState,
    item_width: Option<f32>,
    document_style: bool,
    compact_style: bool,
    size: Option<ControlSize>,
    hover_close: bool,
    selected_content: Option<Rc<dyn View>>,
    on_selected_activate: Option<Rc<RefCell<Box<dyn FnMut()>>>>,
}

impl Tabs {
    pub fn new(selection: Binding<usize>) -> Self {
        Self::with_interaction(selection, TabsInteractionState::new())
    }

    pub fn with_interaction(
        selection: Binding<usize>,
        interaction_state: TabsInteractionState,
    ) -> Self {
        Self {
            selection,
            items: Vec::new(),
            enabled: true,
            accessibility_label: None,
            interaction_state,
            item_width: None,
            document_style: false,
            compact_style: false,
            size: None,
            hover_close: false,
            selected_content: None,
            on_selected_activate: None,
        }
    }

    /// Uses standard control density. Omit this to retain the theme's tab height.
    /// Geometry, input and the animated selection surface use the same height.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Reveals close controls on hover or keyboard focus. Modified documents
    /// keep a dot in the reserved slot; entering that slot reveals Close.
    pub fn close_on_hover(mut self, enabled: bool) -> Self {
        self.hover_close = enabled;
        self
    }

    /// Adds an installed VK Symbol to an existing tab without changing its ID.
    pub fn item_symbol(mut self, value: usize, symbol: SymbolName) -> Self {
        if let Some(item) = self.items.iter_mut().find(|item| item.value == value) {
            item.symbol = Some(symbol);
            item.leading = None;
        }
        self
    }

    /// Places decorative artwork in the standard icon slot of an existing tab.
    /// The tab retains ownership of layout, selection, dragging and input; the
    /// leading view is painted only and cannot intercept tab or close gestures.
    /// Setting a symbol afterwards replaces the custom artwork, and vice versa.
    pub fn item_leading_view(mut self, value: usize, view: impl View + 'static) -> Self {
        if let Some(item) = self.items.iter_mut().find(|item| item.value == value) {
            item.leading = Some(Rc::new(view));
            item.symbol = None;
        }
        self
    }

    /// Indicates unsaved content independently of the accessible file name.
    pub fn item_modified(mut self, value: usize, modified: bool) -> Self {
        if let Some(item) = self.items.iter_mut().find(|item| item.value == value) {
            item.modified = modified;
        }
        self
    }

    fn navigation_tokens(&self, theme: &Theme) -> Option<NavigationTabTokens> {
        if self.document_style {
            return None;
        }
        theme.design_system.navigation_tabs(theme)
    }

    fn height(&self, theme: &Theme) -> f32 {
        match self.size {
            Some(ControlSize::Touch) => theme.controls.touch_height,
            Some(ControlSize::Small) => theme.controls.small_height,
            Some(ControlSize::Medium) => theme.controls.height,
            Some(ControlSize::Large) => theme.controls.large_height,
            None => self.navigation_tokens(theme).map_or(theme.tabs.height, |tabs| tabs.height),
        }
    }

    fn label_height(typography: &Typography, font_scale: f32) -> f32 {
        let label = typography.style(TextRole::Label);
        let font_size = super::text::resolved_font_size(label.size) * font_scale;
        super::text::resolved_line_height(font_size, label.line_height * font_scale).ceil()
    }

    fn preferred_strip_height(&self, theme: &Theme, label_height: f32) -> f32 {
        (self.height(theme) - self.tongue(theme))
            .max(label_height + 2.0 * theme.tabs.vertical_padding)
    }

    fn leading_size(&self, item: &TabItem, theme: &Theme) -> f32 {
        if item.leading.is_some() {
            theme
                .layout
                .list_leading_size
                .min((self.height(theme) - theme.spacing.small).max(0.0))
        } else {
            theme.layout.compact_icon_size
        }
    }

    fn show_close(&self, item: &TabItem) -> bool {
        !self.hover_close
            || (self.compact_style && self.selection.get() == item.value)
            || item.interaction.is_hovered()
            || item.interaction.is_focused()
            || item.close_interaction.is_hovered()
            || item.close_interaction.is_focused()
    }

    /// タブ1枚の幅を指定します。不正な値は標準幅へ戻します。
    pub fn item_width(mut self, width: f32) -> Self {
        self.item_width = (width.is_finite() && width > 0.0).then_some(width);
        self
    }
    /// 文書向けのタブ表示に切り替えます。ドラッグは選択の移動ではなく並べ替えです。
    /// 順序は共有InteractionStateに保持します。valueには安定した文書IDを指定してください。
    /// compact_styleと埋め込み入力欄の既存の選択操作は変更しません。
    pub fn document_style(mut self) -> Self {
        self.document_style = true;
        self.compact_style = false;
        self.restore_document_order();
        self
    }
    /// Uses a standalone segmented surface with shared continuous corners on
    /// every edge, without a document tongue or enclosing group background.
    pub fn compact_style(mut self) -> Self {
        self.document_style = true;
        self.compact_style = true;
        self
    }
    /// Replaces the selected tab's label with an embedded control, such as an
    /// address field. The shared tab surface and close button are retained.
    /// Disabled tabs display their ordinary label instead of interactive content.
    pub fn selected_content(mut self, content: impl View + 'static) -> Self {
        self.selected_content = Some(Rc::new(content));
        self
    }
    /// Invokes a callback when the already-selected tab is clicked without a
    /// drag, or activated with Enter/Space. Close buttons remain independent.
    pub fn on_selected_activate(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_selected_activate = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }
    fn embedded(&self, item: &TabItem) -> Option<SelectedTabContent> {
        if !self.enabled || !item.enabled || self.selection.get() != item.value {
            return None;
        }
        Some(SelectedTabContent {
            content: self.selected_content.clone()?,
            label: item.label.clone(),
            has_close: item.close.is_some(),
        })
    }
    fn tongue(&self, theme: &Theme) -> f32 {
        if self.document_style {
            0.0
        } else {
            theme.tabs.tongue_depth
        }
    }
    fn inset(&self, theme: &Theme) -> f32 {
        if self.document_style {
            0.0
        } else {
            theme.tabs.indicator_inset
        }
    }
    fn width(&self, theme: &Theme) -> f32 {
        self.item_width.unwrap_or(theme.layout.tab_width)
    }
    /// 標準の閉じるボタン付きタブを追加します。閉じる操作は選択を変更しません。
    pub fn closable_item(
        self,
        value: usize,
        label: impl Into<String>,
        on_close: impl FnMut() + 'static,
    ) -> Self {
        let label = label.into();
        let close_label = format!("Close {label}");
        self.closable_item_with_accessibility_label(value, label, close_label, on_close)
    }

    /// Adds a closable tab with an application-supplied name for its close action.
    pub fn closable_item_with_accessibility_label(
        mut self,
        value: usize,
        label: impl Into<String>,
        close_label: impl Into<String>,
        on_close: impl FnMut() + 'static,
    ) -> Self {
        self = self.item(value, label);
        let item = self.items.iter_mut().find(|item| item.value == value).unwrap();
        item.close = Some(Rc::new(RefCell::new(Box::new(on_close))));
        item.close_label = Some(close_label.into());
        self
    }
    pub fn item(mut self, value: usize, label: impl Into<String>) -> Self {
        let (interaction, close_interaction) = self
            .interaction_state
            .items
            .borrow_mut()
            .entry(value)
            .or_default()
            .clone();
        self.items.push(TabItem {
            value,
            label: label.into(),
            symbol: None,
            leading: None,
            modified: false,
            enabled: true,
            interaction,
            close_interaction,
            close_label: None,
            close: None,
        });
        self.restore_document_order();
        self
    }

    pub fn disabled_item(mut self, value: usize, label: impl Into<String>) -> Self {
        let (interaction, close_interaction) = self
            .interaction_state
            .items
            .borrow_mut()
            .entry(value)
            .or_default()
            .clone();
        self.items.push(TabItem {
            value,
            label: label.into(),
            symbol: None,
            leading: None,
            modified: false,
            enabled: false,
            interaction,
            close_interaction,
            close_label: None,
            close: None,
        });
        self.restore_document_order();
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    fn item_button(
        &self,
        item: &TabItem,
        theme: &Theme,
        strip_height: f32,
        label_height: f32,
    ) -> Button {
        let selected = self.selection.get() == item.value;
        let enabled = self.enabled && item.enabled;

        let navigation = self.navigation_tokens(theme);
        let foreground = if let Some(tokens) = navigation {
            if !enabled {
                tokens.disabled
            } else if selected {
                tokens.selected
            } else {
                tokens.unselected
            }
        } else if !enabled {
            theme.tabs.disabled_foreground
        } else if selected {
            theme.tabs.selected_foreground
        } else {
            theme.tabs.foreground
        };

        let background = theme.tabs.background;

        let button = Button::with_interaction(item.interaction.clone())
            .content_padding(false)
            .style(ButtonStyle::Custom {
                background,
                hovered_background: if navigation.is_some() || selected {
                    theme.tabs.background
                } else {
                    theme.tabs.hovered_background
                },
                border: Color::TRANSPARENT,
                hovered_border: Color::TRANSPARENT,
                foreground,
            })
            .radius(theme.tabs.radius)
            .shadow(ShadowStyle::None)
            .focus_ring(false)
            .alignment(ZStackAlignment::Center)
            .enabled(enabled)
            .accessibility_role(AccessibilityRole::Tab)
            .accessibility_label(if item.modified {
                format!("{}, modified", item.label)
            } else {
                item.label.clone()
            })
            .accessibility_selected(selected);
        let leading_size = self.leading_size(item, theme);
        let content_height = leading_size.max(label_height).min(strip_height);
        let text = self.item_label(item, selected && navigation.is_none(), foreground);
        let mut label = HStack::new()
            .gap(StackGap::Small)
            .alignment(StackAlignment::Center);
        if let Some(leading) = &item.leading {
            label = label.child(
                leading
                    .clone()
                    .frame(leading_size, leading_size)
                    .flex_shrink(0.0),
            );
        } else if let Some(symbol) = item.symbol {
            label = label.child(
                Icon::new(symbol)
                    .size(theme.layout.compact_icon_size)
                    .color(foreground),
            );
        }
        let label = label.child(text.layout().flex_grow(1.0).flex_shrink(1.0));
        if item.close.is_some() {
            // Keep compact titles centered even when the close affordance appears.
            let start = if self.compact_style {
                (theme.controls.small_height + theme.spacing.small)
                    .min(self.width(theme) * 0.2)
            } else {
                theme.spacing.small
            };
            button.content(
                HStack::new()
                    .alignment(StackAlignment::Center)
                    .gap(StackGap::None)
                    .child(
                        Padding::only(0.0, theme.spacing.small, 0.0, start)
                            .content(label)
                            .layout()
                            .height(content_height)
                            .flex_grow(1.0)
                            .flex_shrink(1.0),
                    )
                    .child(
                        super::Spacer::new()
                            .into_stack_child()
                            .width(theme.controls.small_height + theme.spacing.small)
                            .height(1.0)
                            .flex_grow(0.0)
                            .flex_shrink(0.0),
                    )
                    .frame(self.width(theme), content_height),
            )
        } else {
            button.content(label.height(content_height))
        }
    }

    fn close_bounds(&self, index: usize, b: Rect, theme: &Theme) -> Rect {
        let width = self.width(theme);
        let inset = theme.spacing.small.min(width * 0.5);
        let size = theme
            .controls
            .small_height
            .min((width - inset * 2.0).max(0.0))
            .min(b.size.height);
        Rect::new(
            b.origin.x + (index + 1) as f32 * width - inset - size,
            b.origin.y + (b.size.height - size) * 0.5,
            size,
            size,
        )
    }
    fn close_button(&self, item: &TabItem) -> Button {
        let close = item.close.clone();
        let theme = Theme::current();
        let mut size = theme.layout.compact_icon_size;
        if self.compact_style {
            size -= theme.spacing.extra_small;
        }
        Button::with_interaction(item.close_interaction.clone())
            .content_padding(false)
            .style(ButtonStyle::Ghost)
            .enabled(self.enabled && item.enabled)
            .accessibility_label(item.close_label.as_deref().unwrap_or("Close"))
            .content(Icon::new(SymbolName::X).size(size))
            .on_click(move || {
                if let Some(close) = &close {
                    (close.borrow_mut())();
                }
            })
    }
    fn item_label(&self, item: &TabItem, emphasized: bool, foreground: Color) -> Text {
        Text::label(item.label.clone())
            .accessibility_hidden(true)
            .weight(if emphasized { 600 } else { 500 })
            .alignment(if item.symbol.is_some() || item.leading.is_some() {
                crate::typography::TextAlignment::Start
            } else {
                crate::typography::TextAlignment::Center
            })
            .color(foreground)
            .single_line(true)
    }

    fn stack(&self, theme: &Theme, strip_height: f32, label_height: f32) -> HStack {
        HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::None)
            .children(self.items.iter().map(|item| {
                if let Some(content) = self.embedded(item) {
                    // The embedded control owns focus; the replaced label button
                    // must not retain a focus ring or intercept editing keys.
                    item.interaction.reset();
                    content.frame(self.width(theme), strip_height)
                } else {
                    self.item_button(item, theme, strip_height, label_height)
                        .frame(self.width(theme), strip_height)
                }
            }))
    }

    fn selected_index(&self, value: usize) -> Option<usize> {
        self.items.iter().position(|item| item.value == value)
    }

    fn tab_centers(&self, bounds: Rect, theme: &Theme) -> Vec<f32> {
        self.items
            .iter()
            .enumerate()
            .map(|(index, _)| bounds.origin.x + self.width(theme) * (index as f32 + 0.5))
            .collect()
    }

    fn indicator_points(&self, theme: &Theme, strip_height: f32) -> Vec<Point> {
        let half_width = (self.width(theme) - self.inset(theme) * 2.0) / 2.0;
        let half_height = (strip_height - self.inset(theme)).max(0.0) / 2.0;
        let radius = theme
            .tabs
            .radius
            .resolve(&theme.radius, half_width * 2.0, half_height * 2.0);
        let left = -half_width;
        let right = half_width;
        let top = -half_height;
        let bottom = half_height;
        if self.compact_style {
            let shape = crate::continuous_corner::shape(
                Rect::new(left, top, half_width * 2.0, half_height * 2.0),
                [radius; 4],
            );
            let mut points = Vec::new();
            shape.for_each_point(
                crate::continuous_corner::polygon_segments(shape.max_radius()),
                |(x, y)| points.push(Point::new(x, y)),
            );
            return points;
        }
        let shape = crate::continuous_corner::shape(
            Rect::new(left, top, half_width * 2.0, half_height * 2.0),
            [radius, radius, 0.0, 0.0],
        );
        let segments = crate::continuous_corner::polygon_segments(shape.max_radius());
        let mut points = vec![Point::new(left, bottom), Point::new(left, top + radius)];
        // Keep the tab tongue, but use the same top corners as fill, clip,
        // border and input geometry throughout ViewKit.
        for index in 1..=segments {
            let (x, y) =
                shape.corner_point(3, crate::continuous_corner::sample(index * 1024 / segments));
            points.push(Point::new(x, y));
        }
        for index in 0..=segments {
            let (x, y) =
                shape.corner_point(0, crate::continuous_corner::sample(index * 1024 / segments));
            points.push(Point::new(x, y));
        }
        if self.document_style {
            points.extend([Point::new(right, bottom), Point::new(left, bottom)]);
            return points;
        }
        let tongue_half = theme.tabs.tongue_width / 2.0;
        points.extend([
            Point::new(right, bottom),
            Point::new(tongue_half, bottom),
            Point::new(tongue_half, bottom + theme.tabs.tongue_depth),
            Point::new(-tongue_half, bottom + theme.tabs.tongue_depth),
            Point::new(-tongue_half, bottom),
        ]);
        points
    }

    fn indicator_clip_bounds(bounds: Rect) -> Rect {
        Rect::new(
            bounds.origin.x,
            bounds.origin.y - INDICATOR_DEFORMATION_ALLOWANCE,
            bounds.size.width,
            bounds.size.height + INDICATOR_DEFORMATION_ALLOWANCE * 2.0,
        )
    }

    fn keyboard_target(&self, event: &ViewEvent) -> Option<usize> {
        if !self.enabled || self.items.is_empty() {
            return None;
        }
        let current = self
            .items
            .iter()
            .position(|item| item.interaction.is_focused())?;
        let ViewEvent::KeyPressed { key, modifiers } = event else {
            return None;
        };
        if modifiers.bits() != 0 {
            return None;
        }
        let direction = match key {
            Key::ArrowRight => 1,
            Key::ArrowLeft => -1,
            Key::Home => return self.items.iter().position(|item| item.enabled),
            Key::End => return self.items.iter().rposition(|item| item.enabled),
            _ => return None,
        };
        let mut index = current;
        for _ in 0..self.items.len() {
            index = if direction > 0 {
                (index + 1) % self.items.len()
            } else {
                (index + self.items.len() - 1) % self.items.len()
            };
            if self.items[index].enabled {
                return Some(index);
            }
        }
        None
    }
    fn navigation_indicator(
        &self,
        index: usize,
        strip: Rect,
        tokens: NavigationTabTokens,
        context: &mut PaintContext<'_>,
    ) -> Rect {
        let item = &self.items[index];
        let tab_width = self.width(context.theme);
        let center = strip.origin.x + tab_width * (index as f32 + 0.5);
        let label = self.item_label(item, false, tokens.selected).measure(
            Constraints::loose(Size::new(tab_width, strip.size.height)),
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            },
        );
        let leading = if item.symbol.is_some() || item.leading.is_some() {
            self.leading_size(item, context.theme) + context.theme.spacing.small
        } else {
            0.0
        };
        let reserve_close = if item.close.is_some() {
            context.theme.controls.small_height + context.theme.spacing.small
        } else {
            0.0
        };
        let width = (label.width + leading).max(tokens.minimum_indicator_width)
            .min((tab_width - reserve_close).max(0.0));
        let height = tokens.indicator_height.min(strip.size.height);
        Rect::new(center - width / 2.0, strip.origin.y + strip.size.height - height, width, height)
    }

    fn paint_navigation_indicator(
        &self, strip: Rect, tokens: NavigationTabTokens, context: &mut PaintContext<'_>,
    ) {
        let Some(index) = self.selected_index(self.selection.get()) else {
            return;
        };
        let mut rect = self.navigation_indicator(index, strip, tokens, context);
        let motion = context.theme.motion.selection;
        if self.enabled && !motion.duration.is_zero()
            && let Some(change) = self.selection.transition()
            && let Some(previous) = self.selected_index(change.from)
        {
            let sample = Animation::new(change.started_at, motion.duration)
                .easing(motion.easing)
                .sample(Instant::now());
            if let Some(next) = sample.next_redraw_at {
                let from = self.navigation_indicator(previous, strip, tokens, context);
                let progress = sample.progress.clamp(0.0, 1.0);
                rect.origin.x = from.origin.x + (rect.origin.x - from.origin.x) * progress;
                rect.size.width = from.size.width + (rect.size.width - from.size.width) * progress;
                context.request_redraw_in_at(strip, next);
            }
        }
        context.display_list.push(DrawCommand::PushClip { rect: strip });
        let item_enabled = self.enabled && self.items[index].enabled;
        context.display_list.push(DrawCommand::FillRoundedRect {
            rect,
            radius: tokens.indicator_radius,
            color: if item_enabled { tokens.selected } else { tokens.disabled },
        });
        context.display_list.push(DrawCommand::PopClip);
    }

}

impl View for Tabs {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(Size::new(
            self.width(context.theme) * self.items.len() as f32,
            self.preferred_strip_height(
                context.theme,
                Self::label_height(context.typography, context.text_measurer.font_scale()),
            ) + self.tongue(context.theme),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::TabList, bounds);
        node.identity = Some(self.interaction_state.identity);
        node.label = self.accessibility_label.clone();
        node.enabled = self.enabled;
        context.record_accessibility(node);
        if !self.enabled && self.interaction_state.indicator_shape.is_animating() {
            self.interaction_state.indicator_shape.reset();
        }
        let label_height = Self::label_height(context.typography, context.text_measurer.font_scale());
        let strip_height = self.preferred_strip_height(context.theme, label_height)
            .min(bounds.size.height)
            .max(0.0);
        // An embedded field replaces its label and clears the old label's focus.
        let stack = self.stack(context.theme, strip_height, label_height);
        let strip_bounds = Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            (self.width(context.theme) * self.items.len() as f32).min(bounds.size.width),
            strip_height,
        );
        let navigation = self.navigation_tokens(context.theme);
        if let Some(tokens) = navigation {
            let background = Rect::new(
                bounds.origin.x, bounds.origin.y, bounds.size.width, strip_height,
            );
            context.display_list.push(DrawCommand::FillRect {
                rect: background,
                color: tokens.surface,
            });
            let divider_height = context.theme.divider.thickness.min(strip_height);
            context.display_list.push(DrawCommand::FillRect {
                rect: Rect::new(
                    background.origin.x, background.origin.y + strip_height - divider_height,
                    background.size.width, divider_height,
                ),
                color: tokens.divider,
            });
            let tab_width = self.width(context.theme);
            let press = self.interaction_state.selection_motion.drag_position();
            for (index, item) in self.items.iter().enumerate().filter(|(_, item)| self.enabled && item.enabled) {
                let left = strip_bounds.origin.x + index as f32 * tab_width;
                let width = tab_width.min((strip_bounds.origin.x + strip_bounds.size.width - left).max(0.0));
                let opacity = if press.is_some_and(|x| x >= left && x < left + width) {
                    tokens.press_opacity
                } else if press.is_none() && item.interaction.is_hovered() {
                    tokens.hover_opacity
                } else {
                    continue;
                };
                let ink = if self.selection.get() == item.value { tokens.selected } else { tokens.unselected };
                context.display_list.push(DrawCommand::FillRect {
                    rect: Rect::new(left, strip_bounds.origin.y, width, strip_height),
                    color: ink.with_alpha(opacity),
                });
            }
        } else if self.compact_style {
            let selected = self.selection.get();
            let width = self.width(context.theme);
            let height = strip_height.min(context.theme.layout.compact_icon_size);
            for (index, pair) in self.items.windows(2).enumerate() {
                let x = strip_bounds.origin.x + (index + 1) as f32 * width;
                if x >= strip_bounds.origin.x + strip_bounds.size.width {
                    break;
                }
                if pair.iter().any(|item| item.value == selected || item.interaction.is_hovered()) {
                    continue;
                }
                context.display_list.push(DrawCommand::FillRect {
                    rect: Rect::new(x, strip_bounds.origin.y + (strip_height - height) / 2.0, 1.0, height),
                    color: context.theme.colors.border,
                });
            }
        } else if !self.document_style {
            Rectangle::new()
                .color(RectangleColor::Custom(context.theme.tabs.strip_background))
                .radius(CornerRadius::Custom(14.0))
                .paint(strip_bounds, context);
            context.display_list.push(DrawCommand::FillRect {
                rect: Rect::new(
                    strip_bounds.origin.x,
                    strip_bounds.origin.y + strip_height / 2.0,
                    strip_bounds.size.width,
                    strip_height / 2.0,
                ),
                color: context.theme.tabs.strip_background,
            });
            context.display_list.push(DrawCommand::FillRect {
                rect: Rect::new(
                    strip_bounds.origin.x,
                    strip_bounds.origin.y + strip_height,
                    strip_bounds.size.width,
                    (bounds.size.height - strip_height).max(0.0),
                ),
                color: context.theme.tabs.content_background,
            });
        }
        if let Some(selected_index) = self.selected_index(self.selection.get())
            .filter(|_| navigation.is_none())
        {
            let width = self.width(context.theme);
            let centers = self.tab_centers(bounds, context.theme);
            let fallback_center = centers[selected_index];
            let sample = self
                .interaction_state
                .selection_motion
                .sample_for_motion(fallback_center, context.theme.motion.omochi.enabled);
            let previous_direction = self.interaction_state.selection_motion.surface_direction();
            let indicator_half_width = (width - self.inset(context.theme) * 2.0) / 2.0;

            if sample.direction != 0.0 && sample.pull_distance > 0.0 {
                if previous_direction != 0.0 && previous_direction != sample.direction {
                    self.interaction_state.indicator_shape.end();
                }
                if previous_direction != sample.direction
                    || !self.interaction_state.indicator_shape.is_active()
                {
                    let edge = sample.direction * indicator_half_width;
                    self.interaction_state
                        .indicator_shape
                        .begin(Point::new(edge, 0.0));
                    self.interaction_state
                        .selection_motion
                        .set_surface_direction(sample.direction);
                }
                let edge = sample.direction * indicator_half_width;
                self.interaction_state.indicator_shape.moved(Point::new(
                    edge + sample.direction * sample.pull_distance,
                    0.0,
                ));
            }
            if sample.completed {
                self.interaction_state.indicator_shape.end();
                self.interaction_state
                    .selection_motion
                    .set_surface_direction(0.0);
                self.selection.commit();
            }
            if sample.animating || self.interaction_state.indicator_shape.is_animating() {
                context.request_redraw_in_at(
                    Self::indicator_clip_bounds(bounds),
                    Instant::now() + Duration::from_millis(8),
                );
            }
            let inset = self.inset(context.theme);
            let indicator_height = (strip_height - inset).max(0.0);
            let center = Point::new(
                sample.center,
                bounds.origin.y + inset + indicator_height / 2.0,
            );
            let indicator_points = self.indicator_points(context.theme, strip_height);
            let indicator_clip = Self::indicator_clip_bounds(bounds);
            context.display_list.push(DrawCommand::PushClip {
                rect: indicator_clip,
            });
            self.interaction_state.indicator_shape.paint_points(
                &indicator_points,
                center,
                context.theme.tabs.selected_background,
                indicator_clip,
                context,
            );
            context.display_list.push(DrawCommand::PopClip);
        }
        stack.paint(strip_bounds, context);
        if let Some(tokens) = navigation {
            self.paint_navigation_indicator(strip_bounds, tokens, context);
        }
        if let Some(index) = self.items.iter().position(|item| {
            self.enabled && item.enabled && item.interaction.is_focus_visible()
        }) {
            let width = self.width(context.theme);
            let focused = Rect::new(
                strip_bounds.origin.x + index as f32 * width,
                strip_bounds.origin.y,
                width,
                strip_bounds.size.height,
            );
            context.display_list.push(DrawCommand::PushClip { rect: strip_bounds });
            Rectangle::new()
                .color(RectangleColor::Custom(Color::TRANSPARENT))
                .radius(context.theme.tabs.radius)
                .border(super::BorderStyle::custom(
                    context.theme.button.focus_ring,
                    context.theme.button.focus_ring_width,
                ))
                .paint(focused, context);
            context.display_list.push(DrawCommand::PopClip);
        }
        self.paint_document_drop(strip_bounds, context);
        self.interaction_state
            .document_order
            .borrow_mut()
            .retain(|value| self.items.iter().any(|item| item.value == *value));
        self.interaction_state
            .items
            .borrow_mut()
            .retain(|value, _| self.items.iter().any(|item| item.value == *value));
        for (index, item) in self.items.iter().enumerate() {
            if item.close.is_some() && self.show_close(item) {
                self.close_button(item).paint(
                    self.close_bounds(index, strip_bounds, context.theme),
                    context,
                );
            } else if item.modified {
                let slot = self.close_bounds(index, strip_bounds, context.theme);
                let size = context.theme.spacing.small;
                super::Ellipse::new()
                    .color(RectangleColor::Custom(context.theme.tabs.foreground))
                    .paint(
                        Rect::new(
                            slot.origin.x + (slot.size.width - size) / 2.0,
                            slot.origin.y + (slot.size.height - size) / 2.0,
                            size,
                            size,
                        ),
                        context,
                    );
            }
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if let ViewEvent::ReconcileComponents { retained } = event {
            if !retained.contains(&self.interaction_state.identity) {
                self.interaction_state
                    .selection_motion
                    .cancel(bounds.origin.x);
                self.interaction_state.indicator_shape.reset();
                self.interaction_state.activation_origin.set(None);
                self.interaction_state.document_drag.set(None);
            }
        }
        let label_height = Self::label_height(context.typography, context.text_measurer.font_scale());
        let strip_height = self.preferred_strip_height(context.theme, label_height)
            .min(bounds.size.height)
            .max(0.0);
        let stack = self.stack(context.theme, strip_height, label_height);
        let strip_bounds = Rect::new(
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            strip_height,
        );
        let mut close_result = EventResult::Ignored;
        for (index, item) in self.items.iter().enumerate() {
            if self.compact_style && !self.show_close(item) && matches!(event, ViewEvent::PointerPressed { .. }) {
                continue;
            }
            if item.close.is_some() {
                close_result = close_result.merge(self.close_button(item).handle_event(
                    self.close_bounds(index, strip_bounds, context.theme()),
                    event,
                    context,
                ));
            }
        }
        if close_result.is_consumed() && !event.requires_broadcast() {
            return close_result;
        }
        let child_bounds = stack.child_bounds_for_event(strip_bounds, context);
        let centers = self.tab_centers(bounds, context.theme());
        let selected_index = self.selected_index(self.selection.get()).unwrap_or(0);
        let current_center = centers
            .get(selected_index)
            .copied()
            .unwrap_or(bounds.origin.x);

        if let Some((item, frame)) = self
            .items
            .get(selected_index)
            .zip(child_bounds.get(selected_index))
        {
            if let Some(content) = self.embedded(item) {
                let inside = event.position().is_some_and(|p| frame.contains(p));
                if event.requires_broadcast() || inside {
                    let result = content.handle_event(*frame, event, context);
                    if result.is_consumed() || inside {
                        // Focus changes must reach the replaced/inactive labels
                        // too, even when an embedded editor consumes the event.
                        if event.requires_broadcast() {
                            for (other, frame) in self.items.iter().zip(&child_bounds) {
                                close_result = close_result.merge(
                                    self.item_button(other, context.theme(), strip_height, label_height)
                                        .handle_event(*frame, event, context),
                                );
                            }
                        }
                        return close_result.merge(result);
                    }
                }
            }
        }

        if self.document_style && !self.compact_style && self.selected_content.is_none() {
            if let Some(result) = self.handle_document_drag(strip_bounds, event, context) {
                return close_result.merge(result);
            }
        }

        match event {
            ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            } if self.enabled && bounds.contains(*position) && !centers.is_empty() => {
                if self.navigation_tokens(context.theme()).is_some()
                    && !self.items.iter().zip(&child_bounds).any(|(item, tab)| {
                        item.enabled && tab.contains(*position)
                    })
                {
                    return EventResult::Ignored;
                }
                self.interaction_state
                    .activation_origin
                    .set(Some(*position));
                self.interaction_state.selection_motion.begin_drag(
                    position.x,
                    current_center,
                    &centers,
                );
                context.request_redraw_in(Self::indicator_clip_bounds(bounds));
                return EventResult::Consumed;
            }
            ViewEvent::PointerMoved { position }
                if self.interaction_state.selection_motion.is_dragging() =>
            {
                self.interaction_state
                    .selection_motion
                    .move_drag(position.x, &centers);
                context.request_redraw_in(Self::indicator_clip_bounds(bounds));
                return EventResult::Consumed;
            }
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } if self.interaction_state.selection_motion.is_dragging() => {
                if self.navigation_tokens(context.theme()).is_some()
                    && !self.items.iter().zip(&child_bounds).any(|(item, tab)| {
                        item.enabled && tab.contains(*position)
                    })
                {
                    self.interaction_state.activation_origin.set(None);
                    self.interaction_state.selection_motion.cancel(current_center);
                    context.request_redraw_in(strip_bounds);
                    return EventResult::Consumed;
                }
                let mut index = self
                    .interaction_state
                    .selection_motion
                    .end_drag(position.x, &centers);
                if !self.items.get(index).is_some_and(|item| item.enabled) {
                    index = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| item.enabled)
                        .min_by(|(lhs, _), (rhs, _)| {
                            (centers[*lhs] - position.x)
                                .abs()
                                .total_cmp(&(centers[*rhs] - position.x).abs())
                        })
                        .map(|(index, _)| index)
                        .unwrap_or(selected_index);
                    self.interaction_state
                        .selection_motion
                        .select(current_center, centers[index]);
                }
                let activate = self.enabled
                    && self.items[index].enabled
                    && index == selected_index
                    && self
                        .interaction_state
                        .activation_origin
                        .take()
                        .is_some_and(|origin| {
                            (position.x - origin.x).hypot(position.y - origin.y)
                                <= context.theme.spacing.small
                        });
                self.interaction_state.selection_motion.publish_selection(
                    &self.selection, self.items[index].value, context.theme().motion.omochi.enabled,
                );
                if activate {
                    if let Some(callback) = &self.on_selected_activate {
                        (callback.borrow_mut())();
                    }
                }
                if let Some(target_bounds) = child_bounds.get(index).copied() {
                    context.request_keyboard_focus(target_bounds);
                }
                context.request_redraw_in(Self::indicator_clip_bounds(bounds));
                return EventResult::Consumed;
            }
            ViewEvent::FocusChanged { focused: false }
                if self.interaction_state.selection_motion.is_dragging() =>
            {
                self.interaction_state
                    .selection_motion
                    .cancel(current_center);
                self.interaction_state.indicator_shape.end();
            }
            _ => {}
        }

        if matches!(
            event,
            ViewEvent::KeyPressed {
                key: Key::Enter | Key::Space,
                ..
            }
        ) && self.enabled
            && let Some(index) = self.items.iter().position(|item| item.enabled && item.interaction.is_focused())
        {
            if context.is_repeated_activation() {
                return EventResult::Consumed;
            }
            if index != selected_index {
                self.interaction_state.selection_motion.select(current_center, centers[index]);
                self.interaction_state.selection_motion.publish_selection(
                    &self.selection, self.items[index].value, context.theme().motion.omochi.enabled,
                );
                context.request_redraw_in(Self::indicator_clip_bounds(bounds));
                return EventResult::Consumed;
            }
            if let Some(callback) = &self.on_selected_activate {
                (callback.borrow_mut())();
                context.request_redraw();
                return EventResult::Consumed;
            }
        }
        if let Some(index) = self.keyboard_target(event) {
            if let Some(target_bounds) = child_bounds.get(index).copied() {
                self.interaction_state
                    .selection_motion
                    .select(current_center, centers[index]);
                self.interaction_state.selection_motion.publish_selection(
                    &self.selection, self.items[index].value, context.theme().motion.omochi.enabled,
                );
                context.request_keyboard_focus(target_bounds);
                context.request_redraw_in(Self::indicator_clip_bounds(bounds));
                return EventResult::Consumed;
            }
        }
        close_result.merge(stack.handle_event(strip_bounds, event, context))
    }
}

struct SelectedTabContent {
    content: Rc<dyn View>,
    label: String,
    has_close: bool,
}
impl SelectedTabContent {
    fn layout(&self, theme: &Theme) -> HStack {
        let mut row = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::None)
            .child(
                Padding::symmetric(theme.spacing.small, 0.0)
                    .content(self.content.clone())
                    .layout()
                    .flex_grow(1.0),
            );
        if self.has_close {
            row = row.child(
                Spacer::new()
                    .into_stack_child()
                    .width(theme.controls.small_height + theme.spacing.small)
                    .flex_grow(0.0)
                    .flex_shrink(0.0),
            );
        }
        row
    }
}
impl View for SelectedTabContent {
    fn measure(&self, c: Constraints, m: &mut MeasureContext<'_>) -> Size {
        self.layout(m.theme).measure(c, m)
    }
    fn paint(&self, b: Rect, c: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::Tab, b);
        node.label = Some(self.label.clone());
        node.selected = true;
        c.record_accessibility(node);
        self.layout(c.theme).paint(b, c);
    }
    fn handle_event(&self, b: Rect, e: &ViewEvent, c: &mut EventContext<'_>) -> EventResult {
        self.layout(c.theme()).handle_event(b, e, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::geometry::Point;
    use crate::state::State;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn keyboard_focus_stays_on_the_actual_tab_and_respects_horizontal_navigation() {
        use crate::{
            event::EventDispatcher,
            platform::{KeyModifiers, PlatformEvent},
        };
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for document in [false, true] {
                let selected = State::new(10usize);
                let activations = State::new(0);
                let callback_count = activations.clone();
                let tabs = Tabs::new(selected.binding())
                    .item(10, "Overview")
                    .disabled_item(20, "利用不可")
                    .item(30, "結果")
                    .on_selected_activate(move || callback_count.set(callback_count.get() + 1));
                let tabs = if document { tabs.document_style() } else { tabs };
                let width = Tabs::width(&tabs, &theme);
                let bounds = Rect::new(16., 20., width * 3., Tabs::height(&tabs, &theme));
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                let mut text = TextMeasurer::new();
                tabs.paint(
                    bounds,
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                let expected = nodes
                    .iter()
                    .find(|node| node.role == AccessibilityRole::Tab && node.label.as_deref() == Some("結果"))
                    .expect("third tab")
                    .bounds;
                let mut dispatcher = EventDispatcher::new();
                dispatcher.dispatch(
                    &tabs, bounds, &PlatformEvent::Focused(true),
                    &mut EventContext::new(&theme, &theme.typography, &mut text),
                );
                // Both events go through the usual sequential focus dispatcher.
                // The disabled control must not be a stop.
                dispatcher.set_accessibility_nodes(&nodes);
                for _ in 0..2 {
                    dispatcher.dispatch(
                        &tabs, bounds,
                        &PlatformEvent::KeyPressed { key: Key::Tab, modifiers: KeyModifiers::default() },
                        &mut EventContext::new(&theme, &theme.typography, &mut text),
                    );
                }
                assert!(tabs.items[2].interaction.is_focused());
                assert_eq!(selected.get(), 10);

                let mut focused = DisplayList::new();
                tabs.paint(
                    bounds,
                    &mut PaintContext::new(&mut focused, &theme, &theme.typography, &mut text),
                );
                let rings: Vec<_> = focused.commands().iter().filter_map(|command| match command {
                    DrawCommand::StrokeInsideRoundedRect { rect, color, width, .. }
                        if *color == theme.button.focus_ring && *width == theme.button.focus_ring_width => Some(*rect),
                    _ => None,
                }).collect();
                assert_eq!(rings, vec![expected], "ring must surround the focused tab");

                let send_key = |dispatcher: &mut EventDispatcher, text: &mut TextMeasurer, key, modifiers| {
                    dispatcher.dispatch(
                        &tabs, bounds, &PlatformEvent::KeyPressed { key, modifiers },
                        &mut EventContext::new(&theme, &theme.typography, text),
                    )
                };
                for event in [
                    (Key::ArrowUp, KeyModifiers::default()),
                    (Key::ArrowDown, KeyModifiers::default()),
                    (Key::ArrowLeft, KeyModifiers::from_bits(KeyModifiers::CONTROL)),
                ] {
                    assert!(!send_key(&mut dispatcher, &mut text, event.0, event.1).is_consumed());
                    assert!(tabs.items[2].interaction.is_focused());
                    assert_eq!(selected.get(), 10);
                }
                assert!(send_key(&mut dispatcher, &mut text, Key::ArrowLeft, KeyModifiers::default()).is_consumed());
                assert!(tabs.items[0].interaction.is_focused());
                assert!(send_key(&mut dispatcher, &mut text, Key::ArrowLeft, KeyModifiers::default()).is_consumed());
                assert!(tabs.items[2].interaction.is_focused());
                assert_eq!(selected.get(), 30);

                for key in [Key::Enter, Key::Space] {
                    activations.set(0);
                    let modifiers = KeyModifiers::default();
                    assert!(send_key(&mut dispatcher, &mut text, key, modifiers).is_consumed());
                    assert_eq!(activations.get(), 1);
                    assert!(send_key(&mut dispatcher, &mut text, key, modifiers).is_consumed());
                    assert_eq!(
                        activations.get(), 1,
                        "a held activation key ran the selected tab action again",
                    );
                    dispatcher.dispatch(
                        &tabs, bounds, &PlatformEvent::KeyReleased { key, modifiers },
                        &mut EventContext::new(&theme, &theme.typography, &mut text),
                    );
                    assert!(send_key(&mut dispatcher, &mut text, key, modifiers).is_consumed());
                    assert_eq!(activations.get(), 2);
                    dispatcher.dispatch(
                        &tabs, bounds, &PlatformEvent::KeyReleased { key, modifiers },
                        &mut EventContext::new(&theme, &theme.typography, &mut text),
                    );
                }
            }
        }
    }

    #[test]
    fn custom_artwork_preserves_tab_input_and_uses_the_native_icon_slot() {
        struct Artwork(Rc<std::cell::Cell<usize>>);
        impl View for Artwork {
            fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
                let pixels =
                    crate::image::ImageData::from_rgba8(1, 1, vec![255, 0, 0, 255]).unwrap();
                super::super::Image::new(pixels).paint(bounds, context);
            }

            fn handle_event(
                &self,
                _: Rect,
                _: &ViewEvent,
                _: &mut EventContext<'_>,
            ) -> EventResult {
                self.0.set(self.0.get() + 1);
                EventResult::Consumed
            }
        }
        let events = Rc::new(std::cell::Cell::new(0));
        let selection = State::new(1usize);
        let tabs = Tabs::new(selection.binding())
            .document_style()
            .item(1, "one.txt")
            .item(2, "two.rs")
            .item_leading_view(2, Artwork(events.clone()));
        let theme = Theme::LIGHT;
        let bounds = Rect::new(0., 0., 500., theme.tabs.height);
        let mut text = TextMeasurer::new();
        let mut display = DisplayList::new();
        tabs.paint(
            bounds,
            &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
        );
        let image = display
            .commands()
            .iter()
            .find_map(|command| {
                if let DrawCommand::DrawImage { command } = command {
                    Some(command)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(
            image.bounds.size.width,
            tabs.leading_size(&tabs.items[1], &theme)
        );
        assert_eq!(
            image.bounds.size.height,
            tabs.leading_size(&tabs.items[1], &theme)
        );
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let position = Point::new(Tabs::width(&tabs, &theme) + 24., theme.tabs.height / 2.);
        tabs.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        tabs.handle_event(
            bounds,
            &ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            },
            &mut context,
        );
        assert_eq!(selection.get(), 2);
        assert_eq!(events.get(), 0);
    }

    #[test]
    fn compact_tabs_keep_only_active_close_visible_at_rest() {
        let selection = State::new(2usize);
        let tabs = Tabs::new(selection.binding())
            .compact_style()
            .close_on_hover(true)
            .closable_item(1, "First", || {})
            .closable_item(2, "Second", || {});
        assert!(!tabs.show_close(&tabs.items[0]));
        assert!(tabs.show_close(&tabs.items[1]));
    }

    #[test]
    fn compact_document_tabs_share_density_and_preserve_modified_metadata() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let selection = State::new(7usize);
            let tabs = Tabs::new(selection.binding())
                .document_style()
                .size(ControlSize::Large)
                .close_on_hover(true)
                .closable_item(7, "main.rs", || {})
                .item_symbol(7, SymbolName::File)
                .item_modified(7, true);
            let mut text = TextMeasurer::new();
            let size = tabs.measure(
                Constraints::loose(Size::new(800., 100.)),
                &mut MeasureContext {
                    theme: &theme,
                    typography: &theme.typography,
                    text_measurer: &mut text,
                },
            );
            assert_eq!(size.height, theme.controls.large_height);
            assert!(!tabs.show_close(&tabs.items[0]));
            let mut display = DisplayList::new();
            tabs.paint(
                Rect::new(0., 0., size.width, size.height),
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text),
            );
            assert!(
                display
                    .commands()
                    .iter()
                    .any(|c| matches!(c, DrawCommand::DrawSvg { .. }))
            );
            assert!(tabs.items[0].modified);
            assert_eq!(tabs.items[0].label, "main.rs");
            let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
            let bounds = Rect::new(0., 0., size.width, size.height);
            tabs.handle_event(
                bounds,
                &ViewEvent::PointerMoved {
                    position: Point::new(size.width - 16., size.height / 2.),
                },
                &mut cx,
            );
            assert!(tabs.show_close(&tabs.items[0]));
        }
    }

    #[test]
    fn closable_tabs_can_use_an_application_supplied_action_name() {
        let state = State::new(1);
        let theme = Theme::MATERIAL_LIGHT;
        let mut text = TextMeasurer::new();
        let mut display = DisplayList::new();
        let mut nodes = Vec::new();
        let bounds = Rect::new(0.0, 0.0, 430.0, theme.tabs.height);
        Tabs::new(state.binding())
            .compact_style()
            .closable_item_with_accessibility_label(1, "検索結果", "検索結果を閉じる", || {})
            .closable_item(2, "Reference", || {})
            .paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes));
        assert!(nodes.iter().any(|n| n.label.as_deref() == Some("検索結果を閉じる")));
        assert!(nodes.iter().any(|n| n.label.as_deref() == Some("Close Reference")));
        assert!(!nodes.iter().any(|n| n.label.as_deref() == Some("Close 検索結果")));
    }

    #[test]
    fn close_hover_target_is_inset_from_each_tab_edge() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            for width in [80., 200.] {
                for style in 0..3 {
                    let selection = State::new(0usize);
                    let closed = Rc::new(std::cell::Cell::new(false));
                    let callback = closed.clone();
                    let tabs = Tabs::new(selection.binding())
                        .item_width(width)
                        .closable_item(0, "First", move || callback.set(true))
                        .closable_item(1, "Second", || {});
                    let tabs = match style {
                        1 => tabs.document_style(),
                        2 => tabs.compact_style(),
                        _ => tabs,
                    };
                    let bounds = Rect::new(20., 30., width * 2., theme.tabs.height);
                    let mut text = TextMeasurer::new();
                    let mut list = DisplayList::new();
                    let mut nodes = vec![];
                    tabs.paint(
                        bounds,
                        &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                            .with_accessibility_nodes(&mut nodes),
                    );
                    for (index, label) in ["Close First", "Close Second"].into_iter().enumerate() {
                        let close = nodes
                            .iter()
                            .find(|n| n.label.as_deref() == Some(label))
                            .unwrap()
                            .bounds;
                        let edge = bounds.origin.x + (index + 1) as f32 * width;
                        assert!(
                            (edge - close.origin.x - close.size.width - theme.spacing.small).abs()
                                < 0.01
                        );
                    }
                    let close = tabs.close_bounds(0, bounds, &theme);
                    let mut context = EventContext::new(&theme, &theme.typography, &mut text);
                    for (x, should_close) in [
                        (bounds.origin.x + width - 1., false),
                        (close.origin.x + close.size.width * 0.5, true),
                    ] {
                        let position = Point::new(x, close.origin.y + close.size.height * 0.5);
                        tabs.handle_event(
                            bounds,
                            &ViewEvent::PointerMoved { position },
                            &mut context,
                        );
                        assert_eq!(tabs.items[0].close_interaction.is_hovered(), should_close);
                        tabs.handle_event(
                            bounds,
                            &ViewEvent::PointerPressed {
                                position,
                                button: PointerButton::Primary,
                            },
                            &mut context,
                        );
                        tabs.handle_event(
                            bounds,
                            &ViewEvent::PointerReleased {
                                position,
                                button: PointerButton::Primary,
                            },
                            &mut context,
                        );
                        assert_eq!(closed.get(), should_close);
                    }
                }
            }
        }
    }

    #[test]
    fn material_navigation_tabs_draw_a_content_width_primary_indicator() {
        for mut theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            theme.motion = theme.motion.reduced();
            let selection = State::new(0_usize);
            let tabs = Tabs::new(selection.binding()).item_width(120.0)
                .item(0, "A").item(1, "システム設定");
            let mut measurer = TextMeasurer::new();
            let typography = theme.typography;
            let mut measure = MeasureContext {
                theme: &theme, typography: &typography, text_measurer: &mut measurer,
            };
            let size = tabs.measure(Constraints::loose(Size::new(240.0, 120.0)), &mut measure);
            assert_eq!(size, Size::new(240.0, 48.0));
            let render = |measurer: &mut TextMeasurer| {
                let mut list = DisplayList::new();
                tabs.paint(
                    Rect::new(0.0, 0.0, size.width, size.height),
                    &mut PaintContext::new(&mut list, &theme, &typography, measurer),
                );
                list.commands().iter().find_map(|command| match command {
                    DrawCommand::FillRoundedRect { rect, radius, color }
                        if *color == theme.colors.accent && *radius == 3.0 => Some(*rect),
                    _ => None,
                }).expect("a primary tab indicator")
            };
            let first = render(&mut measurer);
            assert_eq!(first, Rect::new(48.0, 45.0, 24.0, 3.0));
            selection.set(1);
            let next = render(&mut measurer);
            assert_eq!(next.origin.y, 45.0);
            assert!((next.origin.x + next.size.width / 2.0 - 180.0).abs() < 0.01);
            assert!(next.size.width > first.size.width && next.size.width <= 120.0);
        }
    }

    #[test]
    fn disabled_navigation_tabs_do_not_change_selection_on_click() {
        let theme = Theme::MATERIAL_LIGHT;
        let selection = State::new(0_usize);
        let tabs = Tabs::new(selection.binding()).item_width(100.0)
            .item(0, "First").item(1, "Second").disabled_item(2, "Unavailable");
        let mut measurer = TextMeasurer::new();
        let bounds = Rect::new(0.0, 0.0, 300.0, 48.0);
        let position = Point::new(250.0, 20.0);
        let mut context = EventContext::new(&theme, &theme.typography, &mut measurer);
        tabs.handle_event(bounds, &ViewEvent::PointerPressed {
            position, button: PointerButton::Primary,
        }, &mut context);
        tabs.handle_event(bounds, &ViewEvent::PointerReleased {
            position, button: PointerButton::Primary,
        }, &mut context);
        assert_eq!(selection.get(), 0);
    }

    #[test]
    fn indicator_contour_matches_the_omochi_tab_geometry() {
        let selection = State::new(0_usize);
        let tabs = Tabs::new(selection.binding()).item(0, "Home");
        let points = tabs.indicator_points(&Theme::LIGHT, Tabs::height(&tabs, &Theme::LIGHT) - tabs.tongue(&Theme::LIGHT));
        let minimum_x = points
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min);
        let maximum_x = points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max);
        let minimum_y = points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        let maximum_y = points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max);

        assert_eq!(minimum_x, -50.0);
        assert_eq!(maximum_x, 50.0);
        assert_eq!(minimum_y, -11.0);
        assert_eq!(maximum_y, 17.0);
        assert!(points.contains(&Point::new(-34.0, 17.0)));
        assert!(points.contains(&Point::new(34.0, 17.0)));
    }

    #[test]
    fn indicator_top_corners_follow_the_shared_curve_instead_of_circular_arcs() {
        let selection = State::new(0_usize);
        let tabs = Tabs::new(selection.binding()).item(0, "Home");
        for (width, height, radius) in [(100.0, 45.0, 8.0), (600.0, 300.0, 100.0)] {
            let mut theme = Theme::LIGHT;
            theme.layout.tab_width = width;
            theme.tabs.height = height;
            theme.tabs.radius = CornerRadius::Custom(radius);
            let points = tabs.indicator_points(&theme, Tabs::height(&tabs, &theme) - tabs.tongue(&theme));
            let half_width = (width - theme.tabs.indicator_inset * 2.0) / 2.0;
            let top = -(height - theme.tabs.tongue_depth - theme.tabs.indicator_inset) / 2.0;
            let (x, y) = crate::continuous_corner::sample(512);
            let expected = Point::new(half_width - radius + radius * x, top + radius * y);
            assert!(
                points
                    .iter()
                    .any(|p| (p.x - expected.x).hypot(p.y - expected.y) < 0.001)
            );
            // Both ends use the same reference and retain reflection symmetry.
            assert!(
                points
                    .iter()
                    .any(|p| (p.x + expected.x).hypot(p.y - expected.y) < 0.001)
            );
            let circle_y = top + radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            assert!((expected.y - circle_y).abs() > radius * 0.02);
        }
    }

    #[test]
    fn indicator_clip_preserves_vertical_omochi_deformation() {
        let bounds = Rect::new(20.0, 30.0, 300.0, 45.0);
        let clip = Tabs::indicator_clip_bounds(bounds);

        assert_eq!(clip.origin.x, bounds.origin.x);
        assert_eq!(clip.size.width, bounds.size.width);
        assert_eq!(clip.origin.y, bounds.origin.y - 34.0);
        assert_eq!(clip.size.height, bounds.size.height + 68.0);
    }

    #[test]
    fn tab_labels_keep_their_full_line_height_and_close_target_at_large_text_sizes() {
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for font_scale in [24.0 / 13.0, 1.0] {
                let selection = State::new(0);
                let tabs = Tabs::new(selection.binding())
                    .document_style()
                    .size(ControlSize::Small)
                    .item_width(220.0)
                    .item(0, "Overview")
                    .closable_item(1, "検索結果", || {});
                let mut text = TextMeasurer::new();
                text.set_font_scale(font_scale);
                let size = tabs.measure(
                    Constraints::loose(Size::new(480.0, 120.0)),
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text,
                    },
                );
                let strip = Rect::new(0.0, 0.0, size.width, size.height);
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                tabs.paint(
                    strip,
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                for title in ["Overview", "検索結果"] {
                    let node = nodes.iter().find(|node| {
                        node.role == AccessibilityRole::Tab && node.label.as_deref() == Some(title)
                    }).expect("the named tab must remain available");
                    let glyphs = display.commands().iter().find_map(|item| match item {
                        DrawCommand::DrawText { command } if command.text == title => Some(command),
                        _ => None,
                    }).expect("the visible tab label must be painted");
                    assert!(glyphs.bounds.size.height + 0.01 >= glyphs.line_height,
                            "tab label clips its measured line");
                    assert!(glyphs.bounds.origin.y >= node.bounds.origin.y);
                    assert!(glyphs.bounds.origin.y + glyphs.bounds.size.height
                            <= node.bounds.origin.y + node.bounds.size.height + 0.01);
                    if title == "検索結果" {
                        let close = nodes.iter().find(|node| node.label.as_deref() == Some("Close 検索結果"))
                            .expect("the close target remains separately accessible");
                        assert!(close.bounds.intersection(glyphs.bounds).is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn labels_are_centered_in_the_tab_strip() {
        let selection = State::new(0_usize);
        let tabs = Tabs::new(selection.binding()).item(0, "Overview");
        let theme = Theme::LIGHT;
        let bounds = Rect::new(20.0, 30.0, theme.layout.tab_width, theme.tabs.height);
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut paint_context = PaintContext::new(
            &mut display_list,
            &theme,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        tabs.paint(bounds, &mut paint_context);

        let command = display_list
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::DrawText { command } if command.text == "Overview" => Some(command),
                _ => None,
            });
        let command = command.expect("tab label should be painted");
        assert_eq!(command.alignment, crate::typography::TextAlignment::Center);
        assert_eq!(command.bounds.origin.x, bounds.origin.x);
        assert_eq!(command.bounds.size.width, theme.layout.tab_width);
        assert_eq!(command.bounds.size.height, command.line_height.ceil());
        assert_eq!(
            command.bounds.origin.y,
            bounds.origin.y
                + (theme.tabs.height - theme.tabs.tongue_depth - command.bounds.size.height) / 2.0
        );
    }

    #[test]
    fn magnetic_drag_defers_selection_until_release() {
        let selection = State::new(0_usize);
        let interaction = TabsInteractionState::new();
        let tabs = Tabs::with_interaction(selection.binding(), interaction.clone())
            .item(0, "Overview")
            .item(1, "Activity")
            .item(2, "Settings");
        let theme = Theme::LIGHT;
        let bounds = Rect::new(30.0, 24.0, theme.layout.tab_width * 3.0, theme.tabs.height);
        let first = Point::new(
            bounds.origin.x + theme.layout.tab_width * 0.5,
            bounds.origin.y + (theme.tabs.height - theme.tabs.tongue_depth) / 2.0,
        );
        let second = Point::new(
            bounds.origin.x + theme.layout.tab_width * 1.5,
            bounds.origin.y + (theme.tabs.height - theme.tabs.tongue_depth) / 2.0,
        );
        let mut text_measurer = TextMeasurer::new();
        let mut event_context = EventContext::new(&theme, &Typography::DEFAULT, &mut text_measurer);

        assert_eq!(
            tabs.handle_event(
                bounds,
                &ViewEvent::PointerPressed {
                    position: first,
                    button: PointerButton::Primary,
                },
                &mut event_context,
            ),
            EventResult::Consumed
        );
        assert_eq!(
            tabs.handle_event(
                bounds,
                &ViewEvent::PointerMoved { position: second },
                &mut event_context,
            ),
            EventResult::Consumed
        );
        assert_eq!(selection.get(), 0);
        assert_eq!(
            tabs.handle_event(
                bounds,
                &ViewEvent::PointerReleased {
                    position: second,
                    button: PointerButton::Primary,
                },
                &mut event_context,
            ),
            EventResult::Consumed
        );
        assert_eq!(selection.get(), 1);

        let rebuilt = Tabs::with_interaction(selection.binding(), interaction.clone())
            .item(0, "Overview")
            .item(1, "Activity")
            .item(2, "Settings");
        let mut display_list = DisplayList::new();
        let mut paint_context = PaintContext::new(
            &mut display_list,
            &theme,
            &Typography::DEFAULT,
            &mut text_measurer,
        );
        rebuilt.paint(bounds, &mut paint_context);

        assert!(interaction.indicator_shape.is_animating());
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::FillPolygon { points, .. } if !points.is_empty()
        )));
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;
    use crate::{state::State, typography::TextMeasurer};
    #[test]
    fn close_survives_rebuild_without_selecting_the_tab_or_starting_a_drag() {
        let selected = State::new(1usize);
        let state = TabsInteractionState::new();
        let count = Rc::new(RefCell::new(0));
        let theme = Theme::LIGHT;
        let b = Rect::new(0., 0., 400., theme.tabs.height);
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let build = || {
            let count = count.clone();
            Tabs::with_interaction(selected.binding(), state.clone())
                .item_width(200.)
                .item(1, "Shell")
                .closable_item(2, "Build", move || *count.borrow_mut() += 1)
        };
        let tabs = build();
        let close = tabs.close_bounds(
            1,
            Rect::new(0., 0., 400., theme.tabs.height - theme.tabs.tongue_depth),
            &theme,
        );
        let p = Point::new(
            close.origin.x + close.size.width / 2.,
            close.origin.y + close.size.height / 2.,
        );
        tabs.handle_event(
            b,
            &ViewEvent::PointerPressed {
                position: p,
                button: PointerButton::Primary,
            },
            &mut cx,
        );
        build().handle_event(
            b,
            &ViewEvent::PointerReleased {
                position: p,
                button: PointerButton::Primary,
            },
            &mut cx,
        );
        assert_eq!(*count.borrow(), 1);
        assert_eq!(selected.get(), 1);
        assert!(!state.selection_motion.is_dragging());
    }
    #[test]
    fn width_override_keeps_indicator_hit_geometry_and_measurement_together() {
        let selected = State::new(0usize);
        let t = Tabs::new(selected.binding())
            .item_width(220.)
            .item(0, "Shell")
            .item(1, "Build");
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut m = MeasureContext {
            theme: &theme,
            typography: &theme.typography,
            text_measurer: &mut text,
        };
        assert_eq!(
            t.measure(Constraints::loose(Size::new(800., 100.)), &mut m)
                .width,
            440.
        );
        assert_eq!(
            t.tab_centers(Rect::new(0., 0., 440., 45.), &theme),
            vec![110., 330.]
        );
    }
}

#[cfg(test)]
mod document_tests {
    use super::*;
    use crate::{draw_command::DisplayList, state::State, typography::TextMeasurer};
    #[test]
    fn document_tabs_omit_the_group_backplate_and_ellipsize_full_titles() {
        let state = State::new(1usize);
        let theme = Theme::LIGHT;
        let title =
            "A very long terminal title with 日本語 and a directory path /Projects/abcdefghi";
        let tabs = Tabs::new(state.binding())
            .document_style()
            .item_width(180.)
            .closable_item(1, title, || {});
        let mut list = DisplayList::new();
        let mut text = TextMeasurer::new();
        let mut nodes = vec![];
        tabs.paint(
            Rect::new(0., 0., 180., theme.tabs.height),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        let label = list
            .commands()
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawText { command } => Some(command),
                _ => None,
            })
            .unwrap();
        assert!(label.text.ends_with('…'), "{}", label.text);
        assert!(label.bounds.size.width <= 180. - theme.controls.small_height);
        assert!(nodes.iter().any(|n| n.label.as_deref() == Some(title)));
        assert!(!list.commands().iter().any(|c| match c {
            DrawCommand::FillRect { color, .. } | DrawCommand::FillRoundedRect { color, .. } =>
                *color == theme.tabs.strip_background,
            _ => false,
        }));
        let points = tabs.indicator_points(&theme, Tabs::height(&tabs, &theme) - tabs.tongue(&theme));
        assert_eq!(
            points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min),
            -90.
        );
        assert_eq!(
            points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min),
            -theme.tabs.height / 2.
        );
    }
}

#[cfg(test)]
mod selected_content_tests {
    use super::*;
    use crate::{
        components::{TextField, TextFieldInteractionState},
        draw_command::DisplayList,
        event::EventDispatcher,
        platform::{ButtonState, KeyModifiers, PlatformEvent},
        state::State,
        typography::TextMeasurer,
    };
    #[test]
    fn embedded_editor_owns_pointer_caret_and_arrow_keys_and_reserves_the_close_target() {
        let selected = State::new(0usize);
        let state = TextFieldInteractionState::new();
        let closed = Rc::new(std::cell::Cell::new(false));
        let callback = closed.clone();
        let tabs = Tabs::new(selected.binding())
            .document_style()
            .item_width(200.)
            .closable_item(0, "First", move || callback.set(true))
            .item(1, "Second")
            .selected_content(
                TextField::with_interaction(state.clone())
                    .placeholder("URL")
                    .bordered(false),
            );
        let b = Rect::new(0., 0., 400., 40.);
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = DisplayList::new();
        let mut nodes = vec![];
        tabs.paint(
            b,
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        let field = nodes
            .iter()
            .find(|n| n.role == AccessibilityRole::TextField)
            .unwrap()
            .bounds;
        let close = nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Close First"))
            .unwrap()
            .bounds;
        assert!(field.intersection(close).is_none());
        assert!(
            nodes
                .iter()
                .any(|n| n.role == AccessibilityRole::Tab && n.selected)
        );
        let mut d = EventDispatcher::new();
        d.set_accessibility_nodes(&nodes);
        let mut c = EventContext::new(&theme, &theme.typography, &mut text);
        d.dispatch(&tabs, b, &PlatformEvent::Focused(true), &mut c);
        d.dispatch(
            &tabs,
            b,
            &PlatformEvent::PointerMoved {
                x: field.origin.x + 4.,
                y: field.origin.y + field.size.height / 2.,
            },
            &mut c,
        );
        for state in [ButtonState::Pressed, ButtonState::Released] {
            d.dispatch(
                &tabs,
                b,
                &PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state,
                },
                &mut c,
            );
        }
        d.dispatch(
            &tabs,
            b,
            &PlatformEvent::TextInput {
                text: "abcd".into(),
            },
            &mut c,
        );
        assert_eq!(state.value(), "abcd");
        assert!(
            state.is_focused(),
            "embedded focus must survive reconciliation"
        );
        state.set_selection(2..2);
        d.dispatch(&tabs, b, &PlatformEvent::ArrowLeft, &mut c);
        assert_eq!(selected.get(), 0);
        assert_eq!(state.selection_range(), 1..1);
        d.dispatch(
            &tabs,
            b,
            &PlatformEvent::PointerMoved {
                x: close.origin.x + close.size.width / 2.,
                y: close.origin.y + close.size.height / 2.,
            },
            &mut c,
        );
        for state in [ButtonState::Pressed, ButtonState::Released] {
            d.dispatch(
                &tabs,
                b,
                &PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state,
                },
                &mut c,
            );
        }
        assert!(closed.get());
        assert_eq!(selected.get(), 0);
    }
    #[test]
    fn disabled_tabs_do_not_expose_an_enabled_embedded_control() {
        let selected = State::new(0usize);
        let tabs = Tabs::new(selected.binding())
            .item(0, "Tab")
            .selected_content(TextField::new(State::new(String::new()).binding()))
            .enabled(false);
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut list = DisplayList::new();
        let mut nodes = vec![];
        tabs.paint(
            Rect::new(0., 0., 200., 40.),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                .with_accessibility_nodes(&mut nodes),
        );
        assert!(!nodes.iter().any(|n| n.role == AccessibilityRole::TextField));
    }
}

#[cfg(test)]
mod compact_activation_tests {
    use super::*;
    use crate::{platform::KeyModifiers, state::State, typography::TextMeasurer};
    #[test]
    fn only_a_selected_label_click_activates_editing_not_a_selection_drag_or_close() {
        let selected = State::new(0usize);
        let edits = Rc::new(std::cell::Cell::new(0));
        let closes = Rc::new(std::cell::Cell::new(0));
        let edit = edits.clone();
        let close = closes.clone();
        let tabs = Tabs::new(selected.binding())
            .compact_style()
            .item_width(200.)
            .closable_item(0, "One", move || close.set(close.get() + 1))
            .item(1, "Two")
            .on_selected_activate(move || edit.set(edit.get() + 1));
        let theme = Theme::LIGHT;
        let b = Rect::new(0., 0., 400., 40.);
        let mut text = TextMeasurer::new();
        let mut c = EventContext::new(&theme, &theme.typography, &mut text);
        let mut click = |x: f32, release: f32| {
            tabs.handle_event(
                b,
                &ViewEvent::PointerPressed {
                    position: Point::new(x, 20.),
                    button: PointerButton::Primary,
                },
                &mut c,
            );
            tabs.handle_event(
                b,
                &ViewEvent::PointerReleased {
                    position: Point::new(release, 20.),
                    button: PointerButton::Primary,
                },
                &mut c,
            );
        };
        click(250., 250.);
        assert_eq!(selected.get(), 1);
        assert_eq!(edits.get(), 0);
        click(250., 250.);
        assert_eq!(edits.get(), 1);
        click(250., 290.);
        assert_eq!(edits.get(), 1);
        click(188., 188.);
        assert_eq!(closes.get(), 1);
        assert_eq!(edits.get(), 1);
        drop(click);
        let mut list = crate::draw_command::DisplayList::new();
        let mut nodes = vec![];
        tabs.paint(
            b,
            &mut PaintContext::new(
                &mut list,
                &theme,
                &theme.typography,
                &mut TextMeasurer::new(),
            )
            .with_accessibility_nodes(&mut nodes),
        );
        let target = nodes
            .iter()
            .find(|n| n.role == AccessibilityRole::Tab && n.selected)
            .unwrap()
            .bounds;
        tabs.handle_event(
            b,
            &ViewEvent::KeyboardFocusRequested {
                bounds: Some(target),
            },
            &mut c,
        );
        tabs.handle_event(
            b,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut c,
        );
        assert_eq!(edits.get(), 2);
        tabs.enabled(false).handle_event(
            b,
            &ViewEvent::KeyPressed {
                key: Key::Enter,
                modifiers: KeyModifiers::default(),
            },
            &mut c,
        );
        assert_eq!(edits.get(), 2);
    }
    #[test]
    fn compact_surface_uses_the_same_continuous_curve_on_all_four_edges() {
        let selected = State::new(0usize);
        let tabs = Tabs::new(selected.binding())
            .compact_style()
            .item_width(240.)
            .item(0, "Tab");
        let theme = Theme::LIGHT;
        let points = tabs.indicator_points(&theme, Tabs::height(&tabs, &theme) - tabs.tongue(&theme));
        let w = Tabs::width(&tabs, &theme);
        let h = theme.tabs.height;
        let radius = theme.tabs.radius.resolve(&theme.radius, w, h);
        let shape = crate::continuous_corner::shape(Rect::new(-w / 2., -h / 2., w, h), [radius; 4]);
        let mut expected = vec![];
        shape.for_each_point(
            crate::continuous_corner::polygon_segments(shape.max_radius()),
            |(x, y)| expected.push(Point::new(x, y)),
        );
        assert_eq!(points, expected);
    }
}

#[cfg(test)]
mod decoration_identity_tests {
    use super::*;
    use crate::{draw_command::DisplayList, state::State, typography::TextMeasurer};
    #[test]
    fn standard_tab_identities_follow_values_when_tabs_reorder() {
        let selected = State::new(1);
        let interaction = TabsInteractionState::new();
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut identities = |tabs: Tabs| {
            let mut list = DisplayList::new();
            let mut nodes = Vec::new();
            tabs.paint(
                Rect::new(0.0, 0.0, 640.0, 44.0),
                &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            nodes
                .into_iter()
                .filter(|n| n.role == AccessibilityRole::Tab)
                .map(|n| (n.label, n.identity))
                .collect::<Vec<_>>()
        };
        let old = identities(
            Tabs::with_interaction(selected.binding(), interaction.clone())
                .item(1, "First")
                .item(2, "Second"),
        );
        let new = identities(
            Tabs::with_interaction(selected.binding(), interaction)
                .item(2, "Second")
                .item(1, "First"),
        );
        assert_eq!(old.len(), 2);
        assert!(old.iter().all(|(_, id)| id.is_some()));
        assert_eq!(old[0], new[1]);
        assert_eq!(old[1], new[0]);
    }
}

#[cfg(test)]
mod drag_lifecycle_tests {
    use super::*;
    use crate::{state::State, theme::Theme, typography::TextMeasurer};
    #[test]
    fn removal_cancels_drag_but_retained_identity_preserves_it() {
        let selection = State::new(0usize);
        let interaction = TabsInteractionState::new();
        let view = Tabs::with_interaction(selection.binding(), interaction.clone())
            .item(0, "First")
            .item(1, "Second");
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut cx = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0.0, 0.0, 320.0, 44.0);
        view.handle_event(
            bounds,
            &ViewEvent::PointerPressed {
                position: Point::new(30.0, 12.0),
                button: PointerButton::Primary,
            },
            &mut cx,
        );
        assert!(interaction.selection_motion.is_dragging());
        view.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: vec![interaction.identity],
            },
            &mut cx,
        );
        assert!(interaction.selection_motion.is_dragging());
        view.handle_event(
            bounds,
            &ViewEvent::ReconcileComponents {
                retained: Vec::new(),
            },
            &mut cx,
        );
        assert!(!interaction.selection_motion.is_dragging());
    }
}

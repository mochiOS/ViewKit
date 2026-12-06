use std::cell::RefCell;
use std::rc::Rc;

use crate::accessibility::{AccessibilityNode, AccessibilityRole, TreeItemSemantics};
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::layout::{IntoStackChild, StackAlignment, StackGap, ViewExt};
use crate::theme::{ShadowStyle, Theme};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{
    Button, ButtonInteractionState, HStack, Icon, NotificationBadge, Rectangle, RectangleColor, SymbolName, Text,
    VStack, ZStackAlignment,
};

use super::row_appearance::{RowAppearance, RowLeading, paint_keyboard_focus};

type Callback = Rc<RefCell<Box<dyn FnMut()>>>;

enum SidebarDetail {
    Text(String),
    Badge(NotificationBadge),
}

/// Navigation row sharing selection, hover and inactive-window treatment with
/// ListRow. Optional icons use the existing VK Symbols and common leading slot.
pub struct SidebarItem {
    label: String,
    trailing: Option<SidebarDetail>,
    symbol: Option<SymbolName>,
    leading: Option<Rc<dyn View>>,
    indent: f32,
    reserves_symbol_space: bool,
    wraps_label: bool,
    tree_item: Option<TreeItemSemantics>,
    selected: bool,
    enabled: bool,
    interaction: ButtonInteractionState,
    on_select: Option<Callback>,
}

#[cfg(test)]
mod custom_content_tests {
    use super::*;
    use crate::{geometry::Point, platform::PointerButton, typography::TextMeasurer};

    #[test]
    fn indentation_and_custom_leading_keep_the_whole_navigation_row_clickable() {
        let clicked = Rc::new(std::cell::Cell::new(false));
        let action = clicked.clone();
        let item = SidebarItem::new("Nested item").leading(Text::label("Icon"))
            .indent(80.).on_select(move || action.set(true));
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0., 0., 240., 32.);
        let position = Point::new(2., 16.);
        item.handle_event(bounds, &ViewEvent::PointerPressed { position, button: PointerButton::Primary }, &mut context);
        assert!(!clicked.get());
        item.handle_event(bounds, &ViewEvent::PointerReleased { position, button: PointerButton::Primary }, &mut context);
        assert!(clicked.get());
    }

    #[test]
    fn wrapped_labels_grow_with_text_and_keep_the_full_row_clickable() {
        use crate::{draw_command::{DisplayList, DrawCommand}, view::PaintContext};

        let label = "アクセシビリティ";
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let calls = Rc::new(std::cell::Cell::new(0));
            let callback = calls.clone();
            let item = SidebarItem::new(label)
                .reserve_symbol_space()
                .selected(true)
                .wrap_label()
                .on_select(move || callback.set(callback.get() + 1));
            let mut text = TextMeasurer::new();
            text.set_font_scale(24.0 / 13.0);
            let measure = |item: &SidebarItem, text: &mut TextMeasurer| {
                item.measure(
                    Constraints::loose(Size::new(192.0, f32::INFINITY)),
                    &mut MeasureContext { theme: &theme, typography: &theme.typography, text_measurer: text },
                )
            };
            let size = measure(&item, &mut text);
            assert!(size.height > theme.layout.control_height);
            assert_eq!(
                measure(&SidebarItem::new(label), &mut text).height,
                theme.layout.control_height,
            );
            let bounds = Rect::new(10.0, 20.0, 192.0, size.height);
            let mut display = DisplayList::new();
            let mut nodes = Vec::new();
            item.paint(
                bounds,
                &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes),
            );
            let label = display.commands().iter().find_map(|draw| match draw {
                DrawCommand::DrawText { command } if command.text == label => Some(command.bounds),
                _ => None,
            }).expect("the label must not be ellipsized");
            assert!(label.size.height > theme.layout.control_height);
            assert!(label.origin.x + label.size.width <= bounds.origin.x + bounds.size.width);
            assert!(label.origin.y + label.size.height <= bounds.origin.y + bounds.size.height);
            assert!(nodes.iter().any(|node| node.focusable && node.bounds == bounds));

            let mut events = EventContext::new(&theme, &theme.typography, &mut text);
            let position = Point::new(bounds.origin.x + 2.0, bounds.origin.y + bounds.size.height - 2.0);
            item.handle_event(bounds, &ViewEvent::PointerPressed { position, button: PointerButton::Primary }, &mut events);
            item.handle_event(bounds, &ViewEvent::PointerReleased { position, button: PointerButton::Primary }, &mut events);
            assert_eq!(calls.get(), 1);
        }
    }

    #[test]
    fn labels_that_fit_without_the_icon_wrap_with_the_icon() {
        use crate::draw_command::{DisplayList, DrawCommand};
        use crate::view::PaintContext;

        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let mut text = TextMeasurer::new();
            text.set_font_scale(24.0 / 13.0);
            for (label, symbol) in [
                ("ネットワーク", SymbolName::Network),
                ("セキュリティ", SymbolName::Lock),
            ] {
                let item = SidebarItem::new(label).symbol(symbol).wrap_label();
                let mut measure = MeasureContext {
                    theme: &theme, typography: &theme.typography, text_measurer: &mut text,
                };
                let natural = Text::label(label).weight(500).measure(
                    Constraints::loose(Size::new(f32::INFINITY, f32::INFINITY)), &mut measure,
                );
                let width = natural.width + theme.list.row_padding * 2.0 + theme.spacing.extra_small;
                let measured = item.measure(Constraints::loose(Size::new(width, f32::INFINITY)), &mut measure);

                let bounds = Rect::new(0.0, 0.0, width, measured.height);
                let mut display = DisplayList::new();
                item.paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text));
                let drawn = display.commands().iter().find_map(|draw| match draw {
                    DrawCommand::DrawText { command } if command.text == label => Some(command.bounds),
                    _ => None,
                }).expect("the full label must be drawn");
                let mut measure = MeasureContext {
                    theme: &theme, typography: &theme.typography, text_measurer: &mut text,
                };
                let text_height = Text::label(label).weight(500).measure(
                    Constraints::loose(Size::new(drawn.size.width, f32::INFINITY)), &mut measure,
                ).height;
                assert!(drawn.size.height >= text_height, "truncated navigation label {label}");
            }
        }
    }

    #[test]
    fn tree_rows_keep_stable_focus_and_report_hierarchy_separately_from_selection() {
        use crate::draw_command::DisplayList;

        let bounds = Rect::new(0., 0., 248., 44.);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            let interaction = ButtonInteractionState::new();
            let row = SidebarItem::with_interaction(interaction.clone(), "資料")
                .tree_item(2, Some(true))
                .selected(true)
                .on_select(|| {});
            let mut text = TextMeasurer::new();
            let mut events = EventContext::new(&theme, &theme.typography, &mut text);
            row.handle_event(bounds, &ViewEvent::KeyboardFocusRequested { bounds: Some(bounds) }, &mut events);
            let mut display = DisplayList::new();
            let mut nodes = Vec::new();
            let mut paint = |row: &SidebarItem| {
                nodes.clear();
                row.paint(bounds, &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                    .with_accessibility_nodes(&mut nodes));
                nodes.iter().find(|node| node.role == AccessibilityRole::TreeItem).unwrap().clone()
            };
            let expanded = paint(&row);
            assert_eq!(expanded.label.as_deref(), Some("資料"));
            assert_eq!(expanded.bounds, bounds);
            assert!(expanded.focusable && expanded.focused && expanded.selected);
            assert_eq!(expanded.tree_item, Some(TreeItemSemantics { level: 2, expanded: Some(true) }));

            let collapsed = paint(&SidebarItem::with_interaction(interaction, "資料")
                .tree_item(2, Some(false)).on_select(|| {}));
            assert_eq!(collapsed.identity, expanded.identity);
            assert!(collapsed.focused && !collapsed.selected);
            assert_eq!(collapsed.tree_item.unwrap().expanded, Some(false));

            let leaf = paint(&SidebarItem::new("読書").tree_item(3, None).on_select(|| {}));
            assert_eq!(leaf.tree_item, Some(TreeItemSemantics { level: 3, expanded: None }));
        }
    }

    #[test]
    fn trailing_counts_share_the_navigation_rows_selection_and_hit_area() {
        use crate::{draw_command::{DisplayList, DrawCommand}, view::PaintContext};
        for theme in [Theme::LIGHT, Theme::DARK] {
            let selected = Rc::new(std::cell::Cell::new(false));
            let callback = selected.clone();
            let item = SidebarItem::new("A long mailbox label")
                .symbol(SymbolName::Tray)
                .trailing("42")
                .selected(true)
                .on_select(move || callback.set(true));
            let bounds = Rect::new(0.0, 0.0, 180.0, theme.layout.control_height);
            let mut text = TextMeasurer::new();
            let mut list = DisplayList::new();
            item.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
            assert!(list.commands().iter().any(|command| matches!(command,
                DrawCommand::DrawText { command } if command.text == "42"
                    && command.bounds.origin.x + command.bounds.size.width <= bounds.size.width)));
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            let position = Point::new(bounds.size.width - 2.0, bounds.size.height / 2.0);
            item.handle_event(bounds, &ViewEvent::PointerPressed { position, button: PointerButton::Primary }, &mut context);
            assert!(!selected.get());
            item.handle_event(bounds, &ViewEvent::PointerReleased { position, button: PointerButton::Primary }, &mut context);
            assert!(selected.get());
        }
    }
}

impl SidebarItem {
    /// Describes this navigation row as a tree item for assistive technology.
    /// A root has level 1. Pass no expansion state for a leaf.
    pub fn tree_item(mut self, level: usize, expanded: Option<bool>) -> Self {
        self.tree_item = Some(TreeItemSemantics { level: level.max(1), expanded });
        self
    }

    pub fn new(label: impl Into<String>) -> Self {
        Self::with_interaction(ButtonInteractionState::new(), label)
    }

    /// Reuses state when navigation items are rebuilt by a virtualized view.
    pub fn with_interaction(interaction: ButtonInteractionState, label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            trailing: None,
            symbol: None,
            leading: None,
            indent: 0.0,
            reserves_symbol_space: false,
            wraps_label: false,
            tree_item: None,
            selected: false,
            enabled: true,
            interaction,
            on_select: None,
        }
    }

    pub fn symbol(mut self, symbol: SymbolName) -> Self {
        self.symbol = Some(symbol);
        self.leading = None;
        self
    }

    /// シンボルの代わりに任意の先頭Viewを表示します。行の操作と選択表現は維持します。
    /// 共通のアイコン枠内に自然寸法で中央配置し、隣のシンボル行とラベル位置を揃えます。
    pub fn leading(mut self, content: impl View + 'static) -> Self {
        self.leading = Some(Rc::new(content));
        self.symbol = None;
        self
    }

    /// 階層表示のために行の内容だけを字下げします。選択背景と入力領域は変えません。
    pub fn indent(mut self, width: f32) -> Self {
        self.indent = if width.is_finite() { width.max(0.0) } else { 0.0 };
        self
    }

    /// Aligns labels with neighboring symbol-bearing items even when this
    /// item has no available symbol.
    pub fn reserve_symbol_space(mut self) -> Self {
        self.reserves_symbol_space = true;
        self
    }

    /// Lets the row grow to keep its full label visible at narrow widths and large text sizes.
    pub fn wrap_label(mut self) -> Self {
        self.wraps_label = true;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Adds a trailing count or short detail using the standard secondary text
    /// style. The label keeps its leading alignment and shares the row's full
    /// selection and hit area; an empty detail reserves no additional space.
    pub fn trailing(mut self, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        self.trailing = (!detail.is_empty()).then_some(SidebarDetail::Text(detail));
        self
    }

    /// Displays a passive status indicator and includes its description in the row name.
    pub fn trailing_badge(mut self, badge: NotificationBadge) -> Self {
        self.trailing = Some(SidebarDetail::Badge(badge.accessibility_hidden(true)));
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn interaction(&self) -> &ButtonInteractionState {
        &self.interaction
    }

    pub fn on_select(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_select = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    fn button(&self, theme: &Theme, active: bool) -> Button {
        let appearance = RowAppearance::resolve(theme, self.selected, self.enabled, active);
        let mut content = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::Medium);
        if let Some(leading) = &self.leading {
            content = content.child(RowLeading(Rc::clone(leading)));
        } else if let Some(symbol) = self.symbol {
            content = content.child(
                Icon::new(symbol)
                    .size(theme.layout.compact_icon_size)
                    .color(appearance.leading)
                    .frame(
                        theme.layout.list_leading_size,
                        theme.layout.list_leading_size,
                    ),
            );
        } else if self.reserves_symbol_space {
            content = content.child(
                super::Spacer::new()
                    .into_stack_child()
                    .width(theme.layout.list_leading_size)
                    .flex_grow(0.0)
                    .flex_shrink(0.0),
            );
        }
        content = content.child(
            Text::label(self.label.clone())
                .single_line(!self.wraps_label)
                .accessibility_hidden(true)
                .weight(if self.selected { 600 } else { 500 })
                .color(appearance.foreground)
                .layout()
                .flex_grow(1.0)
                .flex_shrink(1.0),
        );
        let accessible_label = match &self.trailing {
            Some(SidebarDetail::Text(detail)) => {
                content = content.child(
                    Text::caption(detail.clone())
                        .single_line(true)
                        .color(appearance.secondary)
                        .layout()
                        .flex_shrink(0.0),
                );
                self.label.clone()
            }
            Some(SidebarDetail::Badge(badge)) => {
                content = content.child(badge.clone().layout().flex_shrink(0.0));
                format!("{}, {}", self.label, badge.description())
            }
            None => self.label.clone(),
        };
        let label_inset = if self.wraps_label { theme.spacing.extra_small } else { 0.0 };
        let mut button = Button::with_interaction(self.interaction.clone())
            .content_padding(false)
            .content(super::Padding::from_insets(crate::edge_insets::EdgeInsets::new(
                label_inset,
                theme.list.row_padding,
                label_inset,
                theme.list.row_padding + self.indent,
            )).content(content))
            .style(appearance.button_style())
            .enabled(self.enabled)
            .shadow(ShadowStyle::None)
            .focus_ring(false)
            .alignment(ZStackAlignment::Leading)
            .radius(theme.button.radius)
            .accessibility_role(AccessibilityRole::Button)
            .accessibility_label(accessible_label)
            .accessibility_selected(self.selected);
        if let Some(tree_item) = self.tree_item {
            button = button.accessibility_tree_item(tree_item);
        }
        if let Some(on_select) = &self.on_select {
            let on_select = Rc::clone(on_select);
            button = button.on_click(move || (on_select.borrow_mut())());
        }
        button
    }
}

impl View for SidebarItem {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let measured = self
            .button(context.theme, true)
            .measure(constraints, context);
        let minimum_height = context.theme.layout.control_height;
        let height = if self.wraps_label || matches!(self.trailing, Some(SidebarDetail::Badge(_))) {
            measured.height.max(minimum_height)
        } else {
            minimum_height
        };
        constraints.constrain(Size::new(measured.width, height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let button = self.button(context.theme, context.window_active());
        if !context.window_active() {
            button.cancel_tracking();
        }
        button.paint(bounds, context);
        let radius = context.theme.button.radius.resolve(
            &context.theme.radius,
            bounds.size.width,
            bounds.size.height,
        );
        paint_keyboard_focus(
            bounds,
            [radius; 4],
            &self.interaction,
            self.enabled,
            context,
        );
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let button = self.button(context.theme, true);
        if matches!(event, ViewEvent::FocusChanged { focused: false }) {
            button.cancel_tracking();
            context.request_redraw_in(bounds);
        }
        button.handle_event(bounds, event, context)
    }
}

/// A caption followed by standard sidebar navigation items.
pub struct SidebarSection {
    content: VStack,
}

impl SidebarSection {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            content: VStack::new()
                .alignment(StackAlignment::Stretch)
                .gap(StackGap::ExtraSmall)
                .child(Text::caption(title.into()).color(Theme::current().colors.text_secondary)),
        }
    }

    pub fn item(mut self, item: SidebarItem) -> Self {
        self.content = std::mem::take(&mut self.content).child(item);
        self
    }
}

impl View for SidebarSection {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.content.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.content.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.content.handle_event(bounds, event, context)
    }
}

/// A standard mochiOS navigation surface.
///
/// `Sidebar` owns the sidebar background and content insets so applications do
/// not need to reproduce those details. `NavigationSplitView` remains useful
/// when the sidebar and detail should be arranged as a desktop split view.
pub struct Sidebar<Content> {
    content: Content,
}

impl<Content> Sidebar<Content> {
    pub const fn new(content: Content) -> Self {
        Self { content }
    }

    fn content_bounds(bounds: Rect, horizontal: f32, vertical: f32) -> Rect {
        Rect::new(
            bounds.origin.x + horizontal,
            bounds.origin.y + vertical,
            (bounds.size.width - horizontal * 2.0).max(0.0),
            (bounds.size.height - vertical * 2.0).max(0.0),
        )
    }
}

impl<Content: View> View for Sidebar<Content> {
    fn stack_flex_shrink(&self) -> f32 {
        0.0
    }

    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let horizontal = context.theme.spacing.medium;
        let vertical = context.theme.spacing.large;
        let content = self.content.measure(
            Constraints::loose(Size::new(
                (context.theme.layout.navigation_sidebar_width - horizontal * 2.0).max(0.0),
                (constraints.maximum.height - vertical * 2.0).max(0.0),
            )),
            context,
        );

        constraints.constrain(Size::new(
            context.theme.layout.navigation_sidebar_width,
            content.height + vertical * 2.0,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        context.record_accessibility(AccessibilityNode::new(
            AccessibilityRole::Navigation,
            bounds,
        ));
        Rectangle::new()
            .color(RectangleColor::SubtleSurface)
            .paint(bounds, context);
        self.content.paint(
            Self::content_bounds(
                bounds,
                context.theme.spacing.medium,
                context.theme.spacing.large,
            ),
            context,
        );
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.content.handle_event(
            Self::content_bounds(
                bounds,
                context.theme.spacing.medium,
                context.theme.spacing.large,
            ),
            event,
            context,
        )
    }
}

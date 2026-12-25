//! リストコンポーネント

use super::row_appearance::{RowAppearance, RowLeading, paint_keyboard_focus};
use crate::draw_command::DrawCommand;
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::layout::{
    IntoStackChildren, StackAlignment, StackChild, StackDirection, StackDistribution, StackGap,
    ViewExt, handle_stack_event, layout_stack, measure_stack,
};
use crate::theme::{CornerRadius, ShadowStyle, Theme};
use crate::view::{Constraints, MeasureContext, PaintContext, View};
use std::cell::RefCell;
use std::rc::Rc;

use super::{
    Avatar, Button, ButtonInteractionState, Ellipse, EllipseColor, HStack, Icon, Padding,
    SymbolName, Text, VStack, ZStackAlignment,
};
use crate::accessibility::{AccessibilityNode, AccessibilityRole};

type Callback = Rc<RefCell<Box<dyn FnMut()>>>;

/// A standard edge-to-edge collection of list rows. Adjacent rows join with
/// square inner corners; only the first and last rows retain outer corners.
pub struct List {
    children: Vec<StackChild>,
}

impl List {
    pub const fn new() -> Self {
        Self {
            children: Vec::new(),
        }
    }

    pub fn row<Row: IntoStackChildren>(mut self, row: Row) -> Self {
        self.children.extend(row.into_stack_children());
        self
    }

    pub fn rows<Row: IntoStackChildren>(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        for row in rows {
            self.children.extend(row.into_stack_children());
        }
        self
    }
}

impl Default for List {
    fn default() -> Self {
        Self::new()
    }
}

impl View for List {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        measure_stack(
            StackDirection::Vertical,
            &self.children,
            StackGap::None,
            constraints,
            context,
        )
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        context.record_accessibility(AccessibilityNode::new(AccessibilityRole::List, bounds));
        let regions = layout_stack(
            StackDirection::Vertical,
            &self.children,
            bounds,
            StackGap::None,
            StackAlignment::Stretch,
            StackDistribution::Start,
            context.theme,
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            },
        );
        let count = self.children.len();
        for (index, (child, region)) in self.children.iter().zip(regions).enumerate() {
            context.with_list_row_edges(index == 0, index + 1 == count, |context| {
                child.paint(region, context);
            });
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        handle_stack_event(
            StackDirection::Vertical,
            &self.children,
            bounds,
            StackGap::None,
            StackAlignment::Stretch,
            StackDistribution::Start,
            event,
            context,
        )
    }
}

pub struct ListRow {
    density: crate::theme::RowDensity,
    title: String,
    custom_content: Option<Rc<dyn View>>,
    subtitle: Option<String>,
    single_line: bool,
    trailing: Option<String>,

    selected: bool,
    enabled: bool,

    interaction: ButtonInteractionState,
    on_select: Option<Callback>,
    icon: Option<SymbolName>,
    leading_avatar: Option<String>,
    leading_view: Option<Rc<dyn View>>,
    artwork_size: Option<f32>,
    trailing_symbol: Option<SymbolName>,
    status_marker: bool,
    edges: Option<(bool, bool)>,
}

impl ListRow {
    /// Uses the shared compact, desktop, or touch row metrics. Text remains
    /// intrinsically sized, so larger fonts and subtitles are never clipped.
    pub fn density(mut self, density: crate::theme::RowDensity) -> Self {
        self.density = density;
        self
    }

    pub fn new(title: impl Into<String>) -> Self {
        Self::with_interaction(ButtonInteractionState::new(), title)
    }

    /// Reuses interaction state when a virtualized list reconstructs its rows.
    pub fn with_interaction(interaction: ButtonInteractionState, title: impl Into<String>) -> Self {
        Self {
            density: crate::theme::RowDensity::Regular,
            title: title.into(),
            custom_content: None,
            subtitle: None,
            single_line: false,
            trailing: None,

            selected: false,
            enabled: true,

            interaction,
            on_select: None,
            icon: None,
            leading_avatar: None,
            leading_view: None,
            artwork_size: None,
            trailing_symbol: None,
            status_marker: false,
            edges: None,
        }
    }

    /// Declares logical neighbors for rows painted outside `List`, for example
    /// in a virtualized collection. Count offscreen and filtered-in rows too.
    pub fn adjacent_rows(mut self, before: bool, after: bool) -> Self {
        self.edges = Some((!before, !after));
        self
    }

    /// 行の内部を任意の標準Viewで構成します。選択・ホバー・角丸・入力判定は
    /// ListRowが管理し、内容には行の前景色が継承されます。
    pub fn content(mut self, content: impl View + 'static) -> Self {
        self.custom_content = Some(Rc::new(content));
        self
    }

    /// Keeps the title and subtitle to one truncated line each. The default
    /// continues to wrap; use this for compact lists of long names or URLs.
    pub fn single_line(mut self, single_line: bool) -> Self {
        self.single_line = single_line;
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn trailing(mut self, trailing: impl Into<String>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn icon(mut self, icon: SymbolName) -> Self {
        self.icon = Some(icon);
        self.leading_avatar = None;
        self.leading_view = None;
        self
    }

    pub fn leading_avatar(mut self, initials: impl Into<String>) -> Self {
        self.leading_avatar = Some(initials.into());
        self.icon = None;
        self.leading_view = None;
        self
    }

    /// Sets the square slot for custom leading artwork.
    pub fn artwork_size(mut self, side: f32) -> Self {
        self.artwork_size = Some(side);
        self
    }

    /// 実画像などを標準の先頭アイコン領域に配置します。
    /// 寸法・余白・ラベル配置はListRowが管理します。
    pub fn leading_view(mut self, view: impl View + 'static) -> Self {
        self.leading_view = Some(Rc::new(view));
        self.icon = None;
        self.leading_avatar = None;
        self
    }

    /// 行末に標準寸法と前景色のシンボルを表示します。
    pub fn trailing_symbol(mut self, symbol: SymbolName) -> Self {
        self.trailing_symbol = Some(symbol);
        self
    }

    pub fn status_marker(mut self, visible: bool) -> Self {
        self.status_marker = visible;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn on_select(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_select = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    pub fn interaction(&self) -> &ButtonInteractionState {
        &self.interaction
    }

    fn content_view(&self, theme: &Theme, appearance: RowAppearance) -> Padding<HStack> {
        let mut title_row = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::Small)
            .child(
                Text::label(self.title.clone()).single_line(self.single_line)
                    .accessibility_hidden(true)
                    .color(appearance.foreground)
                    .weight(if self.selected { 600 } else { 500 })
                    .layout()
                    .flex_grow(1.0)
                    .flex_shrink(1.0),
            );

        if let Some(trailing) = self.trailing.as_ref() {
            title_row = title_row.child(
                Text::caption(trailing.clone())
                    .color(appearance.secondary)
                    .layout()
                    .flex_shrink(1.0),
            );
        }

        let mut labels = VStack::new()
            .alignment(StackAlignment::Stretch)
            .gap(StackGap::ExtraSmall)
            .child(title_row);

        if self.subtitle.is_some() || self.status_marker {
            let mut subtitle_row = HStack::new()
                .alignment(StackAlignment::Center)
                .gap(StackGap::Small);

            if let Some(subtitle) = self.subtitle.as_ref() {
                subtitle_row = subtitle_row.child(
                    Text::caption(subtitle.clone()).single_line(self.single_line)
                        .color(appearance.secondary)
                        .layout()
                        .flex_grow(1.0),
                );
            } else {
                subtitle_row = subtitle_row.child(super::Spacer::new());
            }

            if self.status_marker {
                subtitle_row = subtitle_row.child(
                    Ellipse::new()
                        .color(EllipseColor::Custom(theme.list.status_marker))
                        .frame(
                            theme.layout.status_marker_size,
                            theme.layout.status_marker_size,
                        ),
                );
            }

            labels = labels.child(subtitle_row);
        }

        let mut row = HStack::new()
            .alignment(StackAlignment::Center)
            .gap(StackGap::Medium);

        if let Some(leading) = self.leading_view.as_ref() {
            let side = self.artwork_size.unwrap_or(theme.layout.list_leading_size);
            row = row.child(RowLeading(Rc::clone(leading)).frame(side, side));
        } else if let Some(initials) = self.leading_avatar.as_ref() {
            row = row.child(Avatar::new(initials.clone()));
        } else if let Some(icon) = self.icon {
            row = row.child(
                Icon::new(icon)
                    .size(theme.layout.compact_icon_size)
                    .color(appearance.leading)
                    .frame(
                        theme.layout.list_leading_size,
                        theme.layout.list_leading_size,
                    ),
            );
        }

        row = row.child(labels.layout().flex_grow(1.0));

        if let Some(symbol) = self.trailing_symbol {
            row = row.child(
                Icon::new(symbol)
                    .size(theme.layout.compact_icon_size)
                    .color(appearance.secondary),
            );
        }

        let horizontal = self.density.padding(theme.list.row_padding);
        let vertical = match theme.design_system {
            crate::theme::DesignSystem::Omochi => self.density.padding(theme.spacing.extra_small),
            crate::theme::DesignSystem::Material3Expressive => horizontal,
        };
        Padding::symmetric(horizontal, vertical).content(row)
    }

    fn button(&self, theme: &Theme, active: bool) -> Button {
        let appearance = RowAppearance::resolve(theme, self.selected, self.enabled, active);
        let mut button = Button::with_interaction(self.interaction.clone())
            .content_padding(false)
            .style(appearance.button_style())
            .shadow(ShadowStyle::None)
            .focus_ring(false)
            .alignment(ZStackAlignment::Leading)
            .enabled(self.enabled);
        button = if let Some(content) = &self.custom_content {
            button.content(Rc::clone(content))
        } else {
            button.content(self.content_view(theme, appearance))
        };

        button = button
            .accessibility_role(AccessibilityRole::ListItem)
            .accessibility_label(self.title.clone())
            .accessibility_selected(self.selected);

        if let Some(on_select) = self.on_select.as_ref() {
            let on_select = Rc::clone(on_select);
            button = button.on_click(move || {
                (on_select.borrow_mut())();
            });
        }

        button
    }
}

impl View for ListRow {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let measured = self
            .button(context.theme, true)
            .measure(constraints, context);
        constraints.constrain(Size::new(
            measured.width,
            measured.height.max(self.density.minimum_height(context.theme.layout.list_row_height)),
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let button = self.button(context.theme, context.window_active());
        if !context.window_active() {
            button.cancel_tracking();
        }
        let radius = context.inherited_corner_radius().unwrap_or_else(|| {
            context.theme.button.radius.resolve(
                &context.theme.radius,
                bounds.size.width,
                bounds.size.height,
            )
        });
        let mut focus_radii = [radius; 4];
        if let Some((first, last)) = self
            .edges
            .or_else(|| context.list_row_edges())
            .filter(|edges| *edges != (true, true))
        {
            focus_radii = [
                if first { radius } else { 0.0 },
                if first { radius } else { 0.0 },
                if last { radius } else { 0.0 },
                if last { radius } else { 0.0 },
            ];
            context
                .display_list
                .push(DrawCommand::PushRoundedCornersClip {
                    rect: bounds,
                    radii: [
                        if first { radius } else { 0.0 },
                        if first { radius } else { 0.0 },
                        if last { radius } else { 0.0 },
                        if last { radius } else { 0.0 },
                    ],
                });
            button.radius(CornerRadius::None).paint(bounds, context);
            context.display_list.push(DrawCommand::PopClip);
        } else {
            button.paint(bounds, context);
        }
        paint_keyboard_focus(
            bounds,
            focus_radii,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::typography::{TextMeasurer, Typography};

    #[test]
    fn leading_artwork_uses_standard_row_metrics_and_remains_a_row_click_target() {
        struct Artwork(Rc<RefCell<Vec<Rect>>>);
        impl View for Artwork {
            fn measure(&self, c: Constraints, _: &mut MeasureContext<'_>) -> Size {
                c.constrain(Size::new(512.0, 512.0))
            }
            fn paint(&self, bounds: Rect, _: &mut PaintContext<'_>) {
                self.0.borrow_mut().push(bounds);
            }
        }
        for mut theme in [Theme::LIGHT, Theme::DARK] {
            theme.layout.list_leading_size = 40.0;
            theme.list.row_padding = 13.0;
            let artwork = Rc::new(RefCell::new(Vec::new()));
            let clicked = Rc::new(std::cell::Cell::new(false));
            let selected = clicked.clone();
            let row = ListRow::new("Application")
                .leading_view(Artwork(artwork.clone()))
                .subtitle("Purpose and developer")
                .trailing_symbol(SymbolName::ChevronRight)
                .selected(true)
                .on_select(move || selected.set(true));
            let bounds = Rect::new(20.0, 30.0, 360.0, 90.0);
            let mut commands = DisplayList::new();
            let mut text = TextMeasurer::new();
            row.paint(
                bounds,
                &mut PaintContext::new(&mut commands, &theme, &theme.typography, &mut text),
            );
            let actual = artwork.borrow()[0];
            assert_eq!(actual.size, Size::new(40.0, 40.0));
            assert_eq!(actual.origin.x, bounds.origin.x + theme.list.row_padding);
            assert!(commands.commands().iter().any(|command| matches!(command,
                DrawCommand::DrawText { command } if command.text == "Application"
                    && command.bounds.origin.x >= actual.origin.x + actual.size.width
                    && command.color == theme.list.selected_foreground)));
            let position = crate::geometry::Point::new(
                actual.origin.x + actual.size.width * 0.5,
                actual.origin.y + actual.size.height * 0.5,
            );
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            for event in [
                ViewEvent::PointerPressed {
                    position,
                    button: crate::platform::PointerButton::Primary,
                },
                ViewEvent::PointerReleased {
                    position,
                    button: crate::platform::PointerButton::Primary,
                },
            ] {
                row.handle_event(bounds, &event, &mut context);
            }
            assert!(clicked.get());
        }
    }

    #[test]
    fn custom_row_content_inherits_selection_colour_and_keeps_native_clicks() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let clicked = Rc::new(std::cell::Cell::new(false));
            let callback = clicked.clone();
            let row = ListRow::new("Accessible title").selected(true)
                .content(Text::label("Custom columns"))
                .on_select(move || callback.set(true));
            let bounds = Rect::new(0., 0., 240., 32.);
            let mut list = DisplayList::new();
            let mut text = TextMeasurer::new();
            row.paint(bounds, &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text));
            assert!(list.commands().iter().any(|command| matches!(command,
                DrawCommand::DrawText { command } if command.text == "Custom columns"
                    && command.color == theme.list.selected_foreground)));
            let mut context = EventContext::new(&theme, &theme.typography, &mut text);
            let point = crate::geometry::Point::new(4., 16.);
            row.handle_event(bounds, &ViewEvent::PointerPressed { position: point, button: crate::platform::PointerButton::Primary }, &mut context);
            assert!(!clicked.get());
            row.handle_event(bounds, &ViewEvent::PointerReleased { position: point, button: crate::platform::PointerButton::Primary }, &mut context);
            assert!(clicked.get());
        }
    }

    #[test]
    fn connected_rows_keep_only_the_outer_corners_in_both_themes() {
        for theme in [&Theme::LIGHT, &Theme::DARK] {
            let mut commands = DisplayList::new();
            let mut measurer = TextMeasurer::new();
            let mut context =
                PaintContext::new(&mut commands, theme, &Typography::DEFAULT, &mut measurer);
            let list = List::new()
                .row(ListRow::new("First").selected(true))
                .row(ListRow::new("Middle"))
                .row(ListRow::new("Last").enabled(false));
            let bounds = Rect::new(10.0, 20.0, 240.0, 180.0);
            list.paint(bounds, &mut context);
            assert_eq!(context.list_row_edges(), None);
            let radius = theme.button.radius.resolve(&theme.radius, 240.0, 48.0);
            let clips: Vec<_> = commands
                .commands()
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::PushRoundedCornersClip { rect, radii } => Some((*rect, *radii)),
                    _ => None,
                })
                .collect();
            assert_eq!(clips.len(), 3);
            assert_eq!(clips[0].1, [radius, radius, 0.0, 0.0]);
            assert_eq!(clips[1].1, [0.0; 4]);
            assert_eq!(clips[2].1, [0.0, 0.0, radius, radius]);
            assert_eq!(
                clips[0].0.origin.y + clips[0].0.size.height,
                clips[1].0.origin.y
            );
            assert_eq!(
                clips[1].0.origin.y + clips[1].0.size.height,
                clips[2].0.origin.y
            );
        }
    }

    #[test]
    fn single_row_presentation_and_parent_group_context_are_preserved() {
        let mut commands = DisplayList::new();
        let mut measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut commands,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut measurer,
        );
        context.with_list_row_edges(false, false, |context| {
            List::new()
                .row(ListRow::new("Only").selected(true))
                .paint(Rect::new(0.0, 0.0, 240.0, 48.0), context);
            assert_eq!(context.list_row_edges(), Some((false, false)));
        });
        assert_eq!(context.list_row_edges(), None);
        assert!(
            !commands
                .commands()
                .iter()
                .any(|command| matches!(command, DrawCommand::PushRoundedCornersClip { .. }))
        );
        assert!(commands.commands().iter().any(|command| matches!(
            command, DrawCommand::FillRoundedRect { radius, .. } if *radius > 0.0
        )));
    }
}

#[cfg(test)]
mod compact_text_tests {
    use super::*;
    use crate::{theme::Theme,typography::TextMeasurer};
    #[test]
    fn compact_rows_truncate_long_names_without_changing_default_wrapping() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let title="A very long saved document title that must stay within the row";
            let subtitle="https://example.org/a/very/long/document/address";
            let mut text=TextMeasurer::new();
            let mut context=MeasureContext {theme:&theme,typography:&theme.typography,text_measurer:&mut text};
            let constraints=Constraints::loose(Size::new(140.,1000.));
            let wrapped=ListRow::new(title).subtitle(subtitle).measure(constraints,&mut context);
            let compact=ListRow::new(title).subtitle(subtitle).single_line(true).measure(constraints,&mut context);
            assert!(compact.height<wrapped.height);assert!(compact.width<=140.);
        }
    }
}

#[cfg(test)]
mod density_tests {
    use super::*;
    use crate::{theme::RowDensity, typography::TextMeasurer};
    #[test]
    fn row_densities_grow_for_content_and_accessibility_text() {
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut cx = MeasureContext {
            theme: &theme,
            typography: &theme.typography,
            text_measurer: &mut text,
        };
        let measure = |density, cx: &mut MeasureContext<'_>| {
            ListRow::new("Document")
                .density(density)
                .measure(Constraints::loose(Size::new(300., 1000.)), cx)
                .height
        };
        let compact = measure(RowDensity::Compact, &mut cx);
        let regular = measure(RowDensity::Regular, &mut cx);
        let touch = measure(RowDensity::Touch, &mut cx);
        assert!(compact < regular && regular < touch);
        cx.text_measurer.set_font_scale(2.);
        let long = ListRow::new("Long document name with multiple lines")
            .subtitle("Additional information which must remain visible")
            .density(RowDensity::Compact)
            .measure(Constraints::loose(Size::new(140., 1000.)), &mut cx);
        assert!(long.height > touch);
    }
}

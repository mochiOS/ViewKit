use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::layout::{StackAlignment, StackGap, ViewExt};
use crate::theme::Theme;
use crate::typography::TextAlignment;
use crate::view::{Constraints, MeasureContext, PaintContext, View};
use std::borrow::Cow;
use std::rc::Rc;

use super::{Divider, HStack, Padding, Surface, Text, TextTone, VStack};

/// A visible column with an application-defined index and a relative width.
#[derive(Clone)]
pub struct DataTableColumn {
    index: usize,
    title: Cow<'static, str>,
    weight: f32,
    alignment: TextAlignment,
}

impl DataTableColumn {
    pub fn new(index: usize, title: impl Into<Cow<'static, str>>, weight: f32) -> Self {
        Self {
            index,
            title: title.into(),
            weight,
            alignment: TextAlignment::Start,
        }
    }

    pub fn alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}

/// The same column layout is used for headings and scrollable rows.
#[derive(Clone)]
pub struct DataTableColumns {
    columns: Rc<[DataTableColumn]>,
}

impl DataTableColumns {
    pub fn new(columns: impl IntoIterator<Item = DataTableColumn>) -> Self {
        Self {
            columns: columns.into_iter()
                .filter(|column| column.weight.is_finite() && column.weight > 0.0)
                .collect(),
        }
    }

    pub fn row(
        &self,
        width: f32,
        theme: &Theme,
        mut cell: impl FnMut(usize, TextAlignment) -> Box<dyn View>,
    ) -> HStack {
        self.layout(width, theme, |column| cell(column.index, column.alignment))
    }

    fn layout(
        &self,
        width: f32,
        theme: &Theme,
        mut cell: impl FnMut(&DataTableColumn) -> Box<dyn View>,
    ) -> HStack {
        // Scroll overlays its thumb. Both the header and cells reserve its gutter.
        let gutter = theme.scrollbar.thickness + theme.scrollbar.inset * 2.0;
        let width = (width - gutter).max(0.0);
        let weight_sum: f64 = self.columns.iter().map(|column| f64::from(column.weight)).sum();
        let inset = theme.list.row_padding;
        let mut row = HStack::new().alignment(StackAlignment::Center).gap(StackGap::None);
        for column in self.columns.iter() {
            let column_width = (f64::from(width) * f64::from(column.weight) / weight_sum) as f32;
            row = row.child(
                Padding::symmetric(inset.min(column_width / 2.0), 0.0)
                    .content(cell(column))
                    .width(column_width),
            );
        }
        row
    }
}

/// A table with a pinned header and an application-supplied body. The body can
/// keep its existing selection model and create only the currently visible rows.
pub struct DataTable {
    label: String,
    content: VStack,
}

impl DataTable {
    pub fn new(label: impl Into<String>, columns: DataTableColumns, rows: impl View + 'static) -> Self {
        let header = Surface::sidebar().content(DataTableHeader(columns));
        Self {
            label: label.into(),
            content: VStack::new()
                .alignment(StackAlignment::Stretch)
                .gap(StackGap::None)
                .child(header.layout().flex_shrink(0.0))
                .child(Divider::new())
                .child(rows.layout().flex_grow(1.0)),
        }
    }
}

impl View for DataTable {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.content.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::Table, bounds);
        node.label = Some(self.label.clone());
        context.record_accessibility(node);
        self.content.paint(bounds, context);
    }

    fn handle_event(&self, bounds: Rect, event: &ViewEvent, context: &mut EventContext<'_>) -> EventResult {
        self.content.handle_event(bounds, event, context)
    }
}

struct DataTableHeader(DataTableColumns);

impl View for DataTableHeader {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let theme = context.theme;
        constraints.constrain(Size::new(constraints.maximum.width, theme.controls.small_height + theme.spacing.small))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.0.layout(bounds.size.width, context.theme, |column| {
            Box::new(HeaderCell { title: column.title.clone(), alignment: column.alignment })
        }).paint(bounds, context);
    }
}

struct HeaderCell {
    title: Cow<'static, str>,
    alignment: TextAlignment,
}

impl View for HeaderCell {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.text().measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let mut node = AccessibilityNode::new(AccessibilityRole::TableColumnHeader, bounds);
        node.label = Some(self.title.to_string());
        context.record_accessibility(node);
        self.text().paint(bounds, context);
    }
}

impl HeaderCell {
    fn text(&self) -> Text {
        Text::caption(self.title.as_ref())
            .single_line(true)
            .tone(TextTone::Secondary)
            .alignment(self.alignment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::typography::TextMeasurer;

    struct BodyCell(usize);

    impl View for BodyCell {
        fn measure(&self, constraints: Constraints, _: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(0.0, 24.0))
        }

        fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
            let mut node = AccessibilityNode::new(AccessibilityRole::StaticText, bounds);
            node.label = Some(self.0.to_string());
            context.record_accessibility(node);
        }
    }

    #[test]
    fn headings_share_column_bounds_with_body_in_both_material_appearances() {
        let columns = DataTableColumns::new([
            DataTableColumn::new(2, "Name", 4.0),
            DataTableColumn::new(5, "Count", 1.0).alignment(TextAlignment::End),
        ]);
        for theme in [Theme::MATERIAL_LIGHT, Theme::MATERIAL_DARK] {
            for width in [200.0, 640.0] {
                let mut display = DisplayList::new();
                let mut nodes = Vec::new();
                let mut text = TextMeasurer::new();
                let body = columns.row(width, &theme, |index, _| Box::new(BodyCell(index)));
                DataTable::new("Processes", columns.clone(), body).paint(
                    Rect::new(7.0, 11.0, width, 120.0),
                    &mut PaintContext::new(&mut display, &theme, &theme.typography, &mut text)
                        .with_accessibility_nodes(&mut nodes),
                );
                assert_eq!(nodes[0].role, AccessibilityRole::Table);
                assert_eq!(nodes[0].label.as_deref(), Some("Processes"));
                let headers: Vec<_> = nodes.iter()
                    .filter(|node| node.role == AccessibilityRole::TableColumnHeader)
                    .collect();
                assert_eq!(headers.len(), 2);
                for (header, index) in headers.iter().zip(["2", "5"]) {
                    let cell = nodes.iter().find(|node| node.label.as_deref() == Some(index)).unwrap();
                    assert_eq!(header.bounds.origin.x, cell.bounds.origin.x);
                    assert_eq!(header.bounds.size.width, cell.bounds.size.width);
                    assert!(header.bounds.origin.y < cell.bounds.origin.y);
                }
                let end = headers[1].bounds.origin.x + headers[1].bounds.size.width;
                assert!(end <= 7.0 + width - theme.scrollbar.thickness);
            }
        }
    }
}

//! Standard settings-page composition.

use crate::event::{EventContext, EventResult, ViewEvent};
use crate::geometry::{Rect, Size};
use crate::layout::{
    IntoStackChild, IntoStackChildren, StackAlignment, StackChild, StackDirection,
    StackDistribution, StackGap, handle_stack_event, layout_stack, measure_stack, paint_stack,
};
use crate::typography::{TextAlignment, TextRole};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

use super::{FormSections, PageHeader, Rectangle, RectangleColor, Text, TextTone, VStack};
use crate::theme::CornerRadius;

/// A page header followed by a centered, standard-width settings form.
pub struct SettingsPage<Content> {
    title: String,
    subtitle: Option<String>,
    content: Content,
}

impl<Content> SettingsPage<Content> {
    pub fn new(title: impl Into<String>, content: Content) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            content,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        let subtitle = subtitle.into();
        self.subtitle = (!subtitle.is_empty()).then_some(subtitle);
        self
    }

    fn header(&self) -> PageHeader {
        let header = PageHeader::new(self.title.clone());
        match &self.subtitle {
            Some(subtitle) => header.subtitle(subtitle.clone()),
            None => header,
        }
    }

    fn form_bounds(bounds: Rect, header_height: f32, gap: f32, form_width: f32) -> Rect {
        let width = bounds.size.width.min(form_width).max(0.0);
        Rect::new(
            bounds.origin.x + (bounds.size.width - width).max(0.0) / 2.0,
            bounds.origin.y + header_height + gap,
            width,
            (bounds.size.height - header_height - gap).max(0.0),
        )
    }
}

impl SettingsPage<FormSections> {
    /// Starts a standard settings form. Sections can then be appended without
    /// manually composing `FormSections` or repeating the section spacing.
    ///
    /// ```ignore
    /// SettingsPage::form("General")
    ///     .subtitle("Device, language, region, date, and system information")
    ///     .section(
    ///         SettingsSection::new("Language & Region")
    ///             .row(SettingsRow::new("Language", language_picker)
    ///                 .description("Primary system language")),
    ///     )
    /// ```
    pub fn form(title: impl Into<String>) -> Self {
        Self::new(title, FormSections::new())
    }

    pub fn section<Section: IntoStackChildren>(mut self, section: Section) -> Self {
        self.content = std::mem::take(&mut self.content).section(section);
        self
    }

    pub fn sections<Section: IntoStackChildren>(
        mut self,
        sections: impl IntoIterator<Item = Section>,
    ) -> Self {
        for section in sections {
            self.content = std::mem::take(&mut self.content).section(section);
        }
        self
    }
}

impl<Content: View> View for SettingsPage<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let header = self.header().measure(constraints, context);
        let form = self.content.measure(
            Constraints::loose(Size::new(
                constraints
                    .maximum
                    .width
                    .min(context.theme.layout.form_width),
                constraints.maximum.height,
            )),
            context,
        );
        constraints.constrain(Size::new(
            header.width.max(form.width),
            header.height + context.theme.layout.section_gap + form.height,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let header_height = {
            let mut measure = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            };
            self.header()
                .measure(Constraints::loose(bounds.size), &mut measure)
                .height
        };
        self.header().paint(
            Rect::new(
                bounds.origin.x,
                bounds.origin.y,
                bounds.size.width,
                header_height,
            ),
            context,
        );
        self.content.paint(
            Self::form_bounds(
                bounds,
                header_height,
                context.theme.layout.section_gap,
                context.theme.layout.form_width,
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
        let header_height = {
            let mut measure = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            };
            self.header()
                .measure(Constraints::loose(bounds.size), &mut measure)
                .height
        };
        self.content.handle_event(
            Self::form_bounds(
                bounds,
                header_height,
                context.theme.layout.section_gap,
                context.theme.layout.form_width,
            ),
            event,
            context,
        )
    }
}

/// A titled group of settings rows. The default presentation uses whitespace;
/// `grouped()` opts into one inset surface with separators.
pub struct SettingsSection {
    title: String,
    rows: Vec<StackChild>,
    grouped: bool,
}

impl SettingsSection {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
            grouped: false,
        }
    }

    /// Places related rows on one inset surface with quiet separators.
    /// Existing ungrouped forms retain their original presentation.
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    pub fn row<Row: IntoStackChild>(mut self, row: Row) -> Self {
        self.rows.push(row.into_stack_child());
        self
    }

    pub fn rows<Row: IntoStackChild>(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        self.rows
            .extend(rows.into_iter().map(IntoStackChild::into_stack_child));
        self
    }

    fn title(&self) -> Text {
        Text::styled(self.title.clone(), TextRole::Label)
            .weight(600)
            .tone(TextTone::Secondary)
    }

    fn inset(&self, theme: &crate::theme::Theme) -> f32 {
        if self.grouped {
            theme.spacing.large
        } else {
            0.0
        }
    }
}

impl View for SettingsSection {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let inset = self.inset(context.theme);
        let inner = Constraints::loose(Size::new(
            (constraints.maximum.width - inset * 2.0).max(0.0),
            constraints.maximum.height,
        ));
        let title = self.title().measure(inner, context);
        let rows = measure_stack(
            StackDirection::Vertical,
            &self.rows,
            StackGap::None,
            inner,
            context,
        );
        constraints.constrain(Size::new(
            title.width.max(rows.width) + inset * 2.0,
            title.height + context.theme.spacing.small + rows.height,
        ))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let title_height = {
            let mut measure = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            };
            self.title()
                .measure(
                    Constraints::loose(Size::new(
                        (bounds.size.width - self.inset(context.theme) * 2.0).max(0.0),
                        bounds.size.height,
                    )),
                    &mut measure,
                )
                .height
        };
        self.title().paint(
            Rect::new(
                bounds.origin.x + self.inset(context.theme),
                bounds.origin.y,
                (bounds.size.width - self.inset(context.theme) * 2.0).max(0.0),
                title_height,
            ),
            context,
        );
        let rows_y = bounds.origin.y + title_height + context.theme.spacing.small;
        let inset = self.inset(context.theme);
        if self.grouped {
            Rectangle::new()
                .color(RectangleColor::Surface)
                .radius(CornerRadius::Medium)
                .paint(
                    Rect::new(
                        bounds.origin.x,
                        rows_y,
                        bounds.size.width,
                        (bounds.origin.y + bounds.size.height - rows_y).max(0.0),
                    ),
                    context,
                );
        }
        let rows_bounds = Rect::new(
            bounds.origin.x + inset,
            rows_y,
            (bounds.size.width - inset * 2.0).max(0.0),
            (bounds.origin.y + bounds.size.height - rows_y).max(0.0),
        );
        if self.grouped {
            let regions = {
                let mut measure = MeasureContext {
                    theme: context.theme,
                    typography: context.typography,
                    text_measurer: &mut *context.text_measurer,
                };
                layout_stack(
                    StackDirection::Vertical,
                    &self.rows,
                    rows_bounds,
                    StackGap::None,
                    StackAlignment::Stretch,
                    StackDistribution::Start,
                    context.theme,
                    &mut measure,
                )
            };
            for (index, (row, region)) in self.rows.iter().zip(regions).enumerate() {
                if index > 0 {
                    context
                        .display_list
                        .push(crate::draw_command::DrawCommand::FillRect {
                            rect: Rect::new(
                                rows_bounds.origin.x,
                                region.origin.y,
                                rows_bounds.size.width,
                                context.theme.divider.thickness,
                            ),
                            color: context.theme.colors.border,
                        });
                }
                row.paint(region, context);
            }
            return;
        }
        paint_stack(
            StackDirection::Vertical,
            &self.rows,
            rows_bounds,
            StackGap::None,
            StackAlignment::Stretch,
            StackDistribution::Start,
            context,
        );
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let title_height = {
            let mut measure = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            };
            self.title()
                .measure(
                    Constraints::loose(Size::new(
                        (bounds.size.width - self.inset(context.theme) * 2.0).max(0.0),
                        bounds.size.height,
                    )),
                    &mut measure,
                )
                .height
        };
        let rows_y = bounds.origin.y + title_height + context.theme.spacing.small;
        let inset = self.inset(context.theme);
        handle_stack_event(
            StackDirection::Vertical,
            &self.rows,
            Rect::new(
                bounds.origin.x + inset,
                rows_y,
                (bounds.size.width - inset * 2.0).max(0.0),
                (bounds.origin.y + bounds.size.height - rows_y).max(0.0),
            ),
            StackGap::None,
            StackAlignment::Stretch,
            StackDistribution::Start,
            event,
            context,
        )
    }
}

/// A standard label/description/control row for a settings form.
pub struct SettingsRow {
    title: String,
    description: Option<String>,
    control: StackChild,
    compact: bool,
}

impl SettingsRow {
    pub fn new<Control: IntoStackChild>(title: impl Into<String>, control: Control) -> Self {
        Self {
            title: title.into(),
            description: None,
            control: control.into_stack_child(),
            compact: false,
        }
    }

    /// Uses native control typography and vertically centered labels.
    /// Read-only rows retain compact text height.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        let description = description.into();
        self.description = (!description.is_empty()).then_some(description);
        self
    }

    fn labels(&self) -> VStack {
        let mut labels = VStack::new()
            .alignment(StackAlignment::Stretch)
            .gap(StackGap::None)
            .child(
                Text::styled(
                    self.title.clone(),
                    if self.compact {
                        TextRole::Label
                    } else {
                        TextRole::Body
                    },
                )
                .weight(if self.compact { 500 } else { 600 }),
            );
        if let Some(description) = &self.description {
            labels = labels.child(
                Text::styled(description.clone(), TextRole::Caption).tone(TextTone::Secondary),
            );
        }
        labels
    }

    fn row_layout(&self, width: f32, context: &mut MeasureContext<'_>) -> (Size, Rect, Rect) {
        let width = if width.is_finite() {
            width.max(0.0)
        } else {
            context.theme.layout.form_width
        };
        let inset = if self.compact {
            0.0
        } else {
            context.theme.spacing.small.min(width)
        };
        let padding = if self.compact {
            context.theme.spacing.small
        } else {
            context.theme.spacing.medium / 2.0
        };
        let content_width = width - inset;
        let control = self.control.measure(
            Constraints::loose(Size::new(content_width, f32::INFINITY)),
            context,
        );
        let available_for_labels =
            (content_width - control.width - context.theme.spacing.large).max(0.0);
        let preferred_label_width = context.theme.layout.compact_form_control_width
            * context.text_measurer.font_scale().max(1.0);
        let stacked = available_for_labels < preferred_label_width;
        let label_width = if stacked {
            content_width
        } else {
            available_for_labels
        };
        let labels = self.labels().measure(
            Constraints::loose(Size::new(label_width, f32::INFINITY)),
            context,
        );
        if stacked {
            let control_y = padding + labels.height + padding;
            let height = control_y + control.height + padding;
            return (
                Size::new(width, height),
                Rect::new(inset, padding, label_width, labels.height),
                Rect::new(inset, control_y, control.width, control.height),
            );
        }

        let natural_height = labels.height.max(control.height) + padding * 2.0;
        let height = if self.compact {
            natural_height.max(
                crate::theme::RowDensity::Compact
                    .minimum_height(context.theme.layout.list_row_height),
            )
        } else {
            natural_height
        };
        let label_y = if self.compact {
            (height - labels.height) / 2.0
        } else {
            0.0
        };
        (
            Size::new(width, height),
            Rect::new(inset, label_y, label_width, labels.height),
            Rect::new(
                width - control.width,
                (height - control.height) / 2.0,
                control.width,
                control.height,
            ),
        )
    }

    fn regions(&self, bounds: Rect, context: &mut MeasureContext<'_>) -> (Rect, Rect) {
        let (_, mut labels, mut control) = self.row_layout(bounds.size.width, context);
        for region in [&mut labels, &mut control] {
            region.size.height = region
                .size
                .height
                .min((bounds.size.height - region.origin.y).max(0.0));
            region.origin.x += bounds.origin.x;
            region.origin.y += bounds.origin.y;
        }
        (labels, control)
    }
}

impl View for SettingsRow {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(self.row_layout(constraints.maximum.width, context).0)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let (labels, control) = self.regions(
            bounds,
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            },
        );
        self.labels().paint(labels, context);
        self.control.paint(control, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        let (_, control) = self.regions(
            bounds,
            &mut MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: &mut *context.text_measurer,
            },
        );
        self.control.handle_event(control, event, context)
    }
}

/// Convenience constructor for a read-only value aligned like a control.
/// Values use the standard label size, matching picker and text-field content.
pub fn settings_value(
    title: impl Into<String>,
    description: impl Into<String>,
    value: impl Into<String>,
) -> SettingsRow {
    SettingsRow::new(
        title,
        Text::styled(value.into(), TextRole::Label)
            .alignment(TextAlignment::End)
            .tone(TextTone::Secondary),
    )
    .description(description)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::DisplayList;
    use crate::layout::ViewExt;
    use crate::theme::Theme;
    use crate::typography::{TextMeasurer, Typography};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Recorder(Rc<Cell<Option<Rect>>>);

    impl View for Recorder {
        fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
            constraints.constrain(Size::new(264.0, 32.0))
        }

        fn paint(&self, bounds: Rect, _context: &mut PaintContext<'_>) {
            self.0.set(Some(bounds));
        }
    }

    #[test]
    fn compact_row_keeps_labels_clear_and_its_control_clickable_after_reflow() {
        use crate::components::Button;
        use crate::geometry::Point;
        use crate::platform::PointerButton;
        for width in [120.0, 200.0, 280.0, 440.0, 640.0] {
            let calls = Rc::new(Cell::new(0));
            let click = calls.clone();
            let row = SettingsRow::new(
                "Language",
                Button::new("Japanese")
                    .on_click(move || click.set(click.get() + 1))
                    .frame(264.0, 30.0),
            )
            .description("Primary system language")
            .compact();
            let mut measurer = TextMeasurer::new();
            let mut measure = MeasureContext {
                theme: &Theme::LIGHT,
                typography: &Typography::DEFAULT,
                text_measurer: &mut measurer,
            };
            let (size, labels, control) = row.row_layout(width, &mut measure);
            assert!(
                labels.origin.x + labels.size.width <= control.origin.x
                    || labels.origin.y + labels.size.height <= control.origin.y
            );
            assert!(control.origin.x >= 0.0);
            assert!(control.origin.x + control.size.width <= size.width);
            assert!(control.origin.y + control.size.height <= size.height);
            if control.origin.y >= labels.origin.y + labels.size.height {
                assert_eq!(control.origin.x, labels.origin.x);
            }
            let bounds = Rect::new(0.0, 0.0, size.width, size.height);
            let position = Point::new(
                control.origin.x + control.size.width / 2.0,
                control.origin.y + control.size.height / 2.0,
            );
            let mut context = EventContext::new(&Theme::LIGHT, &Typography::DEFAULT, &mut measurer);
            row.handle_event(
                bounds,
                &ViewEvent::PointerPressed {
                    position,
                    button: PointerButton::Primary,
                },
                &mut context,
            );
            row.handle_event(
                bounds,
                &ViewEvent::PointerReleased {
                    position,
                    button: PointerButton::Primary,
                },
                &mut context,
            );
            assert_eq!(calls.get(), 1, "control at width {width}");
        }
    }

    #[test]
    fn large_material_settings_labels_reflow_without_obscuring_the_control() {
        use crate::components::Button;
        use crate::geometry::Point;
        use crate::platform::PointerButton;

        for (theme, title, description) in [
            (
                Theme::MATERIAL_LIGHT,
                "Show borders around window buttons",
                "Keep minimize, maximize, and close controls visible when the pointer moves away.",
            ),
            (
                Theme::MATERIAL_DARK,
                "ウィンドウボタンの枠線を表示する",
                "ポインターを離しても最小化、最大化、閉じるボタンを見分けられます。",
            ),
        ] {
            for compact in [false, true] {
                let calls = Rc::new(Cell::new(0));
                let click = calls.clone();
                let row = SettingsRow::new(
                    title,
                    Button::new("On")
                        .on_click(move || click.set(click.get() + 1))
                        .frame(152.0, 48.0),
                )
                .description(description);
                let row = if compact { row.compact() } else { row };
                let mut text = TextMeasurer::new();
                let middle_width = 152.0
                    + theme.spacing.small
                    + theme.spacing.large
                    + theme.layout.compact_form_control_width * 1.3;
                let (normal_size, normal_labels, normal_control) = row.row_layout(
                    middle_width,
                    &mut MeasureContext {
                        theme: &theme,
                        typography: &theme.typography,
                        text_measurer: &mut text,
                    },
                );
                assert!(
                    normal_labels.origin.x + normal_labels.size.width <= normal_control.origin.x
                );
                text.set_font_scale(24.0 / 13.0);
                for (width, stacked) in [(180.0, true), (middle_width, true), (900.0, false)] {
                    let (size, labels, control) = row.row_layout(
                        width,
                        &mut MeasureContext {
                            theme: &theme,
                            typography: &theme.typography,
                            text_measurer: &mut text,
                        },
                    );
                    if stacked {
                        assert_eq!(labels.origin.x, control.origin.x);
                        assert!(labels.origin.y + labels.size.height < control.origin.y);
                        assert!(size.height > normal_size.height);
                    } else {
                        assert!(labels.origin.x + labels.size.width < control.origin.x);
                    }
                    assert!(control.origin.x + control.size.width <= width);
                    assert!(control.origin.y + control.size.height <= size.height);
                    let bounds = Rect::new(7.0, 11.0, width, size.height);
                    let position = Point::new(
                        bounds.origin.x + control.origin.x + control.size.width / 2.0,
                        bounds.origin.y + control.origin.y + control.size.height / 2.0,
                    );
                    let mut context = EventContext::new(&theme, &theme.typography, &mut text);
                    let previous_calls = calls.get();
                    row.handle_event(
                        bounds,
                        &ViewEvent::PointerPressed {
                            position,
                            button: PointerButton::Primary,
                        },
                        &mut context,
                    );
                    row.handle_event(
                        bounds,
                        &ViewEvent::PointerReleased {
                            position,
                            button: PointerButton::Primary,
                        },
                        &mut context,
                    );
                    assert_eq!(calls.get(), previous_calls + 1);
                }
            }
        }
    }

    #[test]
    fn read_only_rows_use_control_typography_without_reserving_an_input_field_height() {
        use crate::draw_command::DrawCommand;
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let row = settings_value("Version", "", "27.0").compact();
        let size = row.measure(
            Constraints::loose(Size::new(640., f32::INFINITY)),
            &mut MeasureContext {
                theme: &theme,
                typography: &theme.typography,
                text_measurer: &mut text,
            },
        );
        assert!(
            size.height
                >= crate::theme::RowDensity::Compact.minimum_height(theme.layout.list_row_height)
        );
        assert!(size.height < theme.controls.height + theme.spacing.small * 2.);
        let mut list = DisplayList::new();
        row.paint(
            Rect::new(0., 0., size.width, size.height),
            &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut text),
        );
        let lines: Vec<_> = list
            .commands()
            .iter()
            .filter_map(|command| match command {
                DrawCommand::DrawText { command } => Some(command),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].font_size, lines[1].font_size);
        assert_eq!(lines[0].bounds.origin.y, lines[1].bounds.origin.y);
    }

    #[test]
    fn grouped_section_insets_both_rows_and_preserves_their_natural_height() {
        let first = Rc::new(Cell::new(None));
        let second = Rc::new(Cell::new(None));
        let section = SettingsSection::new("Language & Region")
            .grouped()
            .row(Recorder(first.clone()))
            .row(Recorder(second.clone()));
        let mut list = DisplayList::new();
        let mut measurer = TextMeasurer::new();
        let size = section.measure(
            Constraints::loose(Size::new(500.0, f32::INFINITY)),
            &mut MeasureContext {
                theme: &Theme::LIGHT,
                typography: &Typography::DEFAULT,
                text_measurer: &mut measurer,
            },
        );
        let mut context = PaintContext::new(
            &mut list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut measurer,
        );
        section.paint(Rect::new(20.0, 10.0, 500.0, size.height), &mut context);
        let first = first.get().unwrap();
        let second = second.get().unwrap();
        assert_eq!(first.origin.x, 36.0);
        assert_eq!(first.size.width, 468.0);
        assert_eq!(second.origin.y, first.origin.y + first.size.height);
        assert_eq!(first.size.height, 32.0);
        assert_eq!(second.size.height, 32.0);
    }

    #[test]
    fn settings_page_centers_a_480px_form_inside_720px_content() {
        let recorded = Rc::new(Cell::new(None));
        let page = SettingsPage::new("General", Recorder(recorded.clone()))
            .subtitle("Device, language, region, date, and system information");
        let mut display_list = DisplayList::new();
        let mut text_measurer = TextMeasurer::new();
        let mut context = PaintContext::new(
            &mut display_list,
            &Theme::LIGHT,
            &Typography::DEFAULT,
            &mut text_measurer,
        );

        page.paint(Rect::new(0.0, 0.0, 720.0, 600.0), &mut context);

        let form = recorded.get().expect("form bounds");
        assert_eq!(form.origin.x, 120.0);
        assert_eq!(form.size.width, 480.0);
    }
}

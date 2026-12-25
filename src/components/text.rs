//! 文字列を描画するTextを定義

use cosmic_text::{Attrs, Buffer, Metrics, Shaping, Weight};

use crate::accessibility::{AccessibilityNode, AccessibilityRole};
use crate::draw_command::{DrawCommand, TextCommand};
use crate::font::{DEFAULT_MONOSPACE_FONT_FAMILY, DEFAULT_UI_FONT_FAMILY, resolve_font_family};
use crate::geometry::{Rect, Size};
use crate::runtime::{IntoViewNode, TextNode, ViewNode, ViewNodeContext, ViewNodeKind};
use crate::theme::{Color, Theme};
use crate::typography::{
    FontFamily, FontWeight, TextAlignment, TextMeasurementKey, TextMeasurer, TextRole, Typography,
};
use crate::view::{Constraints, MeasureContext, PaintContext, View};

#[derive(Clone)]
pub struct Text {
    value: String,

    role: TextRole,
    font_family: Option<String>,
    font_size: Option<f32>,
    line_height: Option<f32>,
    weight: Option<u16>,

    alignment: TextAlignment,

    color: Option<Color>,
    tone: TextTone,
    cache_layout: bool,
    accessibility_hidden: bool,
    center_visible_ink: bool,
    single_line: bool,
}

impl Text {
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),

            role: TextRole::Body,
            font_family: None,
            font_size: None,
            line_height: None,
            weight: None,

            alignment: TextAlignment::Start,

            color: None,
            tone: TextTone::Primary,
            cache_layout: true,
            accessibility_hidden: false,
            center_visible_ink: false,
            single_line: false,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn styled(value: impl Into<String>, role: TextRole) -> Self {
        Self::new(value).style(role)
    }

    pub fn body(value: impl Into<String>) -> Self {
        Self::styled(value, TextRole::Body)
    }

    pub fn body_emphasized(value: impl Into<String>) -> Self {
        Self::new(value).weight(FontWeight::MEDIUM.0)
    }

    pub fn label(value: impl Into<String>) -> Self {
        Self::styled(value, TextRole::Label)
    }

    pub fn caption(value: impl Into<String>) -> Self {
        Self::styled(value, TextRole::Caption)
    }

    pub fn metadata(value: impl Into<String>) -> Self {
        Self::caption(value).tone(TextTone::Tertiary)
    }

    pub fn style(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// Centers the visible glyphs vertically, excluding line leading.
    /// Opt in for short labels next to icons; ordinary text layout is unchanged.
    pub fn center_visible_ink(mut self, centered: bool) -> Self {
        self.center_visible_ink = centered;
        self
    }

    /// 一行で表示し、幅に収まらない部分を書記素の境界で省略します。
    /// アクセシビリティには省略前の文字列を提供します。
    pub fn single_line(mut self, enabled: bool) -> Self {
        self.single_line = enabled;
        self
    }

    pub fn font_family(mut self, font_family: impl Into<String>) -> Self {
        self.font_family = Some(font_family.into());

        self
    }

    pub fn monospaced(mut self) -> Self {
        self.font_family = Some(DEFAULT_MONOSPACE_FONT_FAMILY.to_owned());
        self
    }

    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = Some(finite_positive_or(font_size, Typography::DEFAULT.body.size));

        self
    }

    pub fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = Some(finite_positive_or(
            line_height,
            self.font_size
                .unwrap_or(Typography::DEFAULT.body.line_height),
        ));

        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(1, 1000));

        self
    }

    pub fn alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;

        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn cache_layout(mut self, cache_layout: bool) -> Self {
        self.cache_layout = cache_layout;
        self
    }

    /// Excludes this text from the accessibility tree when a containing
    /// control already exposes the same text as its accessible label.
    pub fn accessibility_hidden(mut self, hidden: bool) -> Self {
        self.accessibility_hidden = hidden;
        self
    }

    pub fn measure_text(&self, measurer: &mut TextMeasurer, maximum_width: Option<f32>) -> Size {
        self.measure_text_with_typography(measurer, &Typography::DEFAULT, maximum_width)
    }

    pub fn tone(mut self, tone: TextTone) -> Self {
        self.tone = tone;
        self
    }

    pub(crate) fn measure_text_with_typography(
        &self,
        measurer: &mut TextMeasurer,
        typography: &Typography,
        maximum_width: Option<f32>,
    ) -> Size {
        if self.single_line {
            return self.single_line_text(maximum_width.unwrap_or(f32::INFINITY), measurer, typography)
                .measure_text_with_typography(measurer, typography, None);
        }
        if self.value.is_empty() {
            return Size::new(0.0, 0.0);
        }

        let style = self.resolved_style(typography);
        let font_scale = measurer.font_scale();
        let font_size = resolved_font_size(style.size) * font_scale;
        let line_height = resolved_line_height(font_size, style.line_height * font_scale);
        let maximum_width = normalize_maximum_width(maximum_width);
        measurer.synchronize_font_family(self.resolved_family(style.family));
        let cache_key = self.cache_layout.then(|| TextMeasurementKey {
            omochi: crate::typography::omochi_type(),
            text: self.value.clone(),
            font_family: self.resolved_family(style.family).to_owned(),
            font_size_bits: font_size.to_bits(),
            line_height_bits: line_height.to_bits(),
            maximum_width_bits: maximum_width.map(f32::to_bits),
            weight: style.weight.0.clamp(1, 1000),
            alignment: self.alignment,
        });
        if let Some(size) = cache_key
            .as_ref()
            .and_then(|key| measurer.cached_measurement(key))
        {
            return size;
        }
        let metrics = Metrics::new(font_size, line_height);
        let font_system = measurer.font_system_mut();
        let mut buffer = Buffer::new(font_system, metrics);
        let attrs = self.create_attrs(typography);
        let mut buffer = buffer.borrow_with(font_system);

        /*
         * 高さをNoneにすることで、
         * 全行を計測対象にします。
         */
        buffer.set_size(maximum_width, None);
        crate::typography::shape_label(
            &mut buffer,
            self.value.as_str(),
            &attrs,
            Shaping::Advanced,
            self.alignment.to_cosmic(),
        );

        let mut measured_width = 0.0_f32;
        let mut measured_height = 0.0_f32;

        for run in buffer.layout_runs() {
            measured_width = measured_width.max(run.line_w);
            measured_height = measured_height.max(run.line_top + run.line_height);
        }
        drop(buffer);

        let measured = if measured_width <= 0.0 || measured_height <= 0.0 {
            self.measure_text_without_font(typography, maximum_width, font_scale)
        } else {
            if let Some(maximum_width) = maximum_width {
                measured_width = measured_width.min(maximum_width);
            }
            Size::new(
                measured_width.max(0.0).ceil(),
                measured_height.max(0.0).ceil(),
            )
        };
        if let Some(key) = cache_key {
            measurer.cache_measurement(key, measured);
        }
        measured
    }

    pub fn measure_unbounded(&self, measurer: &mut TextMeasurer) -> Size {
        self.measure_text(measurer, None)
    }

    pub(crate) fn measure_unbounded_with_typography(
        &self,
        measurer: &mut TextMeasurer,
        typography: &Typography,
    ) -> Size {
        self.measure_text_with_typography(measurer, typography, None)
    }

    fn create_attrs(&self, typography: &Typography) -> Attrs<'_> {
        let style = self.resolved_style(typography);
        Attrs::new()
            .family(resolve_font_family(self.resolved_family(style.family)))
            .weight(Weight(style.weight.0.clamp(1, 1000)))
    }

    fn measure_text_without_font(
        &self,
        typography: &Typography,
        maximum_width: Option<f32>,
        font_scale: f32,
    ) -> Size {
        if self.value.is_empty() {
            return Size::new(0.0, 0.0);
        }

        let style = self.resolved_style(typography);
        let font_size = resolved_font_size(style.size) * font_scale;
        let line_height = resolved_line_height(font_size, style.line_height * font_scale);
        let glyph_width = (font_size * 0.56).max(1.0);
        let max_width = normalize_maximum_width(maximum_width);
        let mut line_count = 0usize;
        let mut measured_width = 0.0_f32;

        for line in self.value.split('\n') {
            let line_width = line.chars().count() as f32 * glyph_width;
            if let Some(max_width) = max_width.filter(|width| *width > 0.0) {
                let wrapped_lines = (line_width / max_width).ceil().max(1.0);
                line_count = line_count.saturating_add(wrapped_lines as usize);
                measured_width = measured_width.max(line_width.min(max_width));
            } else {
                line_count = line_count.saturating_add(1);
                measured_width = measured_width.max(line_width);
            }
        }

        Size::new(
            measured_width.max(0.0).ceil(),
            (line_count.max(1) as f32 * line_height).ceil(),
        )
    }

    fn resolved_style(&self, typography: &Typography) -> crate::typography::TextStyle {
        let mut style = typography.style(self.role);
        if let Some(size) = self.font_size {
            style.size = size;
        }
        if let Some(line_height) = self.line_height {
            style.line_height = line_height;
        }
        if let Some(weight) = self.weight {
            style.weight = FontWeight(weight);
        }
        style
    }

    fn single_line_text(&self, width: f32, measurer: &mut TextMeasurer, typography: &Typography) -> Self {
        use unicode_segmentation::UnicodeSegmentation;
        let mut text = self.clone();
        text.single_line = false;
        text.value = text.value.replace(['\r', '\n'], " ");
        let measure = |value: &str, measurer: &mut TextMeasurer| {
            let mut candidate = text.clone();
            candidate.value = value.into();
            candidate.measure_text_with_typography(measurer, typography, None).width
        };
        let width = if width.is_nan() { 0.0 } else { width.max(0.0) };
        if measure(&text.value, measurer) <= width { return text; }
        if measure("…", measurer) > width { text.value.clear(); return text; }
        let boundaries: Vec<_> = text.value.grapheme_indices(true).map(|(i, _)| i)
            .chain(std::iter::once(text.value.len())).collect();
        let (mut low, mut high) = (0, boundaries.len() - 1);
        while low < high {
            let middle = (low + high).div_ceil(2);
            let candidate = format!("{}…", &text.value[..boundaries[middle]]);
            if measure(&candidate, measurer) <= width { low = middle; }
            else { high = middle - 1; }
        }
        text.value = format!("{}…", &text.value[..boundaries[low]]);
        text
    }

    fn resolved_family(&self, family: FontFamily) -> &str {
        self.font_family.as_deref().unwrap_or(match family {
            FontFamily::Sans => DEFAULT_UI_FONT_FAMILY,
            FontFamily::Monospace => DEFAULT_MONOSPACE_FONT_FAMILY,
        })
    }
}

impl IntoViewNode for Text {
    fn into_view_node(self, context: &mut ViewNodeContext) -> ViewNode {
        let typography = Typography::DEFAULT;
        let style = self.resolved_style(&typography);
        let font_family = self.resolved_family(style.family).to_owned();

        ViewNode::new(
            context.allocate_node_id(),
            ViewNodeKind::Text(TextNode {
                content: self.value,
                font_family,
                font_size: style.size,
                line_height: style.line_height,
                weight: style.weight.0,
                alignment: self.alignment,
                color: self
                    .color
                    .unwrap_or_else(|| self.tone.resolve(&Theme::current())),
                cache_layout: self.cache_layout,
                center_visible_ink: self.center_visible_ink,
                single_line: self.single_line,
            }),
        )
    }
}

impl View for Text {
    fn first_baseline(&self, size: Size, context: &mut MeasureContext<'_>) -> Option<f32> {
        let style = self.resolved_style(context.typography);
        let scale = context.text_measurer.font_scale();
        let font_size = resolved_font_size(style.size) * scale;
        let line_height = resolved_line_height(font_size, style.line_height * scale);
        let key = TextMeasurementKey {
            omochi: crate::typography::omochi_type(),
            text: self.value.clone(),
            font_family: self.resolved_family(style.family).to_owned(),
            font_size_bits: font_size.to_bits(),
            line_height_bits: line_height.to_bits(),
            maximum_width_bits: Some(size.width.to_bits()),
            weight: style.weight.0.clamp(1, 1000),
            alignment: self.alignment,
        };
        let baseline = context.text_measurer.first_baseline(key.clone())?;
        let offset = if self.center_visible_ink {
            context
                .text_measurer
                .vertical_ink_bounds(key)
                .map(|(top, bottom)| (size.height - top - bottom) * 0.5)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        Some(baseline + offset)
    }

    fn stack_flex_shrink(&self) -> f32 {
        0.0
    }

    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let maximum_width = if constraints.maximum.width.is_finite() {
            Some(constraints.maximum.width.max(0.0))
        } else {
            None
        };

        let measured = self.measure_text_with_typography(
            context.text_measurer,
            context.typography,
            maximum_width,
        );

        constraints.constrain(measured)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 || self.value.is_empty() {
            return;
        }

        if self.single_line {
            if !self.accessibility_hidden {
                let mut node = AccessibilityNode::new(AccessibilityRole::StaticText, bounds);
                node.label = Some(self.value.clone());
                context.record_accessibility(node);
            }
            let mut text = self.single_line_text(bounds.size.width, context.text_measurer, context.typography);
            text.accessibility_hidden = true;
            text.paint(bounds, context);
            return;
        }
        let style = self.resolved_style(context.typography);
        let font_scale = context.text_measurer.font_scale();
        let font_size = resolved_font_size(style.size) * font_scale;

        let line_height = resolved_line_height(font_size, style.line_height * font_scale);

        if !self.accessibility_hidden {
            let mut node = AccessibilityNode::new(AccessibilityRole::StaticText, bounds);
            node.label = Some(self.value.clone());
            context.record_accessibility(node);
        }

        let mut text_bounds = bounds;
        if self.center_visible_ink {
            let key = TextMeasurementKey {
                omochi: crate::typography::omochi_type(),
                text: self.value.clone(),
                font_family: self.resolved_family(style.family).to_owned(),
                font_size_bits: font_size.to_bits(),
                line_height_bits: line_height.to_bits(),
                maximum_width_bits: Some(bounds.size.width.to_bits()),
                weight: style.weight.0.clamp(1, 1000),
                alignment: self.alignment,
            };
            if let Some((top, bottom)) = context.text_measurer.vertical_ink_bounds(key) {
                text_bounds.origin.y += (bounds.size.height - top - bottom) * 0.5;
            }
        }
        context.display_list.push(DrawCommand::DrawText {
            command: TextCommand {
                text: self.value.clone(),

                bounds: text_bounds,
                cache_layout: self.cache_layout,

                font_family: self.resolved_family(style.family).to_owned(),

                font_size,

                line_height,

                weight: style.weight.0.clamp(1, 1000),

                alignment: self.alignment,

                color: self.color.unwrap_or_else(|| {
                    if self.tone == TextTone::Primary {
                        context
                            .control_foreground()
                            .unwrap_or_else(|| self.tone.resolve(context.theme))
                    } else {
                        self.tone.resolve(context.theme)
                    }
                }),
            },
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextTone {
    #[default]
    Primary,
    Secondary,
    Tertiary,
    Disabled,
    Accent,
    Destructive,
}

impl TextTone {
    fn resolve(self, theme: &Theme) -> Color {
        match self {
            Self::Primary => theme.colors.text_primary,
            Self::Secondary => theme.colors.text_secondary,
            Self::Tertiary => theme.colors.text_tertiary,
            Self::Disabled => theme.colors.text_disabled,
            Self::Accent => theme.colors.accent,
            Self::Destructive => theme.colors.destructive,
        }
    }
}

fn normalize_maximum_width(maximum_width: Option<f32>) -> Option<f32> {
    maximum_width.map(|width| {
        if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        }
    })
}

pub(crate) fn resolved_font_size(font_size: f32) -> f32 {
    finite_positive_or(font_size, 16.0)
}

pub(crate) fn resolved_line_height(font_size: f32, line_height: f32) -> f32 {
    finite_positive_or(line_height, font_size).max(font_size)
}

fn finite_positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::Text;
    use crate::font::DEFAULT_MONOSPACE_FONT_FAMILY;
    use crate::typography::TextMeasurer;
    use crate::view::View;

    #[test]
    fn single_line_labels_fit_without_splitting_graphemes_or_adding_rows() {
        use unicode_segmentation::UnicodeSegmentation;
        let source = "日本語 e\u{301} 👨‍👩‍👧‍👦 a long filename.rs";
        let text = Text::label(source).single_line(true);
        let typography = crate::typography::Typography::DEFAULT;
        let mut measurer = TextMeasurer::new();
        for width in [0., 4., 30., 80., 140., 600.] {
            let fitted = text.single_line_text(width, &mut measurer, &typography);
            let size = fitted.measure_text_with_typography(&mut measurer, &typography, None);
            assert!(size.width <= width + 0.01);
            assert!(size.height <= typography.label.line_height + 0.01);
            if let Some(prefix) = fitted.value.strip_suffix('…') {
                assert!(source.grapheme_indices(true).any(|(index, _)| index == prefix.len()));
            } else { assert!(fitted.value.is_empty() || fitted.value == source); }
        }
        assert_eq!(text.value(), source);
    }

    #[test]
    fn monospaced_uses_the_embedded_monospace_family() {
        let text = Text::new("terminal").monospaced();

        assert_eq!(
            text.font_family.as_deref(),
            Some(DEFAULT_MONOSPACE_FONT_FAMILY)
        );
    }

    #[test]
    fn dynamic_text_can_disable_layout_caching() {
        let text = Text::new("changing").cache_layout(false);

        assert!(!text.cache_layout);
    }

    #[test]
    fn text_measurements_are_reused_and_reset_on_font_scale_change() {
        let text = Text::new("A readable default label");
        let mut measurer = TextMeasurer::new();
        let first = text.measure_text(&mut measurer, Some(200.0));
        assert!(first.width > 0.0 && first.height > 0.0);
        assert_eq!(measurer.measurement_cache_len(), 1);
        assert_eq!(text.measure_text(&mut measurer, Some(200.0)), first);
        assert_eq!(measurer.measurement_cache_len(), 1);
        text.measure_text(&mut measurer, Some(100.0));
        assert_eq!(measurer.measurement_cache_len(), 2);
        measurer.set_font_scale(1.25);
        assert_eq!(measurer.measurement_cache_len(), 0);
    }

    #[test]
    fn visible_ink_centering_is_opt_in_and_handles_latin_and_japanese_labels() {
        use crate::{
            draw_command::{DisplayList, DrawCommand},
            geometry::Rect,
            theme::Theme,
            typography::TextMeasurementKey,
            view::PaintContext,
        };
        let theme = Theme::current();
        let mut measurer = TextMeasurer::new();
        let bounds = Rect::new(20.0, 10.0, 104.0, 34.0);
        for centered in [false, true] {
            for value in ["A", "あ", "21 Oct, 21:00"] {
                let text = Text::label(value)
                    .font_size(14.0)
                    .line_height(20.0)
                    .weight(400)
                    .center_visible_ink(centered);
                let mut list = DisplayList::new();
                text.paint(
                    bounds,
                    &mut PaintContext::new(&mut list, &theme, &theme.typography, &mut measurer),
                );
                let DrawCommand::DrawText { command } = &list.commands()[0] else {
                    panic!("expected text");
                };
                assert_eq!(command.font_size, 14.0);
                assert_eq!(command.line_height, 20.0);
                if !centered {
                    assert_eq!(command.bounds, bounds);
                    continue;
                }
                let key = TextMeasurementKey {
                    omochi: crate::typography::omochi_type(),
                    text: value.into(),
                    font_family: command.font_family.clone(),
                    font_size_bits: command.font_size.to_bits(),
                    line_height_bits: command.line_height.to_bits(),
                    maximum_width_bits: Some(bounds.size.width.to_bits()),
                    weight: command.weight,
                    alignment: command.alignment,
                };
                let (top, bottom) = measurer.vertical_ink_bounds(key).expect("visible glyphs");
                assert!((command.bounds.origin.y + (top + bottom) * 0.5 - 27.0).abs() < 0.001);
            }
        }
    }

    #[test]
    fn text_keeps_its_natural_size_in_stacks_by_default() {
        assert_eq!(Text::new("Readable").stack_flex_shrink(), 0.0);
    }
}

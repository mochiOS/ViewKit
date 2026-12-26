//! 文字スタイルを定義

pub(crate) mod layout;

use crate::font::create_font_system;
use crate::geometry::Size;
use crate::theme::{FigmaTokens, TypographyToken};
use cosmic_text::{Align, FontSystem, SwashCache};
use std::collections::HashMap;

const TEXT_MEASUREMENT_CACHE_CAPACITY: usize = 2048;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TextMeasurementKey {
    pub omochi: bool,
    pub text: String,
    pub font_family: String,
    pub font_size_bits: u32,
    pub line_height_bits: u32,
    pub maximum_width_bits: Option<u32>,
    pub weight: u16,
    pub alignment: TextAlignment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub enum TextAlignment {
    #[default]
    Start,
    Center,
    End,
    Justified,
}

impl TextAlignment {
    pub(crate) fn to_cosmic(self) -> Option<Align> {
        match self {
            // Noneは通常の行列配置
            Self::Start => None,

            Self::Center => Some(Align::Center),

            Self::End => Some(Align::End),

            Self::Justified => Some(Align::Justified),
        }
    }
}

pub struct TextMeasurer {
    font_system: Option<FontSystem>,
    font_watcher: crate::font::FontWatcher,
    font_scale: f32,
    measurements: HashMap<TextMeasurementKey, Size>,
    ink_measurements: HashMap<TextMeasurementKey, Option<(f32, f32)>>,
    ink_cache: SwashCache,
    glyph_extents: HashMap<cosmic_text::CacheKey, Option<(i32, u32)>>,
    baselines: HashMap<TextMeasurementKey, Option<f32>>,
}

impl Default for TextMeasurer {
    fn default() -> Self {
        Self::new()
    }
}

impl TextMeasurer {
    pub fn new() -> Self {
        Self {
            font_system: None,
            font_watcher: crate::font::FontWatcher::new(),
            font_scale: 1.0,
            measurements: HashMap::new(),
            ink_measurements: HashMap::new(),
            ink_cache: SwashCache::new(),
            glyph_extents: HashMap::new(),
            baselines: HashMap::new(),
        }
    }

    pub(crate) fn synchronize_font_family(&mut self, family: &str) {
        if self.font_watcher.revision_changed() | self.font_watcher.family_changed(family) {
            self.font_system = None;
            self.measurements.clear();
            self.ink_measurements.clear();
            self.baselines.clear();
            self.ink_cache = SwashCache::new();
            self.glyph_extents.clear();
        }
        if !family.is_empty() {
            let system = self.font_system.get_or_insert_with(create_font_system);
            crate::font::ensure_requested_face(system, family);
        }
    }
    pub(crate) fn font_system_mut(&mut self) -> &mut FontSystem {
        self.font_system.get_or_insert_with(create_font_system)
    }

    /// Returns the active accessibility font scale used by text layout.
    pub fn font_scale(&self) -> f32 {
        self.font_scale
    }

    pub(crate) fn set_font_scale(&mut self, scale: f32) {
        let next = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if self.font_scale != next {
            self.font_scale = next;
            self.measurements.clear();
            self.ink_measurements.clear();
            self.baselines.clear();
        }
    }

    pub(crate) fn cached_measurement(&self, key: &TextMeasurementKey) -> Option<Size> {
        self.measurements.get(key).copied()
    }

    pub(crate) fn cache_measurement(&mut self, key: TextMeasurementKey, size: Size) {
        if self.measurements.len() >= TEXT_MEASUREMENT_CACHE_CAPACITY {
            self.measurements.clear();
        }
        self.measurements.insert(key, size);
    }

    pub(crate) fn first_baseline(&mut self, key: TextMeasurementKey) -> Option<f32> {
        self.synchronize_font_family(&key.font_family);
        if let Some(value) = self.baselines.get(&key) {
            return *value;
        }
        let system = self.font_system_mut();
        let mut buffer = cosmic_text::Buffer::new(
            system,
            cosmic_text::Metrics::new(
                f32::from_bits(key.font_size_bits),
                f32::from_bits(key.line_height_bits),
            ),
        );
        {
            let mut borrowed = buffer.borrow_with(system);
            borrowed.set_size(key.maximum_width_bits.map(f32::from_bits), None);
            let attrs = cosmic_text::Attrs::new()
                .family(crate::font::resolve_font_family(&key.font_family))
                .weight(cosmic_text::Weight(key.weight));
            crate::typography::shape_label(
                &mut borrowed,
                &key.text,
                &attrs,
                cosmic_text::Shaping::Advanced,
                key.alignment.to_cosmic(),
            );
            borrowed.shape_until_scroll(true);
        }
        let value = buffer
            .layout_runs()
            .next()
            .map(|run| run.line_y)
            .filter(|v| v.is_finite());
        if self.baselines.len() >= TEXT_MEASUREMENT_CACHE_CAPACITY {
            self.baselines.clear();
        }
        self.baselines.insert(key, value);
        value
    }

    /// Visible glyph extents relative to a text command's origin, without line leading.
    pub(crate) fn vertical_ink_bounds(&mut self, key: TextMeasurementKey) -> Option<(f32, f32)> {
        self.synchronize_font_family(&key.font_family);
        if let Some(bounds) = self.ink_measurements.get(&key) {
            return *bounds;
        }
        let font_system = self.font_system.get_or_insert_with(create_font_system);
        let mut buffer = cosmic_text::Buffer::new(
            font_system,
            cosmic_text::Metrics::new(
                f32::from_bits(key.font_size_bits),
                f32::from_bits(key.line_height_bits),
            ),
        );
        {
            let mut borrowed = buffer.borrow_with(font_system);
            borrowed.set_size(key.maximum_width_bits.map(f32::from_bits), None);
            let attrs = cosmic_text::Attrs::new()
                .family(crate::font::resolve_font_family(&key.font_family))
                .weight(cosmic_text::Weight(key.weight));
            crate::typography::shape_label(
                &mut borrowed,
                &key.text,
                &attrs,
                cosmic_text::Shaping::Advanced,
                key.alignment.to_cosmic(),
            );
            borrowed.shape_until_scroll(true);
        }
        let mut top = f32::INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y.round()), 1.0);
                // Layout needs only vertical extents. The renderer owns the
                // pixels, which can otherwise accumulate across sizes and fonts.
                if self.glyph_extents.len() >= TEXT_MEASUREMENT_CACHE_CAPACITY * 4 {
                    self.glyph_extents.clear();
                }
                let extent = self.glyph_extents.entry(physical.cache_key).or_insert_with(|| {
                    let image = self.ink_cache.get_image_uncached(font_system, physical.cache_key)?;
                    let placement = image.placement;
                    (placement.width > 0 && placement.height > 0)
                        .then_some((placement.top, placement.height))
                });
                if let Some((offset, height)) = *extent {
                    let y = physical.y as f32 - offset as f32;
                    top = top.min(y);
                    bottom = bottom.max(y + height as f32);
                }
            }
        }
        let bounds = (top.is_finite() && bottom > top).then_some((top, bottom));
        if self.ink_measurements.len() >= TEXT_MEASUREMENT_CACHE_CAPACITY {
            self.ink_measurements.clear();
            self.baselines.clear();
        }
        self.ink_measurements.insert(key, bounds);
        bounds
    }

    #[cfg(test)]
    pub(crate) fn measurement_cache_len(&self) -> usize {
        self.measurements.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Sans,
    Monospace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontWeight(pub u16);

impl FontWeight {
    pub const THIN: Self = Self(100);
    pub const EXTRA_LIGHT: Self = Self(200);
    pub const LIGHT: Self = Self(300);
    pub const REGULAR: Self = Self(400);
    pub const MEDIUM: Self = Self(500);
    pub const SEMIBOLD: Self = Self(600);
    pub const BOLD: Self = Self(700);
    pub const EXTRA_BOLD: Self = Self(800);
    pub const BLACK: Self = Self(900);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub family: FontFamily,
    pub size: f32,
    pub weight: FontWeight,
    pub line_height: f32,
    pub letter_spacing: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextRole {
    DisplayLarge,
    DisplayMedium,
    TitleLarge,
    TitleMedium,
    TitleSmall,

    #[default]
    Body,

    Label,
    Caption,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub display_large: TextStyle,
    pub display_medium: TextStyle,
    pub title_large: TextStyle,
    pub title_medium: TextStyle,
    pub title_small: TextStyle,
    pub body: TextStyle,
    pub label: TextStyle,
    pub caption: TextStyle,
    pub code: TextStyle,
}

impl Typography {
    pub const DEFAULT: Self = Self {
        display_large: text_style(FigmaTokens::TYPOGRAPHY.display_large, FontFamily::Sans),
        display_medium: text_style(FigmaTokens::TYPOGRAPHY.display_medium, FontFamily::Sans),
        title_large: text_style(FigmaTokens::TYPOGRAPHY.title_large, FontFamily::Sans),
        title_medium: text_style(FigmaTokens::TYPOGRAPHY.title_medium, FontFamily::Sans),
        title_small: text_style(FigmaTokens::TYPOGRAPHY.title_small, FontFamily::Sans),
        body: text_style(FigmaTokens::TYPOGRAPHY.body, FontFamily::Sans),
        label: text_style(FigmaTokens::TYPOGRAPHY.label, FontFamily::Sans),
        caption: text_style(FigmaTokens::TYPOGRAPHY.caption, FontFamily::Sans),
        code: text_style(FigmaTokens::TYPOGRAPHY.body, FontFamily::Monospace),
    };

    pub const fn style(self, role: TextRole) -> TextStyle {
        match role {
            TextRole::DisplayLarge => self.display_large,
            TextRole::DisplayMedium => self.display_medium,
            TextRole::TitleLarge => self.title_large,
            TextRole::TitleMedium => self.title_medium,
            TextRole::TitleSmall => self.title_small,
            TextRole::Body => self.body,
            TextRole::Label => self.label,
            TextRole::Caption => self.caption,
            TextRole::Code => self.code,
        }
    }
}

const fn text_style(token: TypographyToken, family: FontFamily) -> TextStyle {
    TextStyle {
        family,
        size: token.font_size,
        weight: FontWeight(token.font_weight),
        line_height: token.line_height,
        letter_spacing: 0.0,
    }
}

pub(crate) fn omochi_type() -> bool {
    crate::theme::Theme::current().design_system == crate::theme::DesignSystem::Omochi
}

// Preserve grapheme clusters, shaping across adjacent letters, and byte offsets.
fn optical_runs(mut text: &str) -> impl Iterator<Item = (&str, bool)> {
    use unicode_script::{Script, UnicodeScript};
    use unicode_segmentation::UnicodeSegmentation;
    let latin = |cluster: &str| {
        let c = cluster.chars().next().unwrap();
        (c.is_ascii_digit() || (c.script() == Script::Latin && !matches!(c, 'Ａ'..='Ｚ' | 'ａ'..='ｚ')))
            && !cluster.contains(['\u{fe0f}', '\u{20e3}'])
    };
    std::iter::from_fn(move || {
        let mut clusters = text.grapheme_indices(true);
        let scaled = latin(clusters.next()?.1);
        let end = clusters.find(|(_, g)| latin(g) != scaled).map_or(text.len(), |(i, _)| i);
        let (run, rest) = text.split_at(end);
        text = rest;
        Some((run, scaled))
    })
}

pub(crate) fn shape_label(
    buffer: &mut cosmic_text::BorrowedWithFontSystem<'_, cosmic_text::Buffer>,
    text: &str,
    attrs: &cosmic_text::Attrs<'_>,
    shaping: cosmic_text::Shaping,
    alignment: Option<Align>,
) {
    let ui = crate::font::resolve_font_family(crate::font::DEFAULT_UI_FONT_FAMILY);
    if !omochi_type() || attrs.family != ui || text.is_empty() {
        buffer.set_text(text, attrs, shaping, alignment);
        return;
    }
    let metrics = buffer.metrics();
    let enlarged = attrs.clone().metrics(cosmic_text::Metrics::new(
        metrics.font_size * 1.05, metrics.line_height,
    ));
    let runs = optical_runs(text).map(|(run, latin)| {
        (run, if latin { enlarged.clone() } else { attrs.clone() })
    });
    buffer.set_rich_text(runs, attrs, shaping, alignment);
}

#[test]
fn optical_runs_preserve_clusters_and_full_width_text() {
    assert_eq!(optical_runs("更新Cafe\u{301}27.0％Ａ３1️⃣").collect::<Vec<_>>(),
        [("更新", false), ("Cafe\u{301}27", true), (".", false), ("0", true), ("％Ａ３1️⃣", false)]);
}

#[test]
fn optical_size_applies_only_to_latin_ui_runs_and_preserves_line_height() {
    use cosmic_text::{Attrs, Buffer, Metrics, Shaping};
    let mut system = create_font_system();
    let mut buffer = Buffer::new(&mut system, Metrics::new(20., 28.));
    let attrs = Attrs::new().family(crate::font::resolve_font_family(crate::font::DEFAULT_UI_FONT_FAMILY));
    shape_label(&mut buffer.borrow_with(&mut system), "日A9", &attrs, Shaping::Advanced, None);
    buffer.borrow_with(&mut system).shape_until_scroll(true);
    let run = buffer.layout_runs().next().unwrap();
    assert_eq!(run.line_height, 28.);
    for glyph in run.glyphs {
        assert_eq!(glyph.font_size, if glyph.start == 0 { 20. } else { 21. });
    }
    assert!(run.glyphs.len() >= 3);
}

#[test]
fn measuring_many_glyphs_does_not_keep_their_pixel_buffers() {
    let mut measurer = TextMeasurer::new();
    let mut sample = TextMeasurementKey {
        omochi: omochi_type(),
        text: String::new(),
        font_family: "sans-serif".into(),
        font_size_bits: 48.0f32.to_bits(),
        line_height_bits: 64.0f32.to_bits(),
        maximum_width_bits: None,
        weight: 400,
        alignment: TextAlignment::Start,
    };
    for code in (0x4e00..0x5600).step_by(64) {
        sample.text = (code..code + 64).filter_map(char::from_u32).collect();
        let bounds = measurer.vertical_ink_bounds(sample.clone());
        assert!(bounds.is_some());
        assert_eq!(measurer.vertical_ink_bounds(sample.clone()), bounds);
    }
    let bytes: usize = measurer.ink_cache.image_cache.values().flatten()
        .map(|image| image.data.len()).sum();
    assert_eq!(bytes, 0);
}

//! Shared text layout for the GPU and software renderers.
use super::{TextAlignment, omochi_type, shape_label};
use crate::draw_command::TextCommand;
use crate::font::{ensure_requested_face, resolve_font_family};
use cosmic_text::{Attrs, Buffer, FontSystem, Metrics, PhysicalGlyph, Shaping, Weight};
use std::collections::{HashMap, hash_map::Entry};

const CAPACITY: usize = 1024;

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub(crate) struct TextLayoutKey {
    omochi: bool,
    text: Option<String>,
    family: String,
    font_size: u32,
    line_height: u32,
    width: u32,
    height: u32,
    weight: u16,
    alignment: TextAlignment,
}

/// Cached labels reuse shaped text. Dynamic labels share a scratch buffer
/// per style and size, without retaining each successive value as a key.
pub(crate) fn physical_glyphs<'a>(
    cache: &'a mut HashMap<TextLayoutKey, Buffer>,
    fonts: &mut FontSystem,
    command: &TextCommand,
    scale: f32,
) -> impl Iterator<Item = PhysicalGlyph> + 'a {
    ensure_requested_face(fonts, &command.font_family);
    let font_size = (command.font_size * scale).max(1.0);
    let line_height = (command.line_height * scale).max(font_size);
    let width = (command.bounds.size.width * scale).max(0.0);
    let height = (command.bounds.size.height * scale).max(0.0);
    let weight = command.weight.clamp(1, 1000);
    let key = TextLayoutKey {
        omochi: omochi_type(),
        text: command.cache_layout.then(|| command.text.clone()),
        family: command.font_family.clone(),
        font_size: font_size.to_bits(),
        line_height: line_height.to_bits(),
        width: width.to_bits(),
        height: height.to_bits(),
        weight,
        alignment: command.alignment,
    };
    if cache.len() >= CAPACITY && !cache.contains_key(&key) {
        cache.clear();
    }
    let (buffer, shape) = match cache.entry(key) {
        Entry::Occupied(entry) => (entry.into_mut(), !command.cache_layout),
        Entry::Vacant(entry) => {
            let mut buffer = Buffer::new(fonts, Metrics::new(font_size, line_height));
            buffer
                .borrow_with(fonts)
                .set_size(Some(width), Some(height));
            (entry.insert(buffer), true)
        }
    };
    if shape {
        let attrs = Attrs::new()
            .family(resolve_font_family(&command.font_family))
            .weight(Weight(weight));
        shape_label(
            &mut buffer.borrow_with(fonts),
            &command.text,
            &attrs,
            Shaping::Advanced,
            command.alignment.to_cosmic(),
        );
    }
    buffer.shape_until_scroll(fonts, false);
    let x = (command.bounds.origin.x * scale).round();
    let y = command.bounds.origin.y * scale;
    buffer.layout_runs().flat_map(move |run| {
        let baseline = (y + run.line_y).round();
        run.glyphs
            .iter()
            .map(move |glyph| glyph.physical((x, baseline), 1.0))
    })
}

#[test]
fn dynamic_labels_reuse_layout_storage_without_replaying_prior_text() {
    use crate::{geometry::Rect, theme::Color};
    let mut fonts = crate::font::create_font_system();
    let mut cache = HashMap::new();
    let mut draw = |text: &str, cache_layout| {
        let command = TextCommand {
            text: text.into(),
            bounds: Rect::new(3.5, 8.5, 480., 80.),
            font_family: "sans-serif".into(),
            font_size: 15.,
            line_height: 20.,
            weight: 400,
            alignment: TextAlignment::Start,
            color: Color::BLACK,
            cache_layout,
        };
        physical_glyphs(&mut cache, &mut fonts, &command, 1.5)
            .map(|glyph| (glyph.cache_key, glyph.x, glyph.y))
            .collect::<Vec<_>>()
    };
    let label = draw("File 01", true);
    assert!(!label.is_empty());
    for n in 0..100 {
        let current = draw(&format!("File {n:02}"), false);
        assert_eq!(current == label, n == 1);
        assert_eq!(draw("File 01", true), label);
    }
    assert_eq!(cache.len(), 2);
}

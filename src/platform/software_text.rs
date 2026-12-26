//! Software text rendering shared by mochiOS and Windows.
use crate::draw_command::TextCommand;
use crate::typography::layout::TextLayoutKey;
use cosmic_text::{Buffer, Color as CosmicColor, FontSystem, SwashCache};
use std::collections::{HashMap, VecDeque};
use tiny_skia::{Mask, Pixmap, Rect as SkiaRect};

// Bound both owned bitmap allocations and entries with no raster (spaces,
// missing glyphs). Eviction is incremental so one miss never flushes a page.
const BITMAP_BYTES: usize = 2 * 1024 * 1024;
const GLYPHS: usize = 4096;

#[derive(Debug)]
pub(crate) struct GlyphCache {
    pub(crate) raster: SwashCache,
    order: VecDeque<cosmic_text::CacheKey>,
    bytes: usize,
}

impl Default for GlyphCache {
    fn default() -> Self {
        Self {
            raster: SwashCache::new(),
            order: VecDeque::new(),
            bytes: 0,
        }
    }
}

impl GlyphCache {
    fn with_pixels(
        &mut self,
        fonts: &mut FontSystem,
        key: cosmic_text::CacheKey,
        color: CosmicColor,
        draw: impl FnMut(i32, i32, CosmicColor),
    ) {
        let previous = self.raster.image_cache.len();
        self.raster.with_pixels(fonts, key, color, draw);
        if self.raster.image_cache.len() == previous {
            return;
        }
        let size = self.raster.image_cache[&key]
            .as_ref()
            .map_or(0, |image| image.data.capacity());
        if size > BITMAP_BYTES {
            self.raster.image_cache.remove(&key);
            return;
        }
        self.order.push_back(key);
        self.bytes += size;
        while self.bytes > BITMAP_BYTES || self.order.len() > GLYPHS {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(Some(image)) = self.raster.image_cache.remove(&old) {
                self.bytes -= image.data.capacity();
            }
        }
    }
}

pub(crate) fn blend_premultiplied(target: &mut [u8], source: [u8; 4], factor: u32) {
    let Some(pixel) = target.get(..4).and_then(|p| <[u8; 4]>::try_from(p).ok()) else {
        return;
    };
    let blended = mochios_viewkit_gpu_protocol::raster_quality::source_over(
        pixel,
        source,
        factor.min(255) as u8,
    );
    target[..4].copy_from_slice(&blended);
}

pub(crate) fn multiply_channel(first: u8, second: u8) -> u8 {
    let value = u16::from(first) * u16::from(second);

    ((value + 127) / 255) as u8
}

pub(crate) fn draw_text_command(
    pixmap: &mut Pixmap,
    font_system: &mut FontSystem,
    swash_cache: &mut GlyphCache,
    layout_cache: &mut HashMap<TextLayoutKey, Buffer>,
    command: &TextCommand,
    scale: f32,
    clip: Option<&Mask>,
) {
    if command.color.alpha == 0
        || command.text.is_empty()
        || command.bounds.size.width <= 0.0
        || command.bounds.size.height <= 0.0
    {
        return;
    }

    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };

    let width = (command.bounds.size.width * scale).max(0.0);
    let height = (command.bounds.size.height * scale).max(0.0);
    let origin_x = crate::renderer::PixelGrid::new(scale as f64).physical(command.bounds.origin.x);
    let origin_y = command.bounds.origin.y * scale;
    let text_color = CosmicColor::rgba(
        command.color.red,
        command.color.green,
        command.color.blue,
        command.color.alpha,
    );
    let Some(text_clip) = SkiaRect::from_xywh(origin_x, origin_y, width, height) else {
        return;
    };

    let physical_glyphs =
        crate::typography::layout::physical_glyphs(layout_cache, font_system, command, scale);
    for physical_glyph in physical_glyphs {
        swash_cache.with_pixels(
            font_system,
            physical_glyph.cache_key,
            text_color,
            |x, y, color| {
                // Swash emits coverage (or embedded color) without the label opacity.
                let (r, g, b, coverage) = color.as_rgba_tuple();
                let alpha = multiply_channel(coverage, command.color.alpha);
                if alpha == 0 {
                    return;
                }
                let color = CosmicColor::rgba(r, g, b, alpha);
                let draw_x = physical_glyph.x + x;
                let draw_y = physical_glyph.y + y;
                blend_text_pixel(pixmap, clip, text_clip, draw_x, draw_y, color);
            },
        );
    }
}

fn blend_text_pixel(
    pixmap: &mut Pixmap,
    clip: Option<&Mask>,
    text_clip: SkiaRect,
    x: i32,
    y: i32,
    color: CosmicColor,
) {
    let Ok(x) = usize::try_from(x) else {
        return;
    };
    let Ok(y) = usize::try_from(y) else {
        return;
    };
    let width = pixmap.width() as usize;
    let height = pixmap.height() as usize;
    if x >= width || y >= height {
        return;
    }

    let pixel_left = x as f32;
    let pixel_top = y as f32;
    let overlap_width =
        (pixel_left + 1.0).min(text_clip.right()) - pixel_left.max(text_clip.left());
    let overlap_height = (pixel_top + 1.0).min(text_clip.bottom()) - pixel_top.max(text_clip.top());
    if overlap_width <= 0.0 || overlap_height <= 0.0 {
        return;
    }

    let Some(pixel_index) = y.checked_mul(width).and_then(|index| index.checked_add(x)) else {
        return;
    };
    let clip_alpha = clip
        .and_then(|mask| mask.data().get(pixel_index))
        .copied()
        .unwrap_or(255);
    let coverage = (overlap_width * overlap_height).clamp(0.0, 1.0);
    let factor = (f32::from(clip_alpha) * coverage).round() as u32;
    if factor == 0 {
        return;
    }

    let (red, green, blue, alpha) = color.as_rgba_tuple();
    if alpha == 0 {
        return;
    }
    let source = [
        multiply_channel(red, alpha),
        multiply_channel(green, alpha),
        multiply_channel(blue, alpha),
        alpha,
    ];
    let Some((byte_index, byte_end)) = pixel_index
        .checked_mul(4)
        .and_then(|index| index.checked_add(4).map(|end| (index, end)))
    else {
        return;
    };
    let Some(pixel) = pixmap.data_mut().get_mut(byte_index..byte_end) else {
        return;
    };
    blend_premultiplied(pixel, source, factor);
}

#[cfg(test)]
mod software_text_tests {
    use super::*;
    use crate::{draw_command::TextCommand, theme::Color};

    #[test]
    fn text_opacity_scales_coverage_even_with_cached_glyphs() {
        let mut fonts = crate::font::create_font_system();
        let mut raster = GlyphCache::default();
        let mut layouts = HashMap::new();
        let mut pixmap = Pixmap::new(400, 52).unwrap();
        let mut command = TextCommand {
            text: "ViewKit 27.0".into(),
            bounds: crate::geometry::Rect::new(0., 0., 400., 52.),
            cache_layout: true,
            font_family: "sans-serif".into(),
            font_size: 28.,
            line_height: 36.,
            weight: 400,
            alignment: crate::typography::TextAlignment::Start,
            color: Color::BLACK,
        };
        for alpha in [255, 96, 0] {
            pixmap.data_mut().fill(0);
            command.color = Color::BLACK.with_alpha(alpha);
            draw_text_command(
                &mut pixmap,
                &mut fonts,
                &mut raster,
                &mut layouts,
                &command,
                1.,
                None,
            );
            let max = pixmap.data().chunks_exact(4).map(|p| p[3]).max().unwrap();
            assert_eq!(max, alpha);
        }
    }
    #[test]
    fn scrolling_through_cjk_bounds_retained_raster_bytes() {
        let mut fonts = crate::font::create_font_system();
        let mut raster = GlyphCache::default();
        let mut layouts = HashMap::new();
        let mut pixmap = Pixmap::new(1600, 80).unwrap();
        for start in (0x4e00..0x5600).step_by(24) {
            let command = TextCommand {
                text: (start..start + 24).filter_map(char::from_u32).collect(),
                bounds: crate::geometry::Rect::new(0., 0., 1600., 80.),
                cache_layout: false,
                font_family: "sans-serif".into(),
                font_size: 60.,
                line_height: 72.,
                weight: 400,
                alignment: crate::typography::TextAlignment::Start,
                color: Color::BLACK,
            };
            draw_text_command(
                &mut pixmap,
                &mut fonts,
                &mut raster,
                &mut layouts,
                &command,
                1.,
                None,
            );
        }
        let retained: usize = raster
            .raster
            .image_cache
            .values()
            .flatten()
            .map(|image| image.data.capacity())
            .sum();
        assert_eq!(retained, raster.bytes);
        assert!(retained > 0 && retained <= BITMAP_BYTES);
        assert_eq!(raster.order.len(), raster.raster.image_cache.len());
        assert!(raster.order.len() <= GLYPHS);
    }
}

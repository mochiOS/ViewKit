use super::renderer::valid_scale_factor;
use super::*;
use crate::geometry::Point;
use crate::gpu_clip::{ClipRegion, ClipShape, ClipVertex, clip_polygon, premultiplied_color};
use std::collections::HashSet;
use cosmic_text::{CacheKey, SwashContent, SwashImage};

#[cfg(target_os = "linux")]
use super::encode_scene_header as encode_header;
#[cfg(target_os = "linux")]
use super::{ATLAS_HEIGHT, ATLAS_WIDTH};
#[cfg(not(target_os = "linux"))]
use mochios_viewkit_gpu_protocol::encode_header;
#[cfg(not(target_os = "linux"))]
use mochios_viewkit_gpu_protocol::{ATLAS_HEIGHT, ATLAS_WIDTH};
use mochios_viewkit_gpu_protocol::{HEADER_LEN, VERTEX_STRIDE};
const CURVE_SEGMENTS: usize = 48;
#[cfg(not(target_os = "linux"))]
const IMAGE_RASTER_CACHE_CAPACITY: usize = 128;
#[cfg(not(target_os = "linux"))]
const SVG_RASTER_CACHE_CAPACITY: usize = 128;
#[cfg(target_os = "linux")]
const SVG_RASTER_CACHE_CAPACITY: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
}

#[derive(Clone, Copy)]
struct AtlasRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

struct SvgRasterCacheEntry {
    svg: SvgData,
    width: u32,
    height: u32,
    tint: Option<Color>,
    atlas: AtlasRect,
}

#[cfg(not(target_os = "linux"))]
struct ImageRasterCacheEntry {
    image: ImageData,
    atlas: AtlasRect,
}

#[cfg(target_os = "linux")]
pub(crate) struct ExternalImage {
    pub image: ImageData,
    pub sampling: crate::draw_command::ImageSampling,
    pub vertices: std::ops::Range<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphAtlasKey {
    cache_key: CacheKey,
    color: u32,
}

#[derive(Clone, Copy)]
struct GlyphAtlasEntry {
    atlas: AtlasRect,
    left: i32,
    top: i32,
}

pub(crate) struct GpuSceneRenderer {
    #[cfg(target_os = "linux")]
    pub(crate) external_images: Vec<ExternalImage>,
    vertices: Vec<Vertex>,
    atlas: Vec<u8>,
    atlas_x: u32,
    atlas_y: u32,
    atlas_row_height: u32,
    atlas_dirty_rows: Option<(u32, u32)>,
    clips: Vec<ClipRegion>,
    glyph_atlas_cache: HashMap<GlyphAtlasKey, GlyphAtlasEntry>,
    empty_glyphs: HashSet<CacheKey>,
    #[cfg(not(target_os = "linux"))]
    image_raster_cache: Vec<ImageRasterCacheEntry>,
    svg_raster_cache: Vec<SvgRasterCacheEntry>,
    curve_scale: f32,
    frame_width: u32,
    frame_height: u32,
    frame_valid: bool,
    atlas_full: bool,
    geometry_failed: bool,
}

impl GpuSceneRenderer {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            external_images: Vec::new(),
            vertices: Vec::new(),
            atlas: Vec::new(),
            atlas_x: 2,
            atlas_y: 1,
            atlas_row_height: 1,
            atlas_dirty_rows: None,
            clips: Vec::new(),
            glyph_atlas_cache: HashMap::new(),
            empty_glyphs: HashSet::new(),
            #[cfg(not(target_os = "linux"))]
            image_raster_cache: Vec::new(),
            svg_raster_cache: Vec::new(),
            curve_scale: 1.0,
            frame_width: 0,
            frame_height: 0,
            frame_valid: false,
            atlas_full: false,
            geometry_failed: false,
        }
    }

    pub(crate) fn render(
        &mut self,
        viewport: Viewport,
        dirty_bounds: Rect,
        display_list: &DisplayList,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text_layout_cache: &mut HashMap<TextLayoutKey, Buffer>,
        transparent_clear: bool,
        output: &mut Vec<u8>,
    ) -> Result<(), MochiOsBackendError> {
        let result = self.render_once(
            viewport,
            dirty_bounds,
            display_list,
            font_system,
            swash_cache,
            text_layout_cache,
            transparent_clear,
            output,
        );
        if result.is_err() && self.atlas_full {
            self.clear_atlas_cache();
            return self.render_once(
                viewport,
                dirty_bounds,
                display_list,
                font_system,
                swash_cache,
                text_layout_cache,
                transparent_clear,
                output,
            );
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn render_once(
        &mut self,
        viewport: Viewport,
        dirty_bounds: Rect,
        display_list: &DisplayList,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text_layout_cache: &mut HashMap<TextLayoutKey, Buffer>,
        transparent_clear: bool,
        output: &mut Vec<u8>,
    ) -> Result<(), MochiOsBackendError> {
        self.reset()?;
        let scale = valid_scale_factor(viewport.scale_factor);
        self.curve_scale = scale;
        let viewport_bounds = viewport.logical_bounds();
        let damage = if self.frame_valid
            && self.frame_width == viewport.physical_width
            && self.frame_height == viewport.physical_height
        {
            dirty_bounds
                .intersection(viewport_bounds)
                .unwrap_or(viewport_bounds)
        } else {
            viewport_bounds
        };
        self.clips.push(ClipRegion {
            bounds: damage,
            shapes: vec![ClipShape::Rect(damage)],
        });
        for command in display_list.commands() {
            match command {
                DrawCommand::DrawContour {
                    points,
                    fill,
                    stroke,
                    stroke_width,
                } => self.contour(points, *fill, *stroke, *stroke_width, viewport),
                DrawCommand::Clear { color } => {
                    self.solid_rect(
                        viewport.logical_bounds(),
                        if transparent_clear {
                            Color::TRANSPARENT
                        } else {
                            *color
                        },
                        viewport,
                    );
                }
                DrawCommand::FillRect { rect, color } => {
                    for (rect,coverage) in crate::renderer::PixelGrid::new(viewport.scale_factor).coverage(*rect) {
                        self.solid_rect(rect,Color {alpha:(color.alpha as f32*coverage).round() as u8,..*color},viewport);
                    }
                },
                DrawCommand::FillRoundedCornersRect { rect, radii, color } => {
                    self.fan(*rect, *radii, *color, viewport, false)
                }
                DrawCommand::StrokeInsideRoundedCornersRect {
                    rect,
                    radii,
                    color,
                    width,
                } => self.stroke_inside_corners_rect(*rect, *radii, *width, *color, viewport),
                DrawCommand::PushRoundedCornersClip { rect, radii } => {
                    self.push_corners_clip(*rect, Some(*radii))
                }
                DrawCommand::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } => {
                    self.rounded_rect(*rect, *radius, *color, viewport);
                }
                DrawCommand::FillEllipse { rect, color } => {
                    self.ellipse(*rect, *color, viewport);
                }
                DrawCommand::FillPolygon { points, color } => {
                    self.polygon(points, *color, viewport);
                }
                DrawCommand::StrokeRect { rect, color, width } => {
                    self.stroke_rect(*rect, *width, *color, viewport);
                }
                DrawCommand::StrokeInsideRoundedRect {
                    rect,
                    radius,
                    color,
                    width,
                } => {
                    self.stroke_inside_rounded_rect(*rect, *radius, *width, *color, viewport);
                }
                DrawCommand::StrokeRoundedRect {
                    rect,
                    radius,
                    color,
                    width,
                } => {
                    self.stroke_rounded_rect(*rect, *radius, *width, *color, viewport);
                }
                DrawCommand::StrokeEllipse { rect, color, width } => {
                    self.stroke_ellipse(*rect, *width, *color, viewport);
                }
                DrawCommand::DrawText { command } => self.text(
                    command,
                    scale,
                    viewport,
                    font_system,
                    swash_cache,
                    text_layout_cache,
                )?,
                DrawCommand::DrawImage { command } => self.image(command, scale, viewport)?,
                DrawCommand::DrawSvg { command } => self.svg(command, scale, viewport)?,
                DrawCommand::PushClip { rect } => {
                    self.push_clip(*rect, None);
                }
                DrawCommand::PushRoundedClip { rect, radius } => {
                    self.push_clip(*rect, Some(*radius));
                }
                DrawCommand::PopClip => {
                    if self.clips.len() > 1 {
                        self.clips.pop();
                    }
                }
            }
        }
        if self.geometry_failed {
            return Err(MochiOsBackendError::InvalidWindowSize);
        }
        self.encode(viewport, output)?;
        self.frame_width = viewport.physical_width;
        self.frame_height = viewport.physical_height;
        self.frame_valid = true;
        Ok(())
    }

    fn reset(&mut self) -> Result<(), MochiOsBackendError> {
        #[cfg(target_os = "linux")]
        self.external_images.clear();
        self.vertices.clear();
        self.clips.clear();
        self.atlas_dirty_rows = None;
        self.atlas_full = false;
        self.geometry_failed = false;
        if self.atlas.is_empty() {
            let atlas_len = (ATLAS_WIDTH as usize)
                .checked_mul(ATLAS_HEIGHT as usize)
                .and_then(|pixels| pixels.checked_mul(4))
                .ok_or(MochiOsBackendError::ArithmeticOverflow)?;
            self.atlas.resize(atlas_len, 0);
            self.atlas[..4].copy_from_slice(&[255, 255, 255, 255]);
            self.atlas_dirty_rows = Some((0, 1));
        }
        Ok(())
    }

    pub(crate) fn invalidate_fonts(&mut self) {
        self.clear_atlas_cache();
    }

    fn clear_atlas_cache(&mut self) {
        self.atlas.clear();
        self.atlas_x = 2;
        self.atlas_y = 1;
        self.atlas_row_height = 1;
        self.atlas_dirty_rows = None;
        self.glyph_atlas_cache.clear();
        self.empty_glyphs.clear();
        #[cfg(not(target_os = "linux"))]
        self.image_raster_cache.clear();
        self.svg_raster_cache.clear();
        self.frame_valid = false;
        self.atlas_full = false;
    }

    fn atlas_capacity_error(&mut self) -> MochiOsBackendError {
        #[cfg(target_os = "linux")]
        eprintln!(
            "[ViewKit] GPU atlas exhausted: cursor=({}, {}), row_height={}, glyphs={}, images={}, svgs={}",
            self.atlas_x,
            self.atlas_y,
            self.atlas_row_height,
            self.glyph_atlas_cache.len(),
            self.external_images.len(),
            self.svg_raster_cache.len()
        );
        self.atlas_full = true;
        MochiOsBackendError::InvalidWindowSize
    }

    fn encode(
        &mut self,
        viewport: Viewport,
        output: &mut Vec<u8>,
    ) -> Result<(), MochiOsBackendError> {
        let vertex_count = u32::try_from(self.vertices.len())
            .map_err(|_| MochiOsBackendError::ArithmeticOverflow)?;
        let vertex_bytes = self
            .vertices
            .len()
            .checked_mul(VERTEX_STRIDE)
            .ok_or(MochiOsBackendError::ArithmeticOverflow)?;
        let row_bytes = ATLAS_WIDTH as usize * 4;
        let (atlas_data_y, atlas_data_height) = self
            .atlas_dirty_rows
            .map(|(start, end)| (start, end.saturating_sub(start)))
            .unwrap_or((0, 0));
        let atlas_bytes = (ATLAS_WIDTH as usize)
            .checked_mul(atlas_data_height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(MochiOsBackendError::ArithmeticOverflow)?;
        let total = HEADER_LEN
            .checked_add(vertex_bytes)
            .and_then(|size| size.checked_add(atlas_bytes))
            .ok_or(MochiOsBackendError::ArithmeticOverflow)?;
        output.clear();
        output.resize(HEADER_LEN, 0);
        encode_header(
            output,
            viewport.physical_width,
            viewport.physical_height,
            vertex_count,
            ATLAS_WIDTH,
            ATLAS_HEIGHT,
            atlas_data_y,
            atlas_data_height,
        )
        .map_err(|error| {
            #[cfg(target_os = "linux")]
            eprintln!(
                "[ViewKit] GPU scene encoding failed: {error:?}; viewport={}x{}, vertices={vertex_count}",
                viewport.physical_width, viewport.physical_height
            );
            #[cfg(target_os = "linux")]
            if error == mochios_viewkit_gpu_protocol::DecodeError::TooManyVertices {
                return MochiOsBackendError::TooManyVertices {
                    vertices: vertex_count,
                    limit: super::MAX_SCENE_VERTICES,
                };
            }
            MochiOsBackendError::InvalidWindowSize
        })?;
        output.reserve(total.saturating_sub(HEADER_LEN));
        #[cfg(target_endian = "little")]
        output.extend_from_slice(bytemuck::cast_slice(&self.vertices));
        #[cfg(target_endian = "big")]
        {
            for vertex in &self.vertices {
                for value in vertex
                    .position
                    .into_iter()
                    .chain(vertex.uv)
                    .chain(vertex.color)
                {
                    output.extend_from_slice(&value.to_bits().to_le_bytes());
                }
            }
        }
        let atlas_start = atlas_data_y as usize * row_bytes;
        output.extend_from_slice(&self.atlas[atlas_start..atlas_start + atlas_bytes]);
        debug_assert_eq!(output.len(), total);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn vertex_count(&self) -> usize {
        self.vertices.len()
    }
    fn current_clip(&self) -> Rect {
        self.clips
            .last()
            .map(|clip| clip.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    fn push_clip(&mut self, rect: Rect, radius: Option<f32>) {
        self.push_corners_clip(rect, radius.map(|r| [r; 4]));
    }
    fn push_corners_clip(&mut self, rect: Rect, radii: Option<[f32; 4]>) {
        let Some(current) = self.clips.last() else {
            return;
        };
        let bounds = rect
            .intersection(current.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let mut shapes = current.shapes.clone();
        if let Some(radii) = radii {
            let shape = crate::continuous_corner::shape(rect, radii);
            let polygon = crate::continuous_corner::polygon(rect, shape.radii,
                crate::continuous_corner::polygon_segments(shape.max_radius() * self.curve_scale));
            let coverage = crate::gpu_clip::coverage_clip(rect,shape.radii,self.curve_scale);
            if coverage.is_none() { self.geometry_failed = true; }
            shapes.push(ClipShape::Rounded { rect, radii: shape.radii, polygon, coverage });
        } else {
            shapes.push(ClipShape::Rect(rect));
        }
        self.clips.push(ClipRegion { bounds, shapes });
    }

    fn solid_rect(&mut self, rect: Rect, color: Color, viewport: Viewport) {
        let Some(rect) = rect.intersection(self.current_clip()) else {
            return;
        };
        self.quad(
            rect,
            AtlasRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            color,
            viewport,
        );
    }

    fn contour(
        &mut self,
        points: &[crate::geometry::Point],
        fill: Color,
        stroke: Color,
        width: f32,
        viewport: Viewport,
    ) {
        let points = crate::contour::clean(points);
        if points.len() < 3 {
            return;
        }
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let uv = self.uv_center(AtlasRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        });
        let positions = |point: crate::geometry::Point| (point.x, point.y);
        if fill.alpha > 0 {
            let inner = crate::contour::offset(&points, -fringe);
            let outer = crate::contour::offset(&points, fringe);
            for triangle in crate::contour::tessellate(&inner) {
                self.push_triangle(triangle.map(positions), [uv; 3], fill, viewport);
            }
            self.contour_strip(&inner, &outer, fill, transparent(fill), uv, viewport);
        }
        if stroke.alpha > 0 && width.is_finite() && width > 0.0 {
            let half = width * 0.5;
            let aa = fringe.min(half);
            let inner_fade = crate::contour::offset(&points, -half - fringe);
            let inner = crate::contour::offset(&points, -half + aa);
            let outer = crate::contour::offset(&points, half - aa);
            let outer_fade = crate::contour::offset(&points, half + fringe);
            self.contour_strip(
                &inner_fade,
                &inner,
                transparent(stroke),
                stroke,
                uv,
                viewport,
            );
            self.contour_strip(&inner, &outer, stroke, stroke, uv, viewport);
            self.contour_strip(
                &outer,
                &outer_fade,
                stroke,
                transparent(stroke),
                uv,
                viewport,
            );
        }
    }

    fn contour_strip(
        &mut self,
        inner: &[crate::geometry::Point],
        outer: &[crate::geometry::Point],
        inside: Color,
        outside: Color,
        uv: [f32; 2],
        viewport: Viewport,
    ) {
        let p = |point: crate::geometry::Point| (point.x, point.y);
        for i in 0..inner.len() {
            let next = (i + 1) % inner.len();
            self.push_triangle_colors(
                [p(inner[i]), p(outer[i]), p(outer[next])],
                [uv; 3],
                [inside, outside, outside],
                viewport,
            );
            self.push_triangle_colors(
                [p(inner[i]), p(outer[next]), p(inner[next])],
                [uv; 3],
                [inside, outside, inside],
                viewport,
            );
        }
    }

    fn rounded_rect(&mut self, rect: Rect, radius: f32, color: Color, viewport: Viewport) {
        self.fan(rect, [radius; 4], color, viewport, false);
    }

    fn ellipse(&mut self, rect: Rect, color: Color, viewport: Viewport) {
        self.fan(
            rect,
            [rect.size.width.min(rect.size.height) * 0.5; 4],
            color,
            viewport,
            true,
        );
    }

    fn polygon(&mut self, points: &[Point], color: Color, viewport: Viewport) {
        if points.len() < 3 {
            return;
        }

        let inner = offset_polygon(points, -0.5);
        let outer = offset_polygon(points, 0.5);
        let triangles = triangulate_for_fill(points, &inner);

        let white = AtlasRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };

        let uv = self.uv_center(white);

        for triangle in triangles {
            self.push_triangle(
                [
                    (triangle[0].x, triangle[0].y),
                    (triangle[1].x, triangle[1].y),
                    (triangle[2].x, triangle[2].y),
                ],
                [uv; 3],
                color,
                viewport,
            );
        }

        let clear = transparent(color);

        for index in 0..inner.len() {
            let next = (index + 1) % inner.len();

            self.push_triangle_colors(
                [
                    (inner[index].x, inner[index].y),
                    (outer[index].x, outer[index].y),
                    (outer[next].x, outer[next].y),
                ],
                [uv; 3],
                [color, clear, clear],
                viewport,
            );

            self.push_triangle_colors(
                [
                    (inner[index].x, inner[index].y),
                    (outer[next].x, outer[next].y),
                    (inner[next].x, inner[next].y),
                ],
                [uv; 3],
                [color, clear, color],
                viewport,
            );
        }
    }

    fn fan(
        &mut self,
        rect: Rect,
        radii: [f32; 4],
        color: Color,
        viewport: Viewport,
        ellipse: bool,
    ) {
        let shape = crate::continuous_corner::shape(rect, radii);
        let radius = shape.max_radius();
        if rect.intersection(self.current_clip()).is_none() {
            return;
        }
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let inner_rect = inset_rect(rect, fringe);
        let outer_rect = rect.expanded(fringe);
        let center = (
            inner_rect.origin.x + inner_rect.size.width * 0.5,
            inner_rect.origin.y + inner_rect.size.height * 0.5,
        );
        let segments = crate::continuous_corner::polygon_segments(
            (radius + fringe) * valid_scale_factor(viewport.scale_factor),
        );
        let points = if ellipse {
            ellipse_points(inner_rect)
        } else {
            crate::continuous_corner::polygon_offset(rect, shape.radii, segments, -fringe)
        };
        let outer = if ellipse {
            ellipse_points(outer_rect)
        } else {
            crate::continuous_corner::polygon_offset(rect, shape.radii, segments, fringe)
        };
        if points.len() < 3 {
            return;
        }
        let white = AtlasRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let uv = self.uv_center(white);
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            self.push_triangle(
                [(center.0, center.1), points[index], points[next]],
                [uv; 3],
                color,
                viewport,
            );
            self.push_triangle_colors(
                [points[index], outer[index], outer[next]],
                [uv; 3],
                [color, transparent(color), transparent(color)],
                viewport,
            );
            self.push_triangle_colors(
                [points[index], outer[next], points[next]],
                [uv; 3],
                [color, transparent(color), color],
                viewport,
            );
        }
    }

    fn stroke_rect(&mut self, rect: Rect, width: f32, color: Color, viewport: Viewport) {
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        self.solid_rect(
            Rect::new(
                rect.origin.x - half,
                rect.origin.y - half,
                rect.size.width + width,
                width,
            ),
            color,
            viewport,
        );
        self.solid_rect(
            Rect::new(
                rect.origin.x - half,
                rect.origin.y + rect.size.height - half,
                rect.size.width + width,
                width,
            ),
            color,
            viewport,
        );
        self.solid_rect(
            Rect::new(
                rect.origin.x - half,
                rect.origin.y + half,
                width,
                (rect.size.height - width).max(0.0),
            ),
            color,
            viewport,
        );
        self.solid_rect(
            Rect::new(
                rect.origin.x + rect.size.width - half,
                rect.origin.y + half,
                width,
                (rect.size.height - width).max(0.0),
            ),
            color,
            viewport,
        );
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
        viewport: Viewport,
    ) {
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let opaque_inset = half.min(fringe);
        let segments = crate::continuous_corner::polygon_segments(
            (radius + half + fringe) * valid_scale_factor(viewport.scale_factor),
        );
        let outer_transparent = rounded_points_at_offset(rect, radius, half + fringe, segments);
        let outer_opaque = rounded_points_at_offset(rect, radius, half - opaque_inset, segments);
        let inner_opaque = rounded_points_at_offset(rect, radius, -half + opaque_inset, segments);
        let inner_transparent = rounded_points_at_offset(rect, radius, -half - fringe, segments);
        self.anti_aliased_ring(
            &outer_transparent,
            &outer_opaque,
            &inner_opaque,
            &inner_transparent,
            color,
            viewport,
        );
    }

    fn stroke_inside_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
        viewport: Viewport,
    ) {
        self.stroke_inside_corners_rect(rect, [radius; 4], width, color, viewport);
    }
    fn stroke_inside_corners_rect(
        &mut self,
        rect: Rect,
        radii: [f32; 4],
        width: f32,
        color: Color,
        viewport: Viewport,
    ) {
        let shape = crate::continuous_corner::shape(rect, radii);
        let radius = shape.max_radius();
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        if width >= rect.size.width.min(rect.size.height) * 0.5 {
            self.fan(rect, shape.radii, color, viewport, false);
            return;
        }
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let aa = fringe.min(width * 0.5);
        let n = crate::continuous_corner::polygon_segments(
            (radius + fringe) * valid_scale_factor(viewport.scale_factor),
        );
        let outer_fade = crate::continuous_corner::polygon_offset(rect, shape.radii, n, fringe);
        let outer = crate::continuous_corner::polygon_offset(rect, shape.radii, n, -aa);
        let inner = crate::continuous_corner::polygon_offset(rect, shape.radii, n, -width + aa);
        let inner_fade =
            crate::continuous_corner::polygon_offset(rect, shape.radii, n, -width - fringe);
        self.anti_aliased_ring(&outer_fade, &outer, &inner, &inner_fade, color, viewport);
    }

    fn stroke_ellipse(&mut self, rect: Rect, width: f32, color: Color, viewport: Viewport) {
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let opaque_inset = half.min(fringe);
        let outer_transparent = ellipse_points(offset_rect(rect, half + fringe));
        let outer_opaque = ellipse_points(offset_rect(rect, half - opaque_inset));
        let inner_opaque = ellipse_points(offset_rect(rect, -half + opaque_inset));
        let inner_transparent = ellipse_points(offset_rect(rect, -half - fringe));
        self.anti_aliased_ring(
            &outer_transparent,
            &outer_opaque,
            &inner_opaque,
            &inner_transparent,
            color,
            viewport,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn anti_aliased_ring(
        &mut self,
        outer_transparent: &[(f32, f32)],
        outer_opaque: &[(f32, f32)],
        inner_opaque: &[(f32, f32)],
        inner_transparent: &[(f32, f32)],
        color: Color,
        viewport: Viewport,
    ) {
        let point_count = outer_transparent.len();
        if point_count < 3
            || outer_opaque.len() != point_count
            || inner_opaque.len() != point_count
            || inner_transparent.len() != point_count
        {
            return;
        }
        let uv = self.uv_center(AtlasRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        });
        let clear = transparent(color);
        let has_opaque_strip = outer_opaque != inner_opaque;
        for i in 0..point_count {
            let n = (i + 1) % point_count;
            self.push_triangle_colors(
                [outer_transparent[i], outer_opaque[i], outer_opaque[n]],
                [uv; 3],
                [clear, color, color],
                viewport,
            );
            self.push_triangle_colors(
                [outer_transparent[i], outer_opaque[n], outer_transparent[n]],
                [uv; 3],
                [clear, color, clear],
                viewport,
            );
            if has_opaque_strip {
                self.push_triangle(
                    [outer_opaque[i], outer_opaque[n], inner_opaque[n]],
                    [uv; 3],
                    color,
                    viewport,
                );
                self.push_triangle(
                    [outer_opaque[i], inner_opaque[n], inner_opaque[i]],
                    [uv; 3],
                    color,
                    viewport,
                );
            }
            self.push_triangle_colors(
                [inner_opaque[i], inner_opaque[n], inner_transparent[n]],
                [uv; 3],
                [color, color, clear],
                viewport,
            );
            self.push_triangle_colors(
                [inner_opaque[i], inner_transparent[n], inner_transparent[i]],
                [uv; 3],
                [color, clear, clear],
                viewport,
            );
        }
    }

    fn image(
        &mut self,
        command: &ImageCommand,
        scale: f32,
        viewport: Viewport,
    ) -> Result<(), MochiOsBackendError> {
        if command.bounds.intersection(self.current_clip()).is_none() {
            return Ok(());
        }
        use crate::draw_command::ImageSampling;
        let width = (command.bounds.size.width * scale).ceil() as u32;
        let height = (command.bounds.size.height * scale).ceil() as u32;
        let image = if command.sampling == ImageSampling::Bicubic {
            crate::image_sampling::prepare(&command.image, width, height, command.sampling)
                .ok_or(MochiOsBackendError::InvalidWindowSize)?
        } else {
            command.image.clone()
        };
        #[cfg(target_os = "linux")]
        {
            let start = self.vertices.len() as u32;
            self.textured_quad_uv(
                command.bounds,
                (0.0, 0.0, 1.0, 1.0),
                command.opacity,
                viewport,
            );
            let end = self.vertices.len() as u32;
            if end > start {
                self.external_images.push(ExternalImage {
                    image,
                    sampling: command.sampling,
                    vertices: start..end,
                });
            }
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        {
            // The native shared atlas has a linear sampler. A nearest draw is
            // exact after 1:1 preparation only on integral physical bounds;
            // fractional nearest draws use the correct CPU path instead.
            let image = if command.sampling == ImageSampling::Nearest {
                if [
                    command.bounds.origin.x * scale,
                    command.bounds.origin.y * scale,
                    command.bounds.size.width * scale,
                    command.bounds.size.height * scale,
                ]
                .iter()
                .any(|v| !v.is_finite() || (*v - v.round()).abs() > 0.0001)
                {
                    return Err(MochiOsBackendError::InvalidWindowSize);
                }
                crate::image_sampling::prepare(&image, width, height, command.sampling)
                    .ok_or(MochiOsBackendError::InvalidWindowSize)?
            } else {
                image
            };
            let atlas = if let Some(entry) = self
                .image_raster_cache
                .iter()
                .find(|entry| entry.image == image)
            {
                entry.atlas
            } else {
                if self.image_raster_cache.len() >= IMAGE_RASTER_CACHE_CAPACITY {
                    return Err(self.atlas_capacity_error());
                }
                let pixels = rgba_to_bgra(image.premultiplied_rgba8());
                let atlas =
                    self.pack_bgra(image.width(), image.height(), &pixels)?;
                self.image_raster_cache.push(ImageRasterCacheEntry {
                    image: image.clone(),
                    atlas,
                });
                atlas
            };
            self.textured_quad(command.bounds, atlas, command.opacity, viewport);
            Ok(())
        }
    }

    fn svg(
        &mut self,
        command: &SvgCommand,
        scale: f32,
        viewport: Viewport,
    ) -> Result<(), MochiOsBackendError> {
        if command.bounds.intersection(self.current_clip()).is_none() {
            return Ok(());
        }
        let output_bounds = pixel_aligned_rect(scale_rect(command.bounds, scale));
        let width = output_bounds.size.width as u32;
        let height = output_bounds.size.height as u32;
        let atlas = if let Some(entry) = self.svg_raster_cache.iter().find(|entry| {
            entry.svg == command.svg
                && entry.width == width
                && entry.height == height
                && entry.tint == command.tint
        }) {
            entry.atlas
        } else {
            if self.svg_raster_cache.len() >= SVG_RASTER_CACHE_CAPACITY {
                return Err(self.atlas_capacity_error());
            }
            let raster_scale = svg_raster_scale(width, height);
            let raster_width = width.saturating_mul(raster_scale);
            let raster_height = height.saturating_mul(raster_scale);
            let mut pixmap = Pixmap::new(raster_width, raster_height)
                .ok_or(MochiOsBackendError::InvalidWindowSize)?;
            let transform = Transform::from_scale(
                raster_width as f32 / command.svg.width(),
                raster_height as f32 / command.svg.height(),
            );
            resvg::render(command.svg.tree(), transform, &mut pixmap.as_mut());
            if let Some(tint) = command.tint {
                for pixel in pixmap.data_mut().chunks_exact_mut(4) {
                    let alpha = ((u16::from(pixel[3]) * u16::from(tint.alpha) + 127) / 255) as u8;
                    pixel[0] = ((u16::from(tint.red) * u16::from(alpha) + 127) / 255) as u8;
                    pixel[1] = ((u16::from(tint.green) * u16::from(alpha) + 127) / 255) as u8;
                    pixel[2] = ((u16::from(tint.blue) * u16::from(alpha) + 127) / 255) as u8;
                    pixel[3] = alpha;
                }
            }
            let rgba = downsample_premultiplied_rgba(
                pixmap.data(),
                raster_width,
                raster_height,
                width,
                height,
            );
            let pixels = rgba_to_bgra(&rgba);
            let atlas = self.pack_bgra(width, height, &pixels)?;
            self.svg_raster_cache.push(SvgRasterCacheEntry {
                svg: command.svg.clone(),
                width,
                height,
                tint: command.tint,
                atlas,
            });
            atlas
        };
        self.textured_quad(
            scale_rect(output_bounds, 1.0 / scale),
            atlas,
            command.opacity,
            viewport,
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        command: &TextCommand,
        scale: f32,
        viewport: Viewport,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        layout_cache: &mut HashMap<TextLayoutKey, Buffer>,
    ) -> Result<(), MochiOsBackendError> {
        if command.text.is_empty() {
            return Ok(());
        }
        if command.bounds.intersection(self.current_clip()).is_none() {
            return Ok(());
        }
        crate::font::ensure_requested_face(font_system, &command.font_family);
        let create_buffer = |font_system: &mut FontSystem| {
            let font_size = (command.font_size * scale).max(1.0);
            let line_height = (command.line_height * scale).max(font_size);
            let mut buffer = Buffer::new(font_system, Metrics::new(font_size, line_height));
            let mut borrowed = buffer.borrow_with(font_system);
            borrowed.set_size(
                Some(command.bounds.size.width * scale),
                Some(command.bounds.size.height * scale),
            );
            let attrs = Attrs::new()
                .family(resolve_font_family(command.font_family.as_str()))
                .weight(Weight(command.weight.clamp(1, 1000)));
            crate::typography::shape_label(
                &mut borrowed,
                command.text.as_str(),
                &attrs,
                Shaping::Advanced,
                command.alignment.to_cosmic(),
            );
            drop(borrowed);
            buffer
        };
        let key = TextLayoutKey::new(command, scale);
        if !layout_cache.contains_key(&key) {
            if layout_cache.len() >= TEXT_LAYOUT_CACHE_CAPACITY {
                layout_cache.clear();
            }
            layout_cache.insert(key.clone(), create_buffer(font_system));
        }
        let Some(buffer) = layout_cache.get_mut(&key) else {
            return Ok(());
        };
        if !command.cache_layout {
            let mut borrowed = buffer.borrow_with(font_system);
            borrowed.set_size(
                Some(command.bounds.size.width * scale),
                Some(command.bounds.size.height * scale),
            );
            let attrs = Attrs::new()
                .family(resolve_font_family(command.font_family.as_str()))
                .weight(Weight(command.weight.clamp(1, 1000)));
            crate::typography::shape_label(
                &mut borrowed,
                command.text.as_str(),
                &attrs,
                Shaping::Advanced,
                command.alignment.to_cosmic(),
            );
        }
        let origin_x =
            crate::renderer::PixelGrid::new(scale as f64).physical(command.bounds.origin.x);
        let origin_y = command.bounds.origin.y * scale;
        let mut borrowed = buffer.borrow_with(font_system);
        let mut glyphs = Vec::new();
        for run in borrowed.layout_runs() {
            let baseline_y = crate::renderer::PixelGrid::new(1.0).physical(origin_y + run.line_y);
            for glyph in run.glyphs {
                glyphs.push(glyph.physical((origin_x, baseline_y), 1.0));
            }
        }
        drop(borrowed);
        let text_color = CosmicColor::rgba(
            command.color.red,
            command.color.green,
            command.color.blue,
            command.color.alpha,
        );
        self.push_clip(command.bounds, None);
        for glyph in glyphs {
            let atlas_key = GlyphAtlasKey {
                cache_key: glyph.cache_key,
                color: u32::from_be_bytes([
                    command.color.red,
                    command.color.green,
                    command.color.blue,
                    command.color.alpha,
                ]),
            };
            let entry = if let Some(entry) = self.glyph_atlas_cache.get(&atlas_key) {
                *entry
            } else {
                // Atlas entries already own the pixels. Avoid retaining another
                // bitmap for every distinct glyph seen throughout the session.
                if self.empty_glyphs.contains(&glyph.cache_key) {
                    continue;
                }
                let Some(image) = swash_cache.get_image_uncached(font_system, glyph.cache_key)
                    .filter(|image| image.placement.width > 0 && image.placement.height > 0)
                else {
                    // Non-marking glyphs consume no atlas space, so bound them independently.
                    if self.empty_glyphs.len() >= 256 {
                        self.empty_glyphs.clear();
                    }
                    self.empty_glyphs.insert(glyph.cache_key);
                    continue;
                };
                let atlas = self.pack_glyph(&image, text_color)?;
                let entry = GlyphAtlasEntry {
                    atlas,
                    left: image.placement.left,
                    top: image.placement.top,
                };
                self.glyph_atlas_cache.insert(atlas_key, entry);
                entry
            };
            let rect = Rect::new(
                (glyph.x + entry.left) as f32,
                (glyph.y - entry.top) as f32,
                entry.atlas.width as f32,
                entry.atlas.height as f32,
            );
            self.textured_quad(scale_rect(rect, 1.0 / scale), entry.atlas, 1.0, viewport);
        }
        self.clips.pop();
        Ok(())
    }

    fn textured_quad(&mut self, rect: Rect, atlas: AtlasRect, opacity: f32, viewport: Viewport) {
        self.textured_quad_uv(rect, self.uv_bounds(atlas), opacity, viewport);
    }

    fn textured_quad_uv(
        &mut self,
        rect: Rect,
        uv_bounds: (f32, f32, f32, f32),
        opacity: f32,
        viewport: Viewport,
    ) {
        let original = rect;
        let Some(rect) = original.intersection(self.current_clip()) else {
            return;
        };
        let (u0, v0, u1, v1) = uv_bounds;
        let left = (rect.origin.x - original.origin.x) / original.size.width;
        let top = (rect.origin.y - original.origin.y) / original.size.height;
        let right = (rect.origin.x + rect.size.width - original.origin.x) / original.size.width;
        let bottom = (rect.origin.y + rect.size.height - original.origin.y) / original.size.height;
        let uv = [
            [u0 + (u1 - u0) * left, v0 + (v1 - v0) * top],
            [u0 + (u1 - u0) * right, v0 + (v1 - v0) * top],
            [u0 + (u1 - u0) * right, v0 + (v1 - v0) * bottom],
            [u0 + (u1 - u0) * left, v0 + (v1 - v0) * bottom],
        ];
        let p = [
            (rect.origin.x, rect.origin.y),
            (rect.origin.x + rect.size.width, rect.origin.y),
            (
                rect.origin.x + rect.size.width,
                rect.origin.y + rect.size.height,
            ),
            (rect.origin.x, rect.origin.y + rect.size.height),
        ];
        let color = Color {
            red: 255,
            green: 255,
            blue: 255,
            alpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
        };
        self.push_triangle([p[0], p[1], p[2]], [uv[0], uv[1], uv[2]], color, viewport);
        self.push_triangle([p[0], p[2], p[3]], [uv[0], uv[2], uv[3]], color, viewport);
    }

    fn quad(&mut self, rect: Rect, atlas: AtlasRect, color: Color, viewport: Viewport) {
        if rect.size.width <= 0.0 || rect.size.height <= 0.0 {
            return;
        }
        let uv = self.uv_center(atlas);
        let p = [
            (rect.origin.x, rect.origin.y),
            (rect.origin.x + rect.size.width, rect.origin.y),
            (
                rect.origin.x + rect.size.width,
                rect.origin.y + rect.size.height,
            ),
            (rect.origin.x, rect.origin.y + rect.size.height),
        ];
        self.push_triangle([p[0], p[1], p[2]], [uv; 3], color, viewport);
        self.push_triangle([p[0], p[2], p[3]], [uv; 3], color, viewport);
    }

    fn push_triangle(
        &mut self,
        positions: [(f32, f32); 3],
        uv: [[f32; 2]; 3],
        color: Color,
        viewport: Viewport,
    ) {
        self.push_triangle_colors(positions, uv, [color; 3], viewport);
    }

    fn push_triangle_colors(
        &mut self,
        positions: [(f32, f32); 3],
        uv: [[f32; 2]; 3],
        colors: [Color; 3],
        viewport: Viewport,
    ) {
        // Closely sampled contours can repeat a point at square corners
        // and at capsule joins. These triangles cover no pixels.
        let [a, b, c] = positions;
        if a == b || b == c || a == c || colors.iter().all(|color| color.alpha == 0) {
            return;
        }
        let Some(clip) = self.clips.last() else {
            return;
        };
        if positions.iter().all(|p| p.0 <= clip.bounds.origin.x)
            || positions.iter().all(|p| p.1 <= clip.bounds.origin.y)
            || positions
                .iter()
                .all(|p| p.0 >= clip.bounds.origin.x + clip.bounds.size.width)
            || positions
                .iter()
                .all(|p| p.1 >= clip.bounds.origin.y + clip.bounds.size.height)
        {
            return;
        }
        let triangle: [_; 3] = core::array::from_fn(|index| ClipVertex {
            position: positions[index],
            uv: uv[index],
            color: premultiplied_color(colors[index]),
        });
        let fringe = 0.5 / valid_scale_factor(viewport.scale_factor);
        let fully_inside =
            |shape: &ClipShape, vertex: &ClipVertex| shape.fully_contains(vertex.position, fringe);
        if clip
            .shapes
            .iter()
            .all(|shape| triangle.iter().all(|v| fully_inside(shape, v)))
        {
            for vertex in triangle {
                self.push_clipped_vertex(vertex, viewport);
            }
            return;
        }
        let mut triangles = vec![triangle];
        for shape in &clip.shapes {
            let mut next = Vec::new();
            for triangle in triangles {
                if triangle.iter().all(|v| fully_inside(shape,v)) {next.push(triangle);continue;}
                match shape {
                    ClipShape::Rect(rect) => {
                        let polygon=clip_polygon(triangle.to_vec(), &[
                            (rect.origin.x,rect.origin.y),
                            (rect.origin.x+rect.size.width,rect.origin.y),
                            (rect.origin.x+rect.size.width,rect.origin.y+rect.size.height),
                            (rect.origin.x,rect.origin.y+rect.size.height)]);
                        for i in 1..polygon.len().saturating_sub(1) {
                            next.push([polygon[0],polygon[i],polygon[i+1]]);
                        }
                    }
                    ClipShape::Rounded {rect,coverage,..} => {
                        use mochios_viewkit_gpu_protocol::coverage::Vertex as CoverageVertex;
                        let input=triangle.map(|v| CoverageVertex {position:[v.position.0-rect.origin.x,v.position.1-rect.origin.y], uv:v.uv,color:v.color});
                        let Some(output)=coverage.as_ref().and_then(|c| c.triangle(input,fringe)) else {
                            self.geometry_failed=true;return;
                        };
                        next.extend(output.into_iter().map(|t| t.map(|v| ClipVertex {position:(v.position[0]+rect.origin.x,v.position[1]+rect.origin.y),uv:v.uv,color:v.color})));
                    }
                }
                if next.len()>8192 {self.geometry_failed=true;return;}
            }
            triangles=next;
        }
        for triangle in triangles {
            for vertex in triangle {
                self.push_clipped_vertex(vertex, viewport);
            }
        }
    }

    fn push_clipped_vertex(&mut self, vertex: ClipVertex, viewport: Viewport) {
        let scale = valid_scale_factor(viewport.scale_factor);
        let x = vertex.position.0 * scale / viewport.physical_width as f32 * 2.0 - 1.0;
        let y = vertex.position.1 * scale / viewport.physical_height as f32 * 2.0 - 1.0;
        self.vertices.push(Vertex {
            position: [x, y, 0.0],
            uv: vertex.uv,
            color: vertex.color,
        });
    }

    fn pack_bgra(
        &mut self,
        width: u32,
        height: u32,
        bgra: &[u8],
    ) -> Result<AtlasRect, MochiOsBackendError> {
        let expected = width as usize * height as usize * 4;
        if width == 0
            || height == 0
            || bgra.len() < expected
            || width > ATLAS_WIDTH
            || height > ATLAS_HEIGHT
        {
            #[cfg(target_os = "linux")]
            eprintln!(
                "[ViewKit] invalid GPU atlas image: {width}x{height}, bytes={}, atlas={}x{}",
                bgra.len(),
                ATLAS_WIDTH,
                ATLAS_HEIGHT
            );
            return Err(MochiOsBackendError::InvalidWindowSize);
        }
        if self.atlas_x + width > ATLAS_WIDTH {
            self.atlas_x = 1;
            self.atlas_y = self.atlas_y.saturating_add(self.atlas_row_height);
            self.atlas_row_height = 0;
        }
        if self.atlas_y + height > ATLAS_HEIGHT {
            return Err(self.atlas_capacity_error());
        }
        let rect = AtlasRect {
            x: self.atlas_x,
            y: self.atlas_y,
            width,
            height,
        };
        for y in 0..height as usize {
            let source = y * width as usize * 4;
            let target = ((rect.y as usize + y) * ATLAS_WIDTH as usize + rect.x as usize) * 4;
            let byte_width = width as usize * 4;
            self.atlas[target..target + byte_width]
                .copy_from_slice(&bgra[source..source + byte_width]);
        }
        self.atlas_x = self.atlas_x.saturating_add(width + 1);
        self.atlas_row_height = self.atlas_row_height.max(height + 1);
        self.mark_atlas_dirty(rect.y, rect.height);
        Ok(rect)
    }

    fn pack_glyph(
        &mut self,
        image: &SwashImage,
        color: CosmicColor,
    ) -> Result<AtlasRect, MochiOsBackendError> {
        let width = image.placement.width;
        let height = image.placement.height;
        if width == 0 || height == 0 || width > ATLAS_WIDTH || height > ATLAS_HEIGHT {
            #[cfg(target_os = "linux")]
            eprintln!(
                "[ViewKit] invalid GPU glyph: {width}x{height}, bytes={}, atlas={}x{}",
                image.data.len(),
                ATLAS_WIDTH,
                ATLAS_HEIGHT
            );
            return Err(MochiOsBackendError::InvalidWindowSize);
        }
        if self.atlas_x + width > ATLAS_WIDTH {
            self.atlas_x = 1;
            self.atlas_y = self.atlas_y.saturating_add(self.atlas_row_height);
            self.atlas_row_height = 0;
        }
        if self.atlas_y + height > ATLAS_HEIGHT {
            return Err(self.atlas_capacity_error());
        }
        let rect = AtlasRect {
            x: self.atlas_x,
            y: self.atlas_y,
            width,
            height,
        };
        let pixel_count = width as usize * height as usize;
        let (red, green, blue, base_alpha) = color.as_rgba_tuple();
        match image.content {
            SwashContent::Mask => {
                if image.data.len() < pixel_count {
                    return Err(MochiOsBackendError::InvalidWindowSize);
                }
                for index in 0..pixel_count {
                    let alpha =
                        ((u16::from(image.data[index]) * u16::from(base_alpha) + 127) / 255) as u8;
                    let target_x = index % width as usize;
                    let target_y = index / width as usize;
                    let target = ((rect.y as usize + target_y) * ATLAS_WIDTH as usize
                        + rect.x as usize
                        + target_x)
                        * 4;
                    self.atlas[target..target + 4].copy_from_slice(&[
                        premultiply(blue, alpha),
                        premultiply(green, alpha),
                        premultiply(red, alpha),
                        alpha,
                    ]);
                }
            }
            SwashContent::Color => {
                if image.data.len() < pixel_count.saturating_mul(4) {
                    return Err(MochiOsBackendError::InvalidWindowSize);
                }
                for index in 0..pixel_count {
                    let source = index * 4;
                    let alpha = image.data[source + 3];
                    let target_x = index % width as usize;
                    let target_y = index / width as usize;
                    let target = ((rect.y as usize + target_y) * ATLAS_WIDTH as usize
                        + rect.x as usize
                        + target_x)
                        * 4;
                    self.atlas[target..target + 4].copy_from_slice(&[
                        premultiply(image.data[source + 2], alpha),
                        premultiply(image.data[source + 1], alpha),
                        premultiply(image.data[source], alpha),
                        alpha,
                    ]);
                }
            }
            SwashContent::SubpixelMask => {
                if image.data.len() < pixel_count.saturating_mul(4) {
                    return Err(MochiOsBackendError::InvalidWindowSize);
                }
                for index in 0..pixel_count {
                    let source = index * 4;
                    let red_alpha = combine_alpha(image.data[source], base_alpha);
                    let green_alpha = combine_alpha(image.data[source + 1], base_alpha);
                    let blue_alpha = combine_alpha(image.data[source + 2], base_alpha);
                    let alpha = red_alpha.max(green_alpha).max(blue_alpha);
                    let target_x = index % width as usize;
                    let target_y = index / width as usize;
                    let target = ((rect.y as usize + target_y) * ATLAS_WIDTH as usize
                        + rect.x as usize
                        + target_x)
                        * 4;
                    self.atlas[target..target + 4].copy_from_slice(&[
                        premultiply(blue, blue_alpha),
                        premultiply(green, green_alpha),
                        premultiply(red, red_alpha),
                        alpha,
                    ]);
                }
            }
        }
        self.atlas_x = self.atlas_x.saturating_add(width + 1);
        self.atlas_row_height = self.atlas_row_height.max(height + 1);
        self.mark_atlas_dirty(rect.y, rect.height);
        Ok(rect)
    }

    fn mark_atlas_dirty(&mut self, y: u32, height: u32) {
        let end = y.saturating_add(height).min(ATLAS_HEIGHT);
        if y >= end {
            return;
        }
        self.atlas_dirty_rows = Some(match self.atlas_dirty_rows {
            Some((start, previous_end)) => (start.min(y), previous_end.max(end)),
            None => (y, end),
        });
    }

    fn uv_center(&self, rect: AtlasRect) -> [f32; 2] {
        [
            (rect.x as f32 + 0.5) / ATLAS_WIDTH as f32,
            (rect.y as f32 + 0.5) / ATLAS_HEIGHT as f32,
        ]
    }

    fn uv_bounds(&self, rect: AtlasRect) -> (f32, f32, f32, f32) {
        (
            rect.x as f32 / ATLAS_WIDTH as f32,
            rect.y as f32 / ATLAS_HEIGHT as f32,
            (rect.x + rect.width) as f32 / ATLAS_WIDTH as f32,
            (rect.y + rect.height) as f32 / ATLAS_HEIGHT as f32,
        )
    }
}

fn scale_rect(rect: Rect, scale: f32) -> Rect {
    Rect::new(
        rect.origin.x * scale,
        rect.origin.y * scale,
        rect.size.width * scale,
        rect.size.height * scale,
    )
}

fn pixel_aligned_rect(rect: Rect) -> Rect {
    let left = rect.origin.x.round();
    let top = rect.origin.y.round();
    let right = (rect.origin.x + rect.size.width).round().max(left + 1.0);
    let bottom = (rect.origin.y + rect.size.height).round().max(top + 1.0);
    Rect::new(left, top, right - left, bottom - top)
}

fn inset_rect(rect: Rect, inset: f32) -> Rect {
    Rect::new(
        rect.origin.x + inset,
        rect.origin.y + inset,
        (rect.size.width - inset * 2.0).max(0.0),
        (rect.size.height - inset * 2.0).max(0.0),
    )
}

fn offset_rect(rect: Rect, offset: f32) -> Rect {
    if offset >= 0.0 {
        rect.expanded(offset)
    } else {
        inset_rect(rect, -offset)
    }
}

fn rounded_points_at_offset(
    rect: Rect,
    radius: f32,
    offset: f32,
    segments: usize,
) -> Vec<(f32, f32)> {
    crate::continuous_corner::polygon_offset(rect, [radius; 4], segments, offset)
}

fn transparent(color: Color) -> Color {
    Color { alpha: 0, ..color }
}

fn rgba_to_bgra(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    bgra
}

fn premultiply(channel: u8, alpha: u8) -> u8 {
    ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8
}

fn combine_alpha(mask: u8, alpha: u8) -> u8 {
    ((u16::from(mask) * u16::from(alpha) + 127) / 255) as u8
}

fn svg_raster_scale(width: u32, height: u32) -> u32 {
    let longest_edge = width.max(height);
    if longest_edge <= 32 {
        4
    } else if longest_edge <= 64 {
        2
    } else {
        1
    }
}

fn downsample_premultiplied_rgba(
    pixels: &[u8],
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
) -> Vec<u8> {
    if source_width == width && source_height == height {
        return pixels.to_vec();
    }
    let scale_x = source_width / width;
    let scale_y = source_height / height;
    let sample_count = scale_x.saturating_mul(scale_y).max(1);
    let mut output = vec![0; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0_u32; 4];
            for sample_y in 0..scale_y {
                for sample_x in 0..scale_x {
                    let source_x = x * scale_x + sample_x;
                    let source_y = y * scale_y + sample_y;
                    let source = ((source_y * source_width + source_x) * 4) as usize;
                    for channel in 0..4 {
                        sum[channel] += u32::from(pixels[source + channel]);
                    }
                }
            }
            let target = ((y * width + x) * 4) as usize;
            for channel in 0..4 {
                output[target + channel] = ((sum[channel] + sample_count / 2) / sample_count) as u8;
            }
        }
    }
    output
}

fn ellipse_points(rect: Rect) -> Vec<(f32, f32)> {
    let center_x = rect.origin.x + rect.size.width * 0.5;
    let center_y = rect.origin.y + rect.size.height * 0.5;
    let rx = rect.size.width * 0.5;
    let ry = rect.size.height * 0.5;
    (0..CURVE_SEGMENTS)
        .map(|index| {
            let angle = core::f32::consts::TAU * index as f32 / CURVE_SEGMENTS as f32;
            (center_x + angle.cos() * rx, center_y + angle.sin() * ry)
        })
        .collect()
}

fn triangulate_polygon(points: &[Point]) -> Vec<[Point; 3]> {
    const EPSILON: f32 = 0.00001;

    if points.len() < 3 {
        return Vec::new();
    }

    let mut points = remove_duplicate_points(points, EPSILON);

    if points.len() < 3 {
        return Vec::new();
    }

    remove_collinear_points(&mut points, EPSILON);

    if points.len() < 3 {
        return Vec::new();
    }

    let counter_clockwise = polygon_signed_area(&points) > 0.0;
    let mut indices: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2));

    while indices.len() > 3 {
        let mut clipped = false;

        for index in 0..indices.len() {
            let previous = indices[(index + indices.len() - 1) % indices.len()];
            let current = indices[index];
            let next = indices[(index + 1) % indices.len()];

            let a = points[previous];
            let b = points[current];
            let c = points[next];

            let cross = cross_product(a, b, c);

            if cross.abs() <= EPSILON {
                indices.remove(index);
                clipped = true;
                break;
            }

            if counter_clockwise {
                if cross < 0.0 {
                    continue;
                }
            } else if cross > 0.0 {
                continue;
            }

            let contains_point = indices.iter().copied().any(|candidate| {
                if candidate == previous || candidate == current || candidate == next {
                    return false;
                }

                point_strictly_in_triangle(points[candidate], a, b, c, EPSILON)
            });

            if contains_point {
                continue;
            }

            triangles.push([a, b, c]);
            indices.remove(index);
            clipped = true;
            break;
        }

        if !clipped {
            break;
        }
    }

    if indices.len() == 3 {
        triangles.push([points[indices[0]], points[indices[1]], points[indices[2]]]);
    }

    triangles
}

fn normalized_polygon(points: &[Point]) -> Vec<Point> {
    const EPSILON: f32 = 0.00001;
    let mut normalized = remove_duplicate_points(points, EPSILON);
    remove_collinear_points(&mut normalized, EPSILON);
    normalized
}

fn complete_triangulation(points: &[Point]) -> Option<Vec<[Point; 3]>> {
    let normalized = normalized_polygon(points);
    if normalized.len() < 3
        || polygon_signed_area(&normalized).abs() <= 0.00001
        || !is_simple_polygon(&normalized)
    {
        return None;
    }
    let triangles = triangulate_polygon(&normalized);
    (triangles.len() == normalized.len() - 2).then_some(triangles)
}

fn is_simple_polygon(points: &[Point]) -> bool {
    let count = points.len();
    for first in 0..count {
        let first_next = (first + 1) % count;
        for second in (first + 1)..count {
            let second_next = (second + 1) % count;
            if first == second
                || first_next == second
                || second_next == first
                || first == 0 && second_next == 0
            {
                continue;
            }
            if segments_intersect(
                points[first],
                points[first_next],
                points[second],
                points[second_next],
            ) {
                return false;
            }
        }
    }
    true
}

fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    const EPSILON: f32 = 0.00001;
    let ab_c = cross_product(a, b, c);
    let ab_d = cross_product(a, b, d);
    let cd_a = cross_product(c, d, a);
    let cd_b = cross_product(c, d, b);
    ab_c * ab_d < -EPSILON && cd_a * cd_b < -EPSILON
}

fn triangulate_for_fill(points: &[Point], inset: &[Point]) -> Vec<[Point; 3]> {
    complete_triangulation(inset)
        .or_else(|| complete_triangulation(points))
        .unwrap_or_else(|| center_fan(points))
}

fn center_fan(points: &[Point]) -> Vec<[Point; 3]> {
    let points = normalized_polygon(points);
    if points.len() < 3 {
        return Vec::new();
    }
    let center = points.iter().fold(Point::new(0.0, 0.0), |sum, point| {
        Point::new(sum.x + point.x, sum.y + point.y)
    });
    let center = Point::new(
        center.x / points.len() as f32,
        center.y / points.len() as f32,
    );
    (0..points.len())
        .map(|index| [center, points[index], points[(index + 1) % points.len()]])
        .collect()
}

fn remove_duplicate_points(points: &[Point], epsilon: f32) -> Vec<Point> {
    let epsilon_squared = epsilon * epsilon;
    let mut output = Vec::with_capacity(points.len());

    for &point in points {
        let duplicate = output.last().is_some_and(|previous: &Point| {
            let dx = point.x - previous.x;
            let dy = point.y - previous.y;

            dx * dx + dy * dy <= epsilon_squared
        });

        if !duplicate {
            output.push(point);
        }
    }

    if output.len() > 1 {
        let first = output[0];
        let last = output[output.len() - 1];
        let dx = first.x - last.x;
        let dy = first.y - last.y;

        if dx * dx + dy * dy <= epsilon_squared {
            output.pop();
        }
    }

    output
}

fn remove_collinear_points(points: &mut Vec<Point>, epsilon: f32) {
    loop {
        if points.len() <= 3 {
            return;
        }

        let mut removed = false;

        for index in 0..points.len() {
            let previous = points[(index + points.len() - 1) % points.len()];
            let current = points[index];
            let next = points[(index + 1) % points.len()];

            if cross_product(previous, current, next).abs() <= epsilon {
                points.remove(index);
                removed = true;
                break;
            }
        }

        if !removed {
            return;
        }
    }
}

fn point_strictly_in_triangle(point: Point, a: Point, b: Point, c: Point, epsilon: f32) -> bool {
    let first = cross_product(a, b, point);
    let second = cross_product(b, c, point);
    let third = cross_product(c, a, point);

    (first > epsilon && second > epsilon && third > epsilon)
        || (first < -epsilon && second < -epsilon && third < -epsilon)
}

fn polygon_signed_area(points: &[Point]) -> f32 {
    let mut area = 0.0;

    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];

        area += current.x * next.y - next.x * current.y;
    }

    area * 0.5
}

fn cross_product(a: Point, b: Point, c: Point) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn offset_polygon(points: &[Point], distance: f32) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }

    let orientation = if polygon_signed_area(points) >= 0.0 {
        1.0
    } else {
        -1.0
    };

    let count = points.len();
    let mut output = Vec::with_capacity(count);

    for index in 0..count {
        let previous = points[(index + count - 1) % count];
        let current = points[index];
        let next = points[(index + 1) % count];

        let previous_normal = edge_outward_normal(previous, current, orientation);
        let next_normal = edge_outward_normal(current, next, orientation);

        let mut normal = Point::new(
            previous_normal.x + next_normal.x,
            previous_normal.y + next_normal.y,
        );

        let length = normal.x.hypot(normal.y);

        if length < 0.0001 {
            normal = next_normal;
        } else {
            normal.x /= length;
            normal.y /= length;
        }

        let alignment = (normal.x * next_normal.x + normal.y * next_normal.y)
            .abs()
            .max(0.5);

        let scale = distance / alignment;

        output.push(Point::new(
            current.x + normal.x * scale,
            current.y + normal.y * scale,
        ));
    }

    output
}

fn edge_outward_normal(start: Point, end: Point, orientation: f32) -> Point {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = dx.hypot(dy);

    if length < 0.0001 {
        return Point::new(0.0, 0.0);
    }

    Point::new(dy / length * orientation, -dx / length * orientation)
}

#[cfg(test)]
mod polygon_tests {
    use super::*;
    use crate::omochi::rounded_rect_points;

    #[test]
    fn dense_rounded_contour_is_fully_triangulated() {
        let points = rounded_rect_points(80.0, 28.0, 8.0, 10);
        let normalized_count = normalized_polygon(&points).len();
        let triangles = complete_triangulation(&points).expect("rounded contour");
        assert_eq!(triangles.len(), normalized_count - 2);
    }

    #[test]
    fn invalid_inset_falls_back_to_the_original_contour() {
        let points = rounded_rect_points(80.0, 28.0, 8.0, 10);
        let invalid_inset = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(10.0, 0.0),
        ];
        let triangles = triangulate_for_fill(&points, &invalid_inset);
        assert_eq!(
            triangles.len(),
            normalized_polygon(&points).len().saturating_sub(2)
        );
    }
}

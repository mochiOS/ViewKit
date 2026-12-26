//! レンダラーへ渡す描画命令を定義

use crate::geometry::{Point, Rect};
use crate::image::ImageData;
use crate::svg::SvgData;
use crate::theme::Color;
use crate::typography::TextAlignment;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub enum DrawCommand {
    /// A closed native contour. Points may include concave sections.
    DrawContour {
        points: Vec<Point>,
        fill: Color,
        stroke: Color,
        stroke_width: f32,
    },
    Clear {
        color: Color,
    },

    FillRect {
        rect: Rect,
        color: Color,
    },

    FillRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
    },

    FillEllipse {
        rect: Rect,
        color: Color,
    },

    FillPolygon {
        points: Vec<Point>,
        color: Color,
    },

    StrokeEllipse {
        rect: Rect,
        color: Color,
        width: f32,
    },

    StrokeRect {
        rect: Rect,
        color: Color,
        width: f32,
    },

    StrokeRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
        width: f32,
    },

    DrawText {
        command: TextCommand,
    },

    DrawImage {
        command: ImageCommand,
    },

    DrawSvg {
        command: SvgCommand,
    },

    PushClip {
        rect: Rect,
    },

    PushRoundedClip {
        rect: Rect,
        radius: f32,
    },

    PopClip,
    /// A border entirely inside the continuous boundary; radius is unchanged.
    StrokeInsideRoundedRect {
        rect: Rect,
        radius: f32,
        color: Color,
        width: f32,
    },
    /// Independent radii ordered top-left, top-right, bottom-right, bottom-left.
    FillRoundedCornersRect {
        rect: Rect,
        radii: [f32; 4],
        color: Color,
    },
    StrokeInsideRoundedCornersRect {
        rect: Rect,
        radii: [f32; 4],
        color: Color,
        width: f32,
    },
    PushRoundedCornersClip {
        rect: Rect,
        radii: [f32; 4],
    },
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct DisplayList {
    commands: Vec<DrawCommand>,
    // Native compositor metadata; do not change the preview drawing wire format.
    #[cfg_attr(target_os = "linux", serde(skip))]
    input_regions: Vec<Rect>,
}

/// レイアウトを変更せず、描画命令へ適用する一様拡縮と移動です。
/// opacityは各描画要素に掛かります（オフスクリーン合成のgroup opacityではありません）。
#[derive(Clone, Copy, Debug)]
pub struct PaintTransform {
    pub anchor: Point,
    pub scale: f32,
    pub offset: Point,
    pub opacity: f32,
}

impl PaintTransform {
    pub fn point(self, point: Point) -> Point {
        Point::new(
            self.anchor.x + (point.x - self.anchor.x) * self.scale + self.offset.x,
            self.anchor.y + (point.y - self.anchor.y) * self.scale + self.offset.y,
        )
    }

    pub fn inverse_point(self, point: Point) -> Point {
        Point::new(
            self.anchor.x + (point.x - self.anchor.x - self.offset.x) / self.scale,
            self.anchor.y + (point.y - self.anchor.y - self.offset.y) / self.scale,
        )
    }

    pub fn rect(self, rect: Rect) -> Rect {
        let origin = self.point(rect.origin);
        Rect::new(
            origin.x,
            origin.y,
            rect.size.width * self.scale,
            rect.size.height * self.scale,
        )
    }

    // Color::alpha sets an absolute alpha. Presentation opacity instead
    // multiplies the paint's existing alpha, including fully transparent fills.
    fn color(self, color: Color) -> Color {
        let opacity = if self.opacity.is_nan() {
            0.0
        } else {
            self.opacity.clamp(0.0, 1.0)
        };
        color.with_alpha((f32::from(color.alpha) * opacity).round() as u8)
    }

    fn command(self, command: &mut DrawCommand) {
        match command {
            DrawCommand::FillPolygon { points, color } => {
                for point in points {
                    *point = self.point(*point);
                }
                *color = self.color(*color);
            }
            DrawCommand::DrawContour {
                points,
                fill,
                stroke,
                stroke_width,
            } => {
                for point in points {
                    *point = self.point(*point);
                }
                *fill = self.color(*fill);
                *stroke = self.color(*stroke);
                *stroke_width *= self.scale;
            }
            DrawCommand::Clear { .. } | DrawCommand::PopClip => {}
            DrawCommand::FillRect { rect, color } | DrawCommand::FillEllipse { rect, color } => {
                *rect = self.rect(*rect);
                *color = self.color(*color);
            }
            DrawCommand::FillRoundedRect {
                rect,
                radius,
                color,
            } => {
                *rect = self.rect(*rect);
                *radius *= self.scale;
                *color = self.color(*color);
            }
            DrawCommand::StrokeRect { rect, color, width }
            | DrawCommand::StrokeEllipse { rect, color, width } => {
                *rect = self.rect(*rect);
                *width *= self.scale;
                *color = self.color(*color);
            }
            DrawCommand::StrokeInsideRoundedRect {
                rect,
                radius,
                color,
                width,
            }
            | DrawCommand::StrokeRoundedRect {
                rect,
                radius,
                color,
                width,
            } => {
                *rect = self.rect(*rect);
                *radius *= self.scale;
                *width *= self.scale;
                *color = self.color(*color);
            }
            DrawCommand::FillRoundedCornersRect { rect, radii, color } => {
                *rect = self.rect(*rect);
                *radii = radii.map(|r| r * self.scale);
                *color = self.color(*color);
            }
            DrawCommand::StrokeInsideRoundedCornersRect {
                rect,
                radii,
                color,
                width,
            } => {
                *rect = self.rect(*rect);
                *radii = radii.map(|r| r * self.scale);
                *color = self.color(*color);
                *width *= self.scale;
            }
            DrawCommand::PushRoundedCornersClip { rect, radii } => {
                *rect = self.rect(*rect);
                *radii = radii.map(|r| r * self.scale);
            }
            DrawCommand::DrawText { command } => {
                command.bounds = self.rect(command.bounds);
                command.font_size *= self.scale;
                command.line_height *= self.scale;
                command.color = self.color(command.color);
            }
            DrawCommand::DrawImage { command } => {
                command.bounds = self.rect(command.bounds);
                command.opacity *= self.opacity;
            }
            DrawCommand::DrawSvg { command } => {
                command.bounds = self.rect(command.bounds);
                command.opacity *= self.opacity;
            }
            DrawCommand::PushClip { rect } => *rect = self.rect(*rect),
            DrawCommand::PushRoundedClip { rect, radius } => {
                *rect = self.rect(*rect);
                *radius *= self.scale;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct TextCommand {
    pub text: String,
    pub bounds: Rect,
    pub cache_layout: bool,

    pub font_family: String,
    pub font_size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub alignment: TextAlignment,

    pub color: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub enum ImageSampling {
    Nearest,

    Bilinear,

    #[default]
    Bicubic,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct ImageCommand {
    pub image: ImageData,
    pub bounds: Rect,

    pub opacity: f32,
    pub sampling: ImageSampling,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub struct SvgCommand {
    pub svg: SvgData,
    pub bounds: Rect,
    pub opacity: f32,
    // 単色シンボル用
    pub tint: Option<Color>,
}

impl DisplayList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, command: DrawCommand) {
        self.commands.push(command);
    }

    pub fn clear(&mut self) {
        self.commands.clear();
        self.input_regions.clear();
    }

    /// Adds an invisible, surface-local logical rectangle to the native
    /// compositor's pointer targets. These regions supplement alpha hit testing
    /// and do not paint pixels or bypass surface ownership and stacking rules.
    /// Supply final presented coordinates; clips/transforms are not inferred.
    /// Returns false for invalid/empty rectangles or after 32 regions per frame.
    /// Re-register each frame: `clear()` also removes these regions.
    pub fn add_input_region(&mut self, rect: Rect) -> bool {
        if self.input_regions.len() >= 32
            || ![
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
            ]
            .iter()
            .all(|v| v.is_finite())
            || !(rect.origin.x + rect.size.width).is_finite()
            || !(rect.origin.y + rect.size.height).is_finite()
            || rect.size.width <= 0.0
            || rect.size.height <= 0.0
        {
            return false;
        }
        self.input_regions.push(rect);
        true
    }

    /// Returns the explicit native pointer targets for this frame, independently
    /// of visual drawing commands. Host previews still dispatch through views.
    pub fn input_regions(&self) -> &[Rect] {
        &self.input_regions
    }

    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    pub(crate) fn bring_to_front(&mut self, range: std::ops::Range<usize>) {
        self.commands[range.start..].rotate_left(range.len());
    }

    pub(crate) fn transform_since(&mut self, start: usize, transform: PaintTransform) {
        assert!(transform.scale.is_finite() && transform.scale > 0.0);
        for command in &mut self.commands[start..] {
            transform.command(command);
        }
    }
}

pub fn clamp_radius(rect: Rect, radius: f32) -> f32 {
    crate::continuous_corner::shape(rect, [radius; 4]).radii[0]
}

#[cfg(test)]
mod presentation_tests {
    #[test]
    fn native_input_metadata_is_bounded_invisible_and_cleared_per_frame() {
        let mut list = super::DisplayList::new();
        let rect = super::Rect::new(10.0, 0.0, 30.0, 44.0);
        assert!(!list.add_input_region(super::Rect::new(f32::NAN, 0.0, 1.0, 1.0)));
        assert!(!list.add_input_region(super::Rect::new(0.0, 0.0, 0.0, 1.0)));
        for _ in 0..32 {
            assert!(list.add_input_region(rect));
        }
        assert!(!list.add_input_region(rect));
        assert!(list.commands().is_empty());
        assert_eq!(list.input_regions().len(), 32);
        #[cfg(target_os = "linux")]
        assert_eq!(
            postcard::to_stdvec(&list).unwrap(),
            postcard::to_stdvec(&super::DisplayList::new()).unwrap()
        );
        list.clear();
        assert!(list.input_regions().is_empty());
    }
    use super::*;

    #[test]
    fn presentation_preserves_existing_alpha_and_composes_nested_fades() {
        let rect = Rect::new(10.0, 20.0, 288.0, 34.0);
        let transparent = Color::rgba(255, 255, 255, 0);
        let glass = Color::rgba(255, 255, 255, 64);
        let hover = Color::rgba(0, 0, 0, 14);
        let mut list = DisplayList::new();
        list.push(DrawCommand::FillRoundedRect {
            rect,
            radius: 17.0,
            color: glass,
        });
        list.push(DrawCommand::FillRect {
            rect,
            color: transparent,
        });
        list.push(DrawCommand::StrokeRect {
            rect,
            color: hover,
            width: 1.0,
        });
        list.push(DrawCommand::DrawContour {
            points: vec![rect.origin],
            fill: glass,
            stroke: transparent,
            stroke_width: 0.0,
        });
        list.push(DrawCommand::DrawText {
            command: TextCommand {
                text: "Status".into(),
                bounds: rect,
                cache_layout: true,
                font_family: "sans-serif".into(),
                font_size: 14.0,
                line_height: 20.0,
                weight: 400,
                alignment: TextAlignment::Start,
                color: Color::rgba(0, 0, 0, 128),
            },
        });
        let original = list.commands().to_vec();
        let mut transform = PaintTransform {
            anchor: Point::new(0.0, 0.0),
            scale: 1.0,
            offset: Point::new(0.0, 0.0),
            opacity: 1.0,
        };
        list.transform_since(0, transform);
        assert_eq!(
            list.commands(),
            original.as_slice(),
            "opacity 1 must leave translucent and transparent surfaces unchanged"
        );
        transform.opacity = 0.5;
        list.transform_since(0, transform);
        list.transform_since(0, transform);
        assert!(matches!(
            list.commands()[0],
            DrawCommand::FillRoundedRect {
                color: Color { alpha: 16, .. },
                ..
            }
        ));
        assert!(matches!(
            list.commands()[1],
            DrawCommand::FillRect {
                color: Color { alpha: 0, .. },
                ..
            }
        ));
        assert!(matches!(
            list.commands()[3],
            DrawCommand::DrawContour {
                fill: Color { alpha: 16, .. },
                stroke: Color { alpha: 0, .. },
                ..
            }
        ));
        assert!(
            matches!(&list.commands()[4], DrawCommand::DrawText { command } if command.color.alpha == 32)
        );
    }

    #[test]
    fn presentation_preserves_layout_ratios_clips_and_preceding_commands() {
        let transform = PaintTransform {
            anchor: Point::new(10.0, 20.0),
            scale: 0.5,
            offset: Point::new(2.0, -3.0),
            opacity: 0.5,
        };
        let bounds = Rect::new(30.0, 40.0, 100.0, 24.0);
        assert_eq!(
            transform.inverse_point(transform.point(bounds.origin)),
            bounds.origin
        );
        let mut list = DisplayList::new();
        list.push(DrawCommand::Clear {
            color: Color::BLACK,
        });
        list.push(DrawCommand::PushRoundedClip {
            rect: bounds,
            radius: 8.0,
        });
        list.push(DrawCommand::DrawText {
            command: TextCommand {
                text: "menu".into(),
                bounds,
                cache_layout: true,
                font_family: "sans-serif".into(),
                font_size: 14.0,
                line_height: 20.0,
                weight: 400,
                alignment: TextAlignment::Start,
                color: Color::WHITE,
            },
        });
        list.push(DrawCommand::PopClip);
        list.transform_since(1, transform);
        assert_eq!(
            list.commands()[0],
            DrawCommand::Clear {
                color: Color::BLACK
            }
        );
        assert_eq!(
            list.commands()[1],
            DrawCommand::PushRoundedClip {
                rect: Rect::new(22.0, 27.0, 50.0, 12.0),
                radius: 4.0
            }
        );
        let DrawCommand::DrawText { command } = &list.commands()[2] else {
            panic!()
        };
        assert_eq!(
            command.bounds.size.width / command.font_size,
            bounds.size.width / 14.0
        );
        assert_eq!(command.font_size, 7.0);
        assert_eq!(command.line_height, 10.0);
        assert_eq!(command.color, Color::WHITE.alpha(0.5));
        assert_eq!(list.commands()[3], DrawCommand::PopClip);
    }
}

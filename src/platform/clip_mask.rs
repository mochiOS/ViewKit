//! Rasterize nested software clips into the destination owned by this depth.
use tiny_skia::{FillRule, Mask, Path, PathBuilder, Rect, Transform};

// Equivalent to tiny-skia's premultiply_u8, including the rounding step.
fn intersection(a: u8, b: u8) -> u8 {
    let product = u16::from(a) * u16::from(b) + 128;
    ((product + (product >> 8)) >> 8) as u8
}

pub(super) fn clip_path(
    child: &mut Mask,
    parent: Option<&Mask>,
    path: &Path,
    transform: Transform,
) {
    child.clear();
    child.fill_path(path, FillRule::Winding, true, transform);
    if let Some(parent) = parent {
        for (alpha, &coverage) in child.data_mut().iter_mut().zip(parent.data()) {
            *alpha = intersection(*alpha, coverage);
        }
    }
}

pub(super) fn clip_rect(child: &mut Mask, parent: Option<&Mask>, rect: Rect, transform: Transform) {
    // Only a rectangle exactly aligned to device pixels has binary coverage.
    // Delegate fractional edges, rotation and large coordinates to the rasterizer.
    let edges = [
        rect.left() * transform.sx,
        rect.top() * transform.sy,
        rect.right() * transform.sx,
        rect.bottom() * transform.sy,
    ];
    if transform != Transform::from_scale(transform.sx, transform.sy)
        || transform.sx <= 0.
        || transform.sy <= 0.
        || !edges.iter().all(|v| v.abs() < 8192. && v.fract() == 0.)
    {
        return clip_path(child, parent, &PathBuilder::from_rect(rect), transform);
    }
    let width = child.width() as usize;
    let height = child.height() as usize;
    let [left, top, right, bottom] = edges.map(|v| v as usize);
    let (left, right) = (left.min(width), right.min(width));
    let (top, bottom) = (top.min(height), bottom.min(height));
    let data = child.data_mut();
    data[..top * width].fill(0);
    data[bottom * width..].fill(0);
    for y in top..bottom {
        let start = y * width;
        let row = &mut data[start..start + width];
        row[..left].fill(0);
        row[right..].fill(0);
        if let Some(parent) = parent {
            row[left..right].copy_from_slice(&parent.data()[start + left..start + right]);
        } else {
            row[left..right].fill(255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reused_mask_matches_fresh_intersection() {
        let mut parent = Mask::new(87, 61).unwrap();
        for (i, a) in parent.data_mut().iter_mut().enumerate() {
            *a = (i * 73) as u8;
        }
        let mut child = parent.clone();
        for previous in [Some(&parent), None] {
            for scale in [1.0, 1.25, 2.0] {
                let transform = Transform::from_scale(scale, scale);
                for (x, y, w, h) in [
                    (0., 0., 87., 61.),
                    (8., 4., 32., 12.),
                    (-4., -8., 28., 56.),
                    (71., 39., 24., 53.),
                    (1.5, 2.75, 13., 9.),
                    (200., 0., 4., 1.),
                ] {
                    let rect = Rect::from_xywh(x, y, w, h).unwrap();
                    let path = PathBuilder::from_rect(rect);
                    let mut expected = previous
                        .cloned()
                        .unwrap_or_else(|| Mask::new(87, 61).unwrap());
                    if previous.is_some() {
                        expected.intersect_path(&path, FillRule::Winding, true, transform);
                    } else {
                        expected.fill_path(&path, FillRule::Winding, true, transform);
                    }
                    clip_rect(&mut child, previous, rect, transform);
                    assert_eq!(child.data(), expected.data());
                }
                let circle = PathBuilder::from_circle(20.5, 17., 11.75).unwrap();
                let mut expected = previous
                    .cloned()
                    .unwrap_or_else(|| Mask::new(87, 61).unwrap());
                if previous.is_some() {
                    expected.intersect_path(&circle, FillRule::Winding, true, transform);
                } else {
                    expected.fill_path(&circle, FillRule::Winding, true, transform);
                }
                clip_path(&mut child, previous, &circle, transform);
                assert_eq!(child.data(), expected.data());
            }
        }
    }

    #[test]
    fn all_alpha_pairs_match_nearest_integer() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                let expected = (u32::from(a) * u32::from(b) + 127) / 255;
                assert_eq!(u32::from(intersection(a, b)), expected);
            }
        }
    }
}

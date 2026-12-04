use std::f32::consts::TAU;
use std::time::Duration;

use crate::theme::{CircularProgressMotion, LinearProgressMotion, ProgressKeyframe};

pub(super) fn linear_segments(elapsed: Duration, profile: LinearProgressMotion) -> [(f32, f32); 2] {
    let phase = (elapsed.as_millis() % u128::from(profile.cycle_ms.max(1))) as f32;
    profile.segments.map(|[start, end]| (edge(phase, start), edge(phase, end)))
}

fn edge(phase: f32, frame: ProgressKeyframe) -> f32 {
    let fraction = (phase - frame.delay_ms as f32) / frame.duration_ms.max(1) as f32;
    cubic_ease(fraction, frame.easing)
}

pub(super) fn circular_arc(elapsed: Duration, profile: CircularProgressMotion) -> (f32, f32) {
    let cycle = u128::from(profile.cycle_ms.max(1));
    let phase = (elapsed.as_millis() % cycle) as f32;
    let fraction = phase / cycle as f32;
    let [small, large] = profile.sweep;
    let sweep = if fraction < 0.5 {
        small + (large - small) * (2.0 * fraction)
    } else {
        let eased = cubic_ease(2.0 * fraction - 1.0, profile.contraction_easing);
        large + (small - large) * eased
    };
    let extra_turn = if profile.turn_steps > 0 {
        let interval = cycle as f32 / profile.turn_steps as f32;
        let completed = (phase / interval).floor();
        let part = ((phase % interval) / profile.turn_step_ms.max(1) as f32).min(1.0);
        (completed + part) * (360.0 / profile.turn_steps as f32)
    } else {
        0.0
    };
    let angle = (profile.rotation_degrees * fraction + extra_turn).to_radians();
    (angle, sweep * TAU)
}

fn cubic_ease(fraction: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    let target = fraction.clamp(0.0, 1.0);
    if target == 0.0 || target == 1.0 {
        return target;
    }
    let bezier = |t: f32, first, second| {
        let inverse = 1.0 - t;
        3.0 * inverse * t * (inverse * first + t * second) + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let t = (low + high) / 2.0;
        if bezier(t, x1, x2) < target {
            low = t;
        } else {
            high = t;
        }
    }
    bezier((low + high) / 2.0, y1, y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emphasized_acceleration_uses_both_bezier_coordinates() {
        assert!((cubic_ease(0.5375, [0.3, 0.0, 0.8, 0.15]) - 0.18125).abs() < 0.0003);
    }
}

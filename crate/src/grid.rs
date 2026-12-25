//! Bars across a round air opening. Every bar ends just inside the rim around the opening.

use crate::common::{Step, box_step, round};

/// How far a bar reaches into the rim.
const EMBED: f64 = 0.8;

/// Centre positions of bars `width` wide that split `span` into equal gaps of at most `gap`.
/// The list is symmetric about 0 and empty when one gap is enough.
pub fn positions(span: f64, gap: f64, width: f64) -> Vec<f64> {
    let gaps = ((span + width) / (gap + width) - 1e-9).ceil().max(1.0);
    let pitch = (span + width) / gaps;
    (1..gaps as usize)
        .map(|i| round(-(span + width) / 2.0 + pitch * i as f64))
        .collect()
}

/// The clear gap that [`positions`] leaves.
pub fn actual_gap(span: f64, gap: f64, width: f64) -> f64 {
    let gaps = positions(span, gap, width).len() as f64 + 1.0;
    round((span - (gaps - 1.0) * width) / gaps)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Along {
    X,
    Y,
}

/// Half the length of a bar at `at` from the opening's centre.
pub fn half_length(opening: f64, at: f64, width: f64) -> f64 {
    let r = opening / 2.0;
    // The bar's edge nearer to the centre has the longer chord.
    let near = (at.abs() - width / 2.0).max(0.0);
    (r * r - near * near).max(0.0).sqrt() + EMBED
}

/// A bar at `at` from the opening's centre `c`, from `z` up to `z + height`.
pub fn bar(
    part: usize,
    c: [f64; 2],
    opening: f64,
    at: f64,
    width: f64,
    (z, height): (f64, f64),
    along: Along,
) -> Step {
    let half = half_length(opening, at, width);
    let (x, y, dx, dy) = match along {
        Along::X => (-half, at - width / 2.0, 2.0 * half, width),
        Along::Y => (at - width / 2.0, -half, width, 2.0 * half),
    };
    box_step(part, [c[0] + x, c[1] + y, z], [dx, dy, height], "join")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_equal_and_never_wider_than_asked() {
        for (span, gap, width) in [(36.0, 3.0, 1.2), (116.0, 8.0, 2.0), (136.0, 25.0, 4.0)] {
            let p = positions(span, gap, width);
            let g = actual_gap(span, gap, width);
            assert!(g <= gap + 1e-9 && g > 0.0);
            assert!((p[0] - width / 2.0 + span / 2.0 - g).abs() < 1e-6);
            assert!((p[0] + p[p.len() - 1]).abs() < 1e-6);
        }
        assert!(positions(20.0, 25.0, 2.0).is_empty());
    }

    #[test]
    fn a_bar_ends_inside_the_rim() {
        let s = bar(0, [100.0, 60.0], 116.0, 50.0, 2.0, (0.0, 3.0), Along::Y);
        let half = (58.0f64 * 58.0 - 49.0 * 49.0).sqrt() + EMBED;
        assert!((s.params["width"].as_f64().unwrap() - 2.0 * half).abs() < 1e-6);
        assert_eq!(s.params["corner"][0], 149.0);
    }
}

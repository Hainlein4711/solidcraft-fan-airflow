//! Hollow transitions between two outlines, with a straight end: what the slot nozzle and the
//! blower adapter share.

use serde_json::{Value, json};

use crate::common::{
    NO_BODY, SKETCH_CREATE, Step, circle, extrude_step, round, sketch_ref, sketch_steps,
};

const OVERRUN: f64 = 1.0;
pub const MIN_TRANSITION: f64 = 5.0;

/// An outline centred on the part's axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outline {
    Round(f64),
    /// Width, height and corner radius (always above 0, so that every outline of this kind has
    /// the same eight edges and two of them loft cleanly).
    Rect(f64, f64, f64),
}

impl Outline {
    /// The outline moved outwards by `by` on every side.
    pub fn offset(self, by: f64) -> Outline {
        match self {
            Outline::Round(d) => Outline::Round(round(d + 2.0 * by)),
            Outline::Rect(w, h, r) => {
                Outline::Rect(round(w + 2.0 * by), round(h + 2.0 * by), round((r + by).max(0.5)))
            }
        }
    }

    /// Half its size along X and Y.
    pub fn half(self) -> [f64; 2] {
        match self {
            Outline::Round(d) => [d / 2.0; 2],
            Outline::Rect(w, h, _) => [w / 2.0, h / 2.0],
        }
    }

    pub fn area(self) -> f64 {
        use std::f64::consts::PI;
        match self {
            Outline::Round(d) => PI * d * d / 4.0,
            Outline::Rect(w, h, r) => w * h - (4.0 - PI) * r * r,
        }
    }

    fn drawing(self, c: [f64; 2]) -> (&'static str, Value) {
        match self {
            Outline::Round(d) => circle(c, d),
            Outline::Rect(w, h, r) => (
                "sketch.rectangle.rounded",
                json!({
                    "p0": [round(c[0] - w / 2.0), round(c[1] - h / 2.0)],
                    "p1": [round(c[0] + w / 2.0), round(c[1] + h / 2.0)],
                    "radius": round(r),
                }),
            ),
        }
    }

    /// The farthest any point of the wall moves sideways between the two outlines.
    fn step(self, other: Outline) -> f64 {
        match (self, other) {
            (Outline::Round(a), Outline::Round(b)) => (a - b).abs() / 2.0,
            (Outline::Rect(w, h, r), Outline::Round(d)) | (Outline::Round(d), Outline::Rect(w, h, r)) => {
                let (a, b) = (w / 2.0, h / 2.0);
                [a, b, (a - r).hypot(b), a.hypot(b - r), (a - r).hypot(b - r) + r]
                    .iter()
                    .map(|p| (p - d / 2.0).abs())
                    .fold(0.0, f64::max)
            }
            (Outline::Rect(w, h, _), Outline::Rect(v, g, _)) => ((w - v) / 2.0).hypot((h - g) / 2.0),
        }
    }
}

/// From `from` at the bottom to `to`, then straight on for `end`. Pairs are (outside, bore).
#[derive(Debug, Clone, PartialEq)]
pub struct Nozzle {
    pub from: (Outline, Outline),
    pub to: (Outline, Outline),
    pub transition: f64,
    pub end: f64,
}

impl Nozzle {
    fn step(&self) -> f64 {
        self.from.0.step(self.to.0).max(self.from.1.step(self.to.1))
    }

    /// The shortest whole-millimetre transition whose walls lean at most 45° from vertical.
    pub fn support_free_length(&self) -> f64 {
        (self.step() - 1e-6).ceil().max(MIN_TRANSITION)
    }

    pub fn wall_angle_deg(&self) -> f64 {
        (self.step().atan2(self.transition).to_degrees() * 10.0).round() / 10.0
    }

    pub fn print_note(&self, upright: &str) -> String {
        let angle = self.wall_angle_deg();
        if angle <= 45.0 {
            format!("{upright} without supports.")
        } else {
            format!(
                "The transition leans up to {angle}° from vertical: set the transition length to at least {} mm to print without supports.",
                self.support_free_length()
            )
        }
    }

    /// Joins the nozzle to part 0 on the plane `z`. `sketch` is the number of sketches the entry
    /// has made so far.
    pub fn steps(&self, c: [f64; 2], z: f64, sketch: usize) -> Vec<Step> {
        let top = round(z + self.transition);
        let mut out = Vec::new();
        for (from, to, op, end, first) in [
            (self.from.0, self.to.0, "join", self.end, sketch),
            (self.from.1, self.to.1, "cut", self.end + OVERRUN, sketch + 2),
        ] {
            out.extend(sketch_steps(z, vec![from.drawing(c)]));
            out.extend(sketch_steps(top, vec![to.drawing(c)]));
            out.push(loft(first, first + 1, op));
            let mut straight = extrude_step(0, first + 1, end, None);
            straight.params["operation"] = json!(op);
            out.push(straight);
        }
        out
    }
}

pub fn loft(from: usize, to: usize, op: &str) -> Step {
    Step {
        command: "solid.loft",
        params: json!({
            "sections": [{"sketch": sketch_ref(from)}, {"sketch": sketch_ref(to)}],
            "operation": op,
        }),
        part: 0,
        creates: false,
    }
}

/// Draws one outline on the plane `Z = z`.
pub fn outline_sketch(outline: Outline, c: [f64; 2], z: f64) -> Vec<Step> {
    sketch_steps(z, vec![outline.drawing(c)])
}

/// Closed polygons, given as (y, z), on the plane `X = x` that looks towards +X.
pub fn profile_sketch(x: f64, y: f64, polygons: &[Vec<[f64; 2]>]) -> Vec<Step> {
    let on_plane = |command, params| Step {
        command,
        params,
        part: NO_BODY,
        creates: false,
    };
    let mut out = vec![on_plane(
        SKETCH_CREATE,
        json!({"plane": {"origin": [round(x), round(y), 0.0], "x_dir": [0, 1, 0], "y_dir": [0, 0, 1]}}),
    )];
    out.extend(polygons.iter().map(|points| {
        let points: Vec<[f64; 2]> = points.iter().map(|p| p.map(round)).collect();
        on_plane("sketch.line", json!({"points": points, "closed": true}))
    }));
    out.push(on_plane("sketch.finish", json!({})));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_automatic_length_keeps_every_wall_within_45_degrees() {
        for (from, to) in [
            (Outline::Round(116.0), Outline::Rect(100.0, 10.0, 2.0)),
            (Outline::Rect(18.0, 13.0, 0.5), Outline::Rect(60.0, 4.0, 1.5)),
            (Outline::Rect(18.0, 13.0, 0.5), Outline::Round(40.0)),
        ] {
            let mut n = Nozzle {
                from: (from.offset(2.0), from),
                to: (to.offset(2.0), to),
                transition: 1.0,
                end: 10.0,
            };
            assert!(n.wall_angle_deg() > 45.0);
            n.transition = n.support_free_length();
            assert!(n.wall_angle_deg() <= 45.0);
        }
    }
}

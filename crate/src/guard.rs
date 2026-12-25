//! Fan guard: a flat plate with the fan's holes and rings, a honeycomb or slots in the opening.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, choice, circle, extrude_step, field, number, round,
    rounded_square, sketch_ref, sketch_steps,
};
use crate::fans::{Fan, fan_param, through_holes};
use crate::grid::{self, Along, bar};

pub const BODY: &str = "Fan guard";

/// More honeycomb cells than this take SolidCraft too long to cut (450 cells: under 20 s).
const MAX_CELLS: f64 = 450.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub fan: Fan,
    pub pattern: String,
    pub gap: f64,
    pub bar_width: f64,
    pub thickness: f64,
    pub cross_bars: usize,
    pub countersink: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let fan = fan_param(params, "fan", "120")?;
    let pattern = choice(params, "pattern", "rings", &["rings", "honeycomb", "slots"])?;
    let gap = number(params, "gap", 8.0, (3.0, 25.0))?;
    let bar_width = number(params, "bar_width", 2.0, (1.2, 6.0))?;
    let thickness = number(params, "thickness", 3.0, (1.6, 10.0))?;
    let cross_bars = choice(params, "cross_bars", "1", &["0", "1", "2", "3"])?
        .parse::<usize>()
        .map_err(|_| field("cross_bars", "must be a whole number"))?;
    let countersink = boolean(params, "countersink", true)?;
    // Three openings across are the fewest that still make a pattern.
    let most = round((fan.opening() - 2.0 * bar_width) / 3.0);
    if gap > most {
        return Err(field(
            "gap",
            format!("must be at most {most} mm for this fan and bar width"),
        ));
    }
    if pattern == "honeycomb" {
        // Hexagons fill the opening with one cell per pitch² × sin 60°.
        let area = std::f64::consts::PI * fan.opening().powi(2) / 4.0;
        let pitch = (area / (MAX_CELLS * 60f64.to_radians().sin())).sqrt();
        let least = ((pitch - bar_width) * 10.0 - 1e-6).ceil() / 10.0;
        if gap < least {
            return Err(field(
                "gap",
                format!("must be at least {least} mm for a honeycomb on this fan"),
            ));
        }
    }
    Ok(Request {
        fan,
        pattern,
        gap,
        bar_width,
        thickness,
        cross_bars,
        countersink,
    })
}

impl Request {
    /// Diameters of the ring guard's circles, from the outermost ring's outside inwards. They
    /// come in pairs (a ring's outside and inside); the last one is the solid disc in the middle.
    pub fn ring_circles(&self) -> Vec<f64> {
        let (r, w) = (self.fan.opening() / 2.0, self.bar_width);
        let disc = (1.5 * w).max(4.0);
        let gaps = ((r - disc + w) / (self.gap + w) - 1e-9).ceil().max(1.0);
        let gap = (r - disc - (gaps - 1.0) * w) / gaps;
        let mut out = Vec::new();
        let mut at = r - gap;
        for _ in 1..gaps as usize {
            out.push(round(2.0 * at));
            out.push(round(2.0 * (at - w)));
            at -= w + gap;
        }
        out.push(round(2.0 * disc));
        out
    }

    /// The widest clear opening of the finished guard.
    pub fn actual_gap(&self) -> f64 {
        let opening = self.fan.opening();
        match self.pattern.as_str() {
            "rings" => round((opening - self.ring_circles()[0]) / 2.0),
            "slots" => grid::actual_gap(opening, self.gap, self.bar_width),
            _ => self.gap,
        }
    }
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let f = &r.fan;
    let half = f.size / 2.0;
    let c = [round(origin_x + half), half];
    let (opening, t, w) = (f.opening(), r.thickness, r.bar_width);
    let mut outline = vec![rounded_square(c, f.size, f.corner_radius())];
    if r.pattern != "honeycomb" {
        outline.push(circle(c, opening));
    }
    let mut out = sketch_steps(0.0, outline);
    out.push(extrude_step(0, 0, t, Some(BODY)));
    // Before the pattern: cutting into a plate with hundreds of cells takes much longer.
    out.extend(through_holes(0, f, c, 0.0, t, r.countersink));
    match r.pattern.as_str() {
        "rings" => {
            for along in [Along::X, Along::Y] {
                out.push(bar(0, c, opening, 0.0, w, (0.0, t), along));
            }
            let circles = r.ring_circles();
            out.extend(sketch_steps(0.0, circles.iter().map(|d| circle(c, *d)).collect()));
            out.push(extrude_step(0, 1, t, None));
        }
        "slots" => {
            for x in grid::positions(opening, r.gap, w) {
                out.push(bar(0, c, opening, x, w, (0.0, t), Along::Y));
            }
            for i in 1..=r.cross_bars {
                let y = opening * (i as f64 / (r.cross_bars + 1) as f64 - 0.5);
                out.push(bar(0, c, opening, y, w, (0.0, t), Along::X));
            }
        }
        _ => {
            out.extend(sketch_steps(0.0, vec![circle(c, opening)]));
            out.push(Step {
                command: "solid.cell_grid",
                params: json!({
                    "sketch": sketch_ref(1),
                    "shape": "hexagon",
                    "size": round(r.gap),
                    "web": round(w),
                    "anchor": [c[0], c[1], 0.0],
                    "clip": "whole",
                    "through_all": true,
                }),
                part: 0,
                creates: false,
            });
        }
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "fan": r.fan.size,
        "pattern": r.pattern,
        "opening": r.fan.opening(),
        "gap": r.actual_gap(),
        "hole_spacing": r.fan.hole_spacing,
        "screw": r.fan.screw(),
        "notes": [
            "Prints flat on Z = 0 without supports; the countersinks face up.",
            "The gap is a dimension, not a safety rating: check the finger protection your device needs.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn ring_gaps_are_equal_and_never_wider_than_asked() {
        for f in FANS {
            for gap in [3.0, 5.0, 8.0] {
                let r = request(&json!({"fan": format!("{}", f.size), "gap": gap})).unwrap();
                let c = r.ring_circles();
                assert_eq!(c.len() % 2, 1);
                let g = r.actual_gap();
                assert!(g > 0.5 && g <= gap + 1e-9, "{} {gap} {g}", f.size);
                for pair in c[1..].chunks(2) {
                    let i = c.iter().position(|d| d == &pair[0]).unwrap();
                    assert!(((c[i] - c[i + 1]) / 2.0 - g).abs() < 1e-6);
                }
            }
        }
    }

    #[test]
    fn a_gap_too_wide_for_the_fan_is_refused() {
        let e = request(&json!({"fan": "40", "gap": 12.0})).unwrap_err();
        assert!(matches!(e, PlanError::Field { field: "gap", .. }));
    }

    #[test]
    fn a_honeycomb_with_too_many_cells_is_refused() {
        let ask = |gap: f64| request(&json!({"fan": "140", "pattern": "honeycomb", "gap": gap}));
        assert!(matches!(ask(4.1), Err(PlanError::Field { field: "gap", .. })));
        assert!(ask(4.2).is_ok());
        assert!(request(&json!({"fan": "140", "pattern": "slots", "gap": 3.0})).is_ok());
    }

    #[test]
    fn slots_get_the_cross_bars_asked_for() {
        let count = |n: &str| {
            let r = request(&json!({"pattern": "slots", "cross_bars": n})).unwrap();
            steps(&r, 0.0).iter().filter(|s| s.command == "solid.box").count()
        };
        assert_eq!(count("3") - count("0"), 3);
    }
}

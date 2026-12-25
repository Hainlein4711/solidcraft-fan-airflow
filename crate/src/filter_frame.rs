//! Filter frame: a tray for a round filter mat and a lid, both with a support grid. The fan's
//! screws go through both parts and clamp the mat.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, circle, cylinder_step, extrude_step, field, number, round,
    rounded_square, sketch_steps,
};
use crate::fans::{Fan, fan_param, through_holes};
use crate::grid::{self, Along, bar};

pub const TRAY: &str = "Filter frame tray";
pub const LID: &str = "Filter frame lid";

/// Wall around the pocket, at the plate's sides and at the screw holes.
const POCKET_WALL: f64 = 1.6;
/// The ledge the mat's edge rests on.
const LEDGE: f64 = 2.5;
/// The pocket is this share of the mat's thickness deep, so the lid presses the mat.
const COMPRESSION: f64 = 0.8;
const OVERRUN: f64 = 1.0;
const PART_GAP: f64 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub fan: Fan,
    pub mat_thickness: f64,
    pub plate: f64,
    pub gap: f64,
    pub bar_width: f64,
    pub countersink: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    Ok(Request {
        fan: fan_param(params, "fan", "120")?,
        mat_thickness: number(params, "mat_thickness", 5.0, (2.0, 25.0))?,
        plate: number(params, "plate", 2.4, (1.6, 6.0))?,
        gap: number(params, "gap", 15.0, (5.0, 40.0))?,
        bar_width: number(params, "bar_width", 2.0, (1.2, 6.0))?,
        countersink: boolean(params, "countersink", true)?,
    })
}

impl Request {
    /// The pocket's diameter, which is the size to cut the mat to.
    pub fn mat_diameter(&self) -> f64 {
        let f = &self.fan;
        let side = f.size - 2.0 * POCKET_WALL;
        let screws = 2.0 * (f.hole_reach() - f.hole_diameter / 2.0 - POCKET_WALL);
        (side.min(screws) * 10.0 + 1e-6).floor() / 10.0
    }

    pub fn opening(&self) -> f64 {
        round(self.mat_diameter() - 2.0 * LEDGE)
    }

    pub fn pocket_depth(&self) -> f64 {
        round(self.mat_thickness * COMPRESSION)
    }

    /// Thickness of tray and lid screwed together.
    pub fn total(&self) -> f64 {
        round(2.0 * self.plate + self.pocket_depth())
    }
}

/// A plate with the round opening and the support grid; `sketch` is its sketch's number.
fn grid_plate(r: &Request, part: usize, c: [f64; 2], height: f64, name: &str) -> Vec<Step> {
    let f = &r.fan;
    let opening = r.opening();
    let mut out = sketch_steps(
        0.0,
        vec![rounded_square(c, f.size, f.corner_radius()), circle(c, opening)],
    );
    out.push(extrude_step(part, part, height, Some(name)));
    for at in grid::positions(opening, r.gap, r.bar_width) {
        for along in [Along::X, Along::Y] {
            out.push(bar(part, c, opening, at, r.bar_width, (0.0, r.plate), along));
        }
    }
    out
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let f = &r.fan;
    let half = f.size / 2.0;
    let tray = [round(origin_x + half), half];
    let lid = [round(tray[0] + f.size + PART_GAP), half];
    let height = round(r.plate + r.pocket_depth());

    let mut out = grid_plate(r, 0, tray, height, TRAY);
    out.push(cylinder_step(
        0,
        [tray[0], tray[1], r.plate],
        r.mat_diameter(),
        r.pocket_depth() + OVERRUN,
        "cut",
    ));
    out.extend(through_holes(0, f, tray, 0.0, height, false));

    out.extend(grid_plate(r, 1, lid, r.plate, LID));
    out.extend(through_holes(1, f, lid, 0.0, r.plate, r.countersink));
    out
}

pub fn reply(r: &Request, bodies: &[String]) -> Value {
    json!({
        "bodies": bodies,
        "fan": r.fan.size,
        "mat_diameter": r.mat_diameter(),
        "opening": r.opening(),
        "gap": grid::actual_gap(r.opening(), r.gap, r.bar_width),
        "total_thickness": r.total(),
        "screw": r.fan.screw(),
        "notes": [
            format!(
                "Cut the filter mat to a circle of {} mm; the closed frame presses it from {} to {} mm.",
                r.mat_diameter(), r.mat_thickness, r.pocket_depth()
            ),
            format!(
                "Put the mat into the tray, the lid on top with its countersinks outwards, and screw both to the fan: the screws go through {} mm of frame.",
                r.total()
            ),
            "Both parts print flat on Z = 0 without supports.".to_string(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn the_pocket_clears_the_sides_and_the_screws() {
        for f in FANS {
            let r = request(&json!({"fan": format!("{}", f.size)})).unwrap();
            let radius = r.mat_diameter() / 2.0;
            assert!(f.size / 2.0 - radius >= POCKET_WALL - 1e-9);
            assert!(f.hole_reach() - f.hole_diameter / 2.0 - radius >= POCKET_WALL - 1e-9);
            assert!(r.opening() > 0.7 * f.size, "{}", f.size);
        }
    }

    #[test]
    fn the_lid_presses_the_mat() {
        let r = request(&json!({"mat_thickness": 10.0, "plate": 3.0})).unwrap();
        assert_eq!((r.pocket_depth(), r.total()), (8.0, 14.0));
    }

    #[test]
    fn two_bodies_side_by_side() {
        let r = request(&json!({})).unwrap();
        let s = steps(&r, 0.0);
        assert_eq!(s.iter().filter(|s| s.creates).count(), 2);
        assert!(s.iter().any(|s| s.part == 1 && !s.creates));
    }
}

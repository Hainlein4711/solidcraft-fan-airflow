//! Louvre hood: a square block with the fan's holes and slanted slats across the air opening,
//! against rain, dirt and the view of the fan. The fan side stands on Z = 0.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, choice, circle, extrude_step, field, number, round, rounded_square,
    sketch_steps,
};
use crate::fans::{BlindHole, Fan, blind_note, fan_param, through_holes};
use crate::grid::{self, Along};
use crate::nozzle::profile_sketch;

pub const BODY: &str = "Louvre hood";

/// How far a slat reaches into the rim. The rim is at least 2 mm wide everywhere.
const EMBED: f64 = 0.8;
/// A slat that enters the opening by less than this is left out.
const SLIVER: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub fan: Fan,
    pub depth: f64,
    pub angle: f64,
    pub gap: f64,
    pub slat: f64,
    pub ribs: usize,
    pub countersink: bool,
    pub blind: Option<BlindHole>,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let fan = fan_param(params, "fan", "120")?;
    let depth = number(params, "depth", 15.0, (6.0, 60.0))?;
    let angle = number(params, "angle", 45.0, (20.0, 45.0))?;
    let gap = number(params, "gap", 8.0, (3.0, 25.0))?;
    let slat = number(params, "slat", 1.6, (1.2, 5.0))?;
    let ribs = choice(params, "ribs", "1", &["0", "1", "2"])?
        .parse::<usize>()
        .map_err(|_| field("ribs", "must be a whole number"))?;
    let mount = choice(params, "mount", "through", &["through", "insert", "pilot"])?;
    let blind = (mount != "through").then(|| BlindHole::new(&fan, &mount, 0.0));
    if let Some(b) = blind
        && depth < b.plate()
    {
        return Err(field(
            "depth",
            format!("must be at least {} mm for these screw holes", b.plate()),
        ));
    }
    Ok(Request {
        fan,
        depth,
        angle,
        gap,
        slat,
        ribs,
        countersink: boolean(params, "countersink", true)?,
        blind,
    })
}

impl Request {
    /// How far a slat moves sideways from the bottom to the top.
    fn shift(&self) -> f64 {
        self.depth * self.angle.to_radians().tan()
    }

    /// Slat and gap as a horizontal cut shows them.
    fn flat(&self, across: f64) -> f64 {
        across / self.angle.to_radians().cos()
    }

    /// True when no straight line along the fan's axis passes between two slats.
    pub fn sight_proof(&self) -> bool {
        self.shift() >= self.flat(self.gap)
    }

    /// The depth from which on the slats hide the fan.
    pub fn sight_proof_depth(&self) -> f64 {
        (self.gap / self.angle.to_radians().sin() - 1e-9).ceil()
    }

    /// Where each slat starts on the fan side.
    fn starts(&self) -> Vec<f64> {
        let radius = self.fan.opening() / 2.0;
        let (width, shift) = (self.flat(self.slat), self.shift());
        let pitch = width + self.flat(self.gap);
        // Slat 0 crosses the axis at half height.
        let first = -(width + shift) / 2.0;
        let reach = ((radius + shift + width) / pitch).ceil() as i64;
        (-reach..=reach)
            .map(|k| first + k as f64 * pitch)
            .filter(|y| *y < radius - SLIVER && y + shift + width > SLIVER - radius)
            .collect()
    }

    /// The slats as (from, to) across the opening on the fan side, counted from the axis. One that
    /// only enters the opening higher up lies outside it.
    pub fn slats_on_the_fan_side(&self) -> Vec<[f64; 2]> {
        let width = self.flat(self.slat);
        self.starts().iter().map(|y| [*y, y + width]).filter(|s| s[1] > -self.fan.opening() / 2.0).collect()
    }

    /// The slats' cross sections as (y, z), y counted from the fan's axis, cut off in the rim.
    pub fn slats(&self) -> Vec<Vec<[f64; 2]>> {
        let radius = self.fan.opening() / 2.0;
        let (width, shift, h) = (self.flat(self.slat), self.shift(), self.depth);
        self.starts()
            .iter()
            .map(|&y| {
                let slat = vec![[y, 0.0], [y + width, 0.0], [y + width + shift, h], [y + shift, h]];
                let limit = radius + EMBED;
                clip(&clip(&slat, limit, 1.0), limit, -1.0)
            })
            .collect()
    }
}

/// The part of a convex polygon with `side · y ≤ limit`.
fn clip(polygon: &[[f64; 2]], limit: f64, side: f64) -> Vec<[f64; 2]> {
    let over = |p: &[f64; 2]| side * p[0] - limit;
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (u, v) = (over(a), over(b));
        if u <= 0.0 {
            out.push(*a);
        }
        if (u < 0.0 && v > 0.0) || (u > 0.0 && v < 0.0) {
            let t = u / (u - v);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let f = &r.fan;
    let half = f.size / 2.0;
    let c = [round(origin_x + half), half];
    let opening = f.opening();
    let reach = opening / 2.0 + EMBED;
    let mut out = sketch_steps(
        0.0,
        vec![rounded_square(c, f.size, f.corner_radius()), circle(c, opening)],
    );
    out.push(extrude_step(0, 0, r.depth, Some(BODY)));
    // Full-length slats: outside the opening they run inside the block, except at its rounded
    // corners, which are trimmed afterwards.
    out.extend(profile_sketch(c[0] - reach, c[1], &r.slats()));
    out.push(extrude_step(0, 1, 2.0 * reach, None));
    out.extend(sketch_steps(0.0, vec![rounded_square(c, f.size, f.corner_radius())]));
    let mut trim = extrude_step(0, 2, r.depth, None);
    trim.params["operation"] = json!("intersect");
    out.push(trim);
    for i in 1..=r.ribs {
        let x = opening * (i as f64 / (r.ribs + 1) as f64 - 0.5);
        out.push(grid::bar(0, c, opening, x, r.slat, (0.0, r.depth), Along::Y));
    }
    // Last, because the slats' ends may cross the corners.
    match &r.blind {
        Some(b) => out.extend(b.steps(f, c, 0.0, true)),
        None => out.extend(through_holes(0, f, c, 0.0, r.depth, r.countersink)),
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let mut notes = vec![
        "Prints on the fan side without supports.".to_string(),
        "Mount it so that the slats slope down towards the outside: the +Y side of the part goes to the bottom."
            .to_string(),
        match &r.blind {
            None => format!("The screws go through the whole hood: {} mm plus the fan.", r.depth),
            some => blind_note(&r.fan, some.as_ref()),
        },
    ];
    if !r.sight_proof() {
        notes.push(format!(
            "The fan shows between the slats; from {} mm depth on they overlap.",
            r.sight_proof_depth()
        ));
    }
    json!({
        "body": body,
        "fan": r.fan.size,
        "opening": r.fan.opening(),
        "depth": r.depth,
        "slats": r.slats().len(),
        "gap": r.gap,
        "overlapping": r.sight_proof(),
        "mount": r.blind.map_or("through", |b| b.kind),
        "hole_spacing": r.fan.hole_spacing,
        "screw": r.fan.screw(),
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn slats_stay_inside_the_block_and_apart() {
        for f in FANS {
            for (angle, depth) in [(45.0, 6.0), (45.0, 60.0), (20.0, 15.0)] {
                let r = request(&json!({"fan": format!("{}", f.size), "angle": angle, "depth": depth})).unwrap();
                let slats = r.slats();
                assert!(slats.len() > 1, "{} {angle} {depth}", f.size);
                for s in &slats {
                    assert!(s.len() >= 3);
                    for [y, z] in s {
                        assert!(y.abs() <= f.opening() / 2.0 + EMBED + 1e-9 && y.abs() < f.size / 2.0);
                        assert!((-1e-9..=depth + 1e-9).contains(z));
                    }
                }
            }
        }
    }

    #[test]
    fn overlap_starts_at_the_depth_the_note_names() {
        let at = |depth: f64| request(&json!({"depth": depth})).unwrap();
        let d = at(15.0).sight_proof_depth();
        assert!(at(15.0).sight_proof() && at(d).sight_proof() && !at(d - 1.0).sight_proof());
    }

    #[test]
    fn blind_holes_need_depth() {
        let e = request(&json!({"mount": "insert", "depth": 8.0})).unwrap_err();
        assert!(matches!(e, PlanError::Field { field: "depth", .. }));
    }
}

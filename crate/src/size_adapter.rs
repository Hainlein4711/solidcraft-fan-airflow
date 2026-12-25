//! Fan to fan: two square ends with blind screw holes, a loft between them and a conical bore.
//! The larger fan sits on Z = 0.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, choice, cone_step, cylinder_step, extrude_step, field, number, round,
    rounded_square, sketch_ref, sketch_steps,
};
use crate::fans::{BlindHole, Fan, fan_param};

pub const BODY: &str = "Fan size adapter";

const OVERRUN: f64 = 1.0;
const MIN_TRANSITION: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// The larger fan, at the bottom.
    pub lower: Fan,
    pub upper: Fan,
    pub lower_hole: BlindHole,
    pub upper_hole: BlindHole,
    pub transition_length: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let a = fan_param(params, "fan_a", "120")?;
    let b = fan_param(params, "fan_b", "80")?;
    let raw = number(params, "transition_length", 0.0, (0.0, 200.0))?;
    let mount = choice(params, "mount", "insert", &["insert", "pilot"])?;
    if raw != 0.0 && raw < MIN_TRANSITION {
        return Err(field(
            "transition_length",
            format!("must be 0 (automatic) or at least {MIN_TRANSITION} mm"),
        ));
    }
    let (lower, upper) = if a.size >= b.size { (a, b) } else { (b, a) };
    let mut r = Request {
        lower,
        upper,
        lower_hole: BlindHole::new(&lower, &mount, 0.0),
        upper_hole: BlindHole::new(&upper, &mount, 0.0),
        transition_length: raw,
    };
    if raw == 0.0 {
        r.transition_length = r.support_free_length();
    }
    Ok(r)
}

impl Request {
    /// How far the walls move inwards at most: outside at the corners, or the bore.
    fn wall_step(&self) -> f64 {
        let (a, b) = (&self.lower, &self.upper);
        // From the axis to the middle of a corner's arc.
        let corner = |f: &Fan| {
            (f.size / 2.0 - f.corner_radius()) * std::f64::consts::SQRT_2 + f.corner_radius()
        };
        (corner(a) - corner(b)).max((a.opening() - b.opening()) / 2.0)
    }

    pub fn support_free_length(&self) -> f64 {
        (self.wall_step() - 1e-6).ceil().max(MIN_TRANSITION)
    }

    pub fn wall_angle_deg(&self) -> f64 {
        (self.wall_step().atan2(self.transition_length).to_degrees() * 10.0).round() / 10.0
    }

    pub fn total_height(&self) -> f64 {
        round(self.lower_hole.plate() + self.transition_length + self.upper_hole.plate())
    }
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let (a, b) = (&r.lower, &r.upper);
    let half = a.size / 2.0;
    let c = [round(origin_x + half), half];
    let at = |z: f64| [c[0], c[1], z];
    let z1 = r.lower_hole.plate();
    let z2 = round(z1 + r.transition_length);
    let top = r.total_height();
    let square = |f: &Fan| vec![rounded_square(c, f.size, f.corner_radius())];

    let mut out = sketch_steps(0.0, square(a));
    if a.size == b.size {
        out.push(extrude_step(0, 0, top, Some(BODY)));
        out.push(cylinder_step(0, at(-OVERRUN), a.opening(), top + 2.0 * OVERRUN, "cut"));
    } else {
        out.push(extrude_step(0, 0, z1, Some(BODY)));
        out.extend(sketch_steps(z1, square(a)));
        out.extend(sketch_steps(z2, square(b)));
        out.push(Step {
            command: "solid.loft",
            params: json!({
                "sections": [{"sketch": sketch_ref(1)}, {"sketch": sketch_ref(2)}],
                "operation": "join",
            }),
            part: 0,
            creates: false,
        });
        out.push(extrude_step(0, 2, top - z2, None));
        out.push(cylinder_step(0, at(-OVERRUN), a.opening(), z1 + OVERRUN, "cut"));
        out.push(cone_step(0, at(z1), a.opening(), b.opening(), z2 - z1, "cut"));
        out.push(cylinder_step(0, at(z2), b.opening(), top - z2 + OVERRUN, "cut"));
    }
    out.extend(r.lower_hole.steps(a, c, 0.0, true));
    out.extend(r.upper_hole.steps(b, c, top, false));
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let angle = r.wall_angle_deg();
    let support_free = angle <= 45.0;
    let hold = |f: &Fan, h: &BlindHole| {
        json!({"fan": f.size, "screw": f.screw(), "hole_diameter": h.diameter, "hole_depth": h.depth, "opening": f.opening()})
    };
    let mut notes = vec![if support_free {
        "Prints upright on the larger end without supports.".to_string()
    } else {
        format!(
            "The walls lean up to {angle}° from vertical: set transition_length to at least {} mm to print without supports.",
            r.support_free_length()
        )
    }];
    notes.push(if r.lower_hole.kind == "insert" {
        "The screws come through each fan into heat-set inserts.".to_string()
    } else {
        "The screws come through each fan and cut their own thread.".to_string()
    });
    json!({
        "body": body,
        "bottom": hold(&r.lower, &r.lower_hole),
        "top": hold(&r.upper, &r.upper_hole),
        "mount": r.lower_hole.kind,
        "transition_length": r.transition_length,
        "wall_angle_deg": angle,
        "support_free": support_free,
        "total_height": r.total_height(),
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn the_larger_fan_is_always_at_the_bottom() {
        let one = request(&json!({"fan_a": "80", "fan_b": "120"})).unwrap();
        assert_eq!(one, request(&json!({})).unwrap());
        assert_eq!((one.lower.size, one.upper.size), (120.0, 80.0));
    }

    #[test]
    fn automatic_transitions_need_no_supports_and_keep_a_wall() {
        for a in FANS {
            for b in FANS {
                let r = request(&json!({
                    "fan_a": format!("{}", a.size), "fan_b": format!("{}", b.size),
                }))
                .unwrap();
                assert!(r.wall_angle_deg() <= 45.0);
                assert!(r.upper.size - r.upper.opening() >= 4.0);
                assert_eq!(steps(&r, 0.0).iter().filter(|s| s.creates).count(), 1);
            }
        }
    }

    #[test]
    fn a_short_transition_is_built_but_reported() {
        let r = request(&json!({"transition_length": 10.0})).unwrap();
        let v = reply(&r, "x");
        assert_eq!(v["support_free"], false);
        assert!(v["notes"][0].as_str().unwrap().contains("transition_length"));
    }
}

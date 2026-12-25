//! Fan to round duct: the fan's plate on Z = 0, a cone and a round socket or spigot on top.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, choice, circle, cone_step, cylinder_step, extrude_step, field, number, round,
    rounded_square, sketch_steps,
};
use crate::fans::{BlindHole, Fan, fan_param, through_holes};

pub const BODY: &str = "Fan duct adapter";

const OVERRUN: f64 = 1.0;
/// Space between the cone's foot and the plate's sides, so that the two never touch.
const FOOT_INSET: f64 = 0.3;
const MIN_TRANSITION: f64 = 5.0;
/// Room for a pan head and the screwdriver around a screw's axis.
const HEAD_ROOM: f64 = 4.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub fan: Fan,
    pub duct_diameter: f64,
    pub duct_fit: String,
    pub duct_length: f64,
    pub transition_length: f64,
    pub wall: f64,
    /// `None`: the screws go through the plate.
    pub blind: Option<BlindHole>,
    pub plate: f64,
    pub opening: f64,
    pub duct_od: f64,
    pub duct_id: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let fan = fan_param(params, "fan", "120")?;
    let preset = choice(params, "duct", "100", &["100", "125", "150", "custom"])?;
    let custom = number(params, "duct_diameter", 80.0, (20.0, 200.0))?;
    let duct_diameter = preset.parse().unwrap_or(custom);
    let duct_fit = choice(params, "duct_fit", "outer", &["outer", "inner"])?;
    let clearance = number(params, "clearance", 0.4, (0.0, 3.0))?;
    let duct_length = number(params, "duct_length", 30.0, (10.0, 120.0))?;
    let raw_transition = number(params, "transition_length", 0.0, (0.0, 200.0))?;
    let wall = number(params, "wall", 2.4, (1.2, 5.0))?;
    let plate = number(params, "plate", 4.0, (2.0, 15.0))?;
    let mount = choice(params, "mount", "auto", &["auto", "through", "insert", "pilot"])?;
    let hole_diameter = number(params, "hole_diameter", 0.0, (0.0, 6.5))?;

    if raw_transition != 0.0 && raw_transition < MIN_TRANSITION {
        return Err(field(
            "transition_length",
            format!("must be 0 (automatic) or at least {MIN_TRANSITION} mm"),
        ));
    }
    if hole_diameter != 0.0 && hole_diameter < 2.0 {
        return Err(field("hole_diameter", "must be 0 (automatic) or at least 2 mm"));
    }
    let (duct_od, duct_id) = if duct_fit == "outer" {
        let od = duct_diameter - clearance;
        (round(od), round(od - 2.0 * wall))
    } else {
        let id = duct_diameter + clearance;
        (round(id + 2.0 * wall), round(id))
    };
    let opening = round(
        fan.opening()
            .min(fan.size - 2.0 * (FOOT_INSET + wall)),
    );
    let foot = opening + 2.0 * wall;
    let reachable = foot.max(duct_od) / 2.0 + HEAD_ROOM <= fan.hole_reach();
    if mount == "through" && !reachable {
        return Err(field(
            "mount",
            "the duct covers the screws from above; choose heat-set inserts, pilot holes or automatic",
        ));
    }
    let blind = match mount.as_str() {
        "auto" if reachable => None,
        "through" => None,
        "pilot" => Some(BlindHole::new(&fan, "pilot", hole_diameter)),
        _ => Some(BlindHole::new(&fan, "insert", hole_diameter)),
    };
    let plate = blind.map_or(plate, |b| plate.max(b.plate()));

    let mut r = Request {
        fan,
        duct_diameter,
        duct_fit,
        duct_length,
        transition_length: raw_transition,
        wall,
        blind,
        plate,
        opening,
        duct_od,
        duct_id,
    };
    if raw_transition == 0.0 {
        r.transition_length = r.support_free_length();
    }
    Ok(r)
}

impl Request {
    pub fn foot(&self) -> f64 {
        round(self.opening + 2.0 * self.wall)
    }

    /// The shortest whole-millimetre transition whose walls lean at most 45° from vertical.
    pub fn support_free_length(&self) -> f64 {
        let step = (self.duct_id - self.opening).abs() / 2.0;
        (step - 1e-6).ceil().max(MIN_TRANSITION)
    }

    pub fn wall_angle_deg(&self) -> f64 {
        let step = (self.duct_id - self.opening).abs() / 2.0;
        (step.atan2(self.transition_length).to_degrees() * 10.0).round() / 10.0
    }

    pub fn total_height(&self) -> f64 {
        round(self.plate + self.transition_length + self.duct_length)
    }
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let f = &r.fan;
    let reach = f.size.max(r.duct_od) / 2.0;
    let c = [round(origin_x + reach), round(reach)];
    let z_cone = r.plate;
    let z_duct = round(z_cone + r.transition_length);
    let at = |z: f64| [c[0], c[1], z];

    let mut out = sketch_steps(
        0.0,
        vec![rounded_square(c, f.size, f.corner_radius()), circle(c, r.opening)],
    );
    out.push(extrude_step(0, 0, r.plate, Some(BODY)));
    out.push(cone_step(0, at(z_cone), r.foot(), r.duct_od, r.transition_length, "join"));
    out.push(cylinder_step(0, at(z_duct), r.duct_od, r.duct_length, "join"));
    out.push(cone_step(0, at(z_cone), r.opening, r.duct_id, r.transition_length, "cut"));
    out.push(cylinder_step(0, at(z_duct), r.duct_id, r.duct_length + OVERRUN, "cut"));
    match &r.blind {
        Some(b) => out.extend(b.steps(f, c, 0.0, true)),
        None => out.extend(through_holes(0, f, c, 0.0, r.plate, false)),
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let angle = r.wall_angle_deg();
    let support_free = angle <= 45.0;
    let mut notes = vec![if support_free {
        "Prints upright on the fan plate without supports.".to_string()
    } else {
        format!(
            "The transition leans {angle}° from vertical: set transition_length to at least {} mm to print without supports.",
            r.support_free_length()
        )
    }];
    notes.push(match &r.blind {
        None => "The screws go through the plate from the duct side.".to_string(),
        Some(b) if b.kind == "insert" => format!(
            "The screws come through the fan into {} heat-set inserts in the plate's underside.",
            r.fan.screw()
        ),
        Some(_) => format!(
            "The screws come through the fan and cut their own {} thread in the plate.",
            r.fan.screw()
        ),
    });
    json!({
        "body": body,
        "fan": r.fan.size,
        "duct_diameter": r.duct_diameter,
        "duct_fit": r.duct_fit,
        "duct_outside": r.duct_od,
        "duct_inside": r.duct_id,
        "opening": r.opening,
        "plate_thickness": r.plate,
        "transition_length": r.transition_length,
        "wall_angle_deg": angle,
        "support_free": support_free,
        "total_height": r.total_height(),
        "mount": r.blind.map_or("through", |b| b.kind),
        "hole_diameter": r.blind.map_or(r.fan.hole_diameter, |b| b.diameter),
        "screw": r.fan.screw(),
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn fits_put_the_clearance_on_the_right_side() {
        let r = request(&json!({"duct": "100"})).unwrap();
        assert_eq!((r.duct_od, r.duct_id), (99.6, 94.8));
        let r = request(&json!({"duct": "125", "duct_fit": "inner"})).unwrap();
        assert_eq!((r.duct_od, r.duct_id), (130.2, 125.4));
    }

    #[test]
    fn a_wide_duct_gets_blind_holes_and_refuses_through_holes() {
        let r = request(&json!({"fan": "120", "duct": "100"})).unwrap();
        assert_eq!((r.blind, r.plate), (None, 4.0));
        let r = request(&json!({"fan": "120", "duct": "150"})).unwrap();
        assert_eq!(r.blind.unwrap().kind, "insert");
        assert_eq!(r.plate, 11.0);
        let e = request(&json!({"fan": "120", "duct": "150", "mount": "through"})).unwrap_err();
        assert!(matches!(e, PlanError::Field { field: "mount", .. }));
    }

    #[test]
    fn automatic_transitions_need_no_supports() {
        for f in FANS {
            for duct in [20.0, 38.0, 100.0, 200.0] {
                let r = request(&json!({
                    "fan": format!("{}", f.size), "duct": "custom", "duct_diameter": duct,
                }))
                .unwrap();
                assert!(r.wall_angle_deg() <= 45.0, "{} {duct}", f.size);
                assert!(r.foot() < f.size);
            }
        }
        let r = request(&json!({"duct": "custom", "duct_diameter": 40, "transition_length": 10})).unwrap();
        assert!(r.wall_angle_deg() > 45.0);
        assert_eq!(reply(&r, "x")["support_free"], false);
    }
}

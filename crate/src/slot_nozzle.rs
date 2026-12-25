//! Fan to slot nozzle: the fan's plate on Z = 0 and a transition to a flat, wide outlet on top.

use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, choice, circle, extrude_step, field, number, round, rounded_square,
    sketch_steps,
};
use crate::fans::{BlindHole, Fan, HEAD_ROOM, blind_note, fan_param, through_holes};
use crate::nozzle::{MIN_TRANSITION, Nozzle, Outline};

pub const BODY: &str = "Fan slot nozzle";

/// Space between the transition's foot and the plate's sides, so that the two never touch.
const FOOT_INSET: f64 = 0.3;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub fan: Fan,
    pub slot: [f64; 2],
    pub opening: f64,
    /// `None`: the screws go through the plate.
    pub blind: Option<BlindHole>,
    pub plate: f64,
    pub nozzle: Nozzle,
}

/// A slot's outline: its corners are rounded where its height leaves room.
pub fn slot_outline(width: f64, height: f64) -> Outline {
    Outline::Rect(width, height, round((height / 2.0 - 0.5).clamp(0.5, 2.0)))
}

pub fn transition_param(params: &Value) -> Result<f64, PlanError> {
    let length = number(params, "transition_length", 0.0, (0.0, 200.0))?;
    if length != 0.0 && length < MIN_TRANSITION {
        return Err(field(
            "transition_length",
            format!("must be 0 (automatic) or at least {MIN_TRANSITION} mm"),
        ));
    }
    Ok(length)
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let fan = fan_param(params, "fan", "120")?;
    let width = number(params, "slot_width", 100.0, (10.0, 300.0))?;
    let height = number(params, "slot_height", 12.0, (3.0, 100.0))?;
    let lip = number(params, "lip_length", 10.0, (2.0, 100.0))?;
    let wall = number(params, "wall", 2.4, (1.2, 5.0))?;
    let plate = number(params, "plate", 4.0, (2.0, 15.0))?;
    let mount = choice(params, "mount", "auto", &["auto", "through", "insert", "pilot"])?;
    let transition = transition_param(params)?;

    let opening = round(fan.opening().min(fan.size - 2.0 * (FOOT_INSET + wall)));
    let bore = (Outline::Round(opening), slot_outline(width, height));
    let mut nozzle = Nozzle {
        from: (bore.0.offset(wall), bore.0),
        to: (bore.1.offset(wall), bore.1),
        transition,
        end: lip,
    };
    if transition == 0.0 {
        nozzle.transition = nozzle.support_free_length();
    }
    // Everything above the plate stays inside the larger of the foot and the slot's corners.
    let [a, b] = nozzle.to.0.half();
    let reach = a.hypot(b).max(opening / 2.0 + wall);
    let reachable = reach + HEAD_ROOM <= fan.hole_reach();
    if mount == "through" && !reachable {
        return Err(field(
            "mount",
            "the nozzle covers the screws from above; choose heat-set inserts, pilot holes or automatic",
        ));
    }
    let blind = match mount.as_str() {
        "auto" if reachable => None,
        "through" => None,
        "pilot" => Some(BlindHole::new(&fan, "pilot", 0.0)),
        _ => Some(BlindHole::new(&fan, "insert", 0.0)),
    };
    Ok(Request {
        fan,
        slot: [width, height],
        opening,
        blind,
        plate: blind.map_or(plate, |b| plate.max(b.plate())),
        nozzle,
    })
}

impl Request {
    pub fn total_height(&self) -> f64 {
        round(self.plate + self.nozzle.transition + self.nozzle.end)
    }

    /// The slot's share of the fan's opening, in percent.
    pub fn area_percent(&self) -> f64 {
        (self.nozzle.to.1.area() / self.nozzle.from.1.area() * 100.0).round()
    }
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let f = &r.fan;
    let [a, b] = r.nozzle.to.0.half();
    let half = f.size / 2.0;
    let c = [round(origin_x + half.max(a)), round(half.max(b))];
    let mut out = sketch_steps(
        0.0,
        vec![rounded_square(c, f.size, f.corner_radius()), circle(c, r.opening)],
    );
    out.push(extrude_step(0, 0, r.plate, Some(BODY)));
    out.extend(r.nozzle.steps(c, r.plate, 1));
    match &r.blind {
        Some(b) => out.extend(b.steps(f, c, 0.0, true)),
        None => out.extend(through_holes(0, f, c, 0.0, r.plate, false)),
    }
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let angle = r.nozzle.wall_angle_deg();
    let mut notes = vec![
        r.nozzle.print_note("Prints upright on the fan plate"),
        blind_note(&r.fan, r.blind.as_ref()),
    ];
    if r.area_percent() < 50.0 {
        notes.push(format!(
            "The slot has {} % of the fan's opening: an axial fan moves much less air through a narrow outlet. A larger slot or a blower helps.",
            r.area_percent()
        ));
    }
    json!({
        "body": body,
        "fan": r.fan.size,
        "slot": r.slot,
        "slot_area_percent": r.area_percent(),
        "opening": r.opening,
        "plate_thickness": r.plate,
        "transition_length": r.nozzle.transition,
        "wall_angle_deg": angle,
        "support_free": angle <= 45.0,
        "total_height": r.total_height(),
        "mount": r.blind.map_or("through", |b| b.kind),
        "screw": r.fan.screw(),
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fans::FANS;

    #[test]
    fn a_slot_over_the_screws_gets_blind_holes() {
        let auto = |w: f64| request(&json!({"slot_width": w})).unwrap();
        assert!(auto(100.0).blind.is_none());
        let wide = auto(200.0);
        assert!(wide.blind.is_some() && wide.plate >= wide.blind.unwrap().plate());
        let e = request(&json!({"slot_width": 200.0, "mount": "through"})).unwrap_err();
        assert!(matches!(e, PlanError::Field { field: "mount", .. }));
    }

    #[test]
    fn every_fan_works_with_the_smallest_and_largest_slot() {
        for f in FANS {
            for (w, h) in [(10.0, 3.0), (300.0, 100.0)] {
                let r = request(&json!({"fan": format!("{}", f.size), "slot_width": w, "slot_height": h})).unwrap();
                assert!(r.nozzle.wall_angle_deg() <= 45.0);
            }
        }
    }
}

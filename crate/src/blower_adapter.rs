//! Blower (radial fan) adapter: a socket that slips over the blower's rectangular outlet, and a
//! transition to a round duct or a slot. The socket stands on Z = 0.

use serde_json::{Value, json};

use crate::common::{PlanError, Step, choice, extrude_step, field, number, round};
use crate::nozzle::{Nozzle, Outline, loft, outline_sketch};
use crate::slot_nozzle::{slot_outline, transition_param};

pub const BODY: &str = "Blower adapter";

const OVERRUN: f64 = 1.0;
/// The bevel the blower's outlet stops at, on every side. At 45° it needs no support.
const STOP: f64 = 1.2;
/// Corner radius of the socket: small enough for a square outlet within the usual clearance.
const CORNER: f64 = 0.5;
const MIN_BORE: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub outlet: [f64; 2],
    pub socket: Outline,
    pub depth: f64,
    pub end: String,
    pub nozzle: Nozzle,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let width = number(params, "outlet_width", 20.0, (5.0, 200.0))?;
    let height = number(params, "outlet_height", 15.0, (5.0, 200.0))?;
    let clearance = number(params, "clearance", 0.4, (0.0, 3.0))?;
    let depth = number(params, "socket_depth", 10.0, (3.0, 60.0))?;
    let end = choice(params, "end", "round", &["round", "slot"])?;
    let duct = number(params, "duct_diameter", 40.0, (10.0, 200.0))?;
    let fit = choice(params, "duct_fit", "outer", &["outer", "inner"])?;
    let duct_clearance = number(params, "duct_clearance", 0.4, (0.0, 3.0))?;
    let slot_width = number(params, "slot_width", 60.0, (5.0, 300.0))?;
    let slot_height = number(params, "slot_height", 5.0, (2.0, 100.0))?;
    let length = number(params, "end_length", 15.0, (2.0, 120.0))?;
    let wall = number(params, "wall", 2.0, (1.2, 5.0))?;
    let transition = transition_param(params)?;

    let socket = Outline::Rect(round(width + clearance), round(height + clearance), CORNER);
    let bore = socket.offset(-STOP);
    let to = match (end.as_str(), fit.as_str()) {
        ("slot", _) => slot_outline(slot_width, slot_height),
        (_, "outer") => Outline::Round(round(duct - duct_clearance - 2.0 * wall)),
        _ => Outline::Round(round(duct + duct_clearance)),
    };
    if to.half()[0] * 2.0 < MIN_BORE {
        return Err(field("wall", format!("leaves a duct bore below {MIN_BORE} mm")));
    }
    let mut nozzle = Nozzle {
        from: (socket.offset(wall), bore),
        to: (to.offset(wall), to),
        transition,
        end: length,
    };
    if transition == 0.0 {
        nozzle.transition = nozzle.support_free_length();
    }
    Ok(Request {
        outlet: [width, height],
        socket,
        depth,
        end,
        nozzle,
    })
}

impl Request {
    fn base(&self) -> f64 {
        round(self.depth + STOP)
    }

    pub fn total_height(&self) -> f64 {
        round(self.base() + self.nozzle.transition + self.nozzle.end)
    }
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let reach = |i: usize| r.nozzle.from.0.half()[i].max(r.nozzle.to.0.half()[i]);
    let c = [round(origin_x + reach(0)), round(reach(1))];
    let mut out = outline_sketch(r.nozzle.from.0, c, 0.0);
    out.push(extrude_step(0, 0, r.base(), Some(BODY)));
    out.extend(r.nozzle.steps(c, r.base(), 1));
    // The socket, open downwards, and its bevelled stop (sketches 5 and 6).
    out.extend(outline_sketch(r.socket, c, r.depth));
    let mut socket = extrude_step(0, 5, r.depth + OVERRUN, None);
    socket.params["operation"] = json!("cut");
    socket.params["direction"] = json!("negative");
    out.push(socket);
    out.extend(outline_sketch(r.nozzle.from.1, c, r.base()));
    out.push(loft(5, 6, "cut"));
    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    let angle = r.nozzle.wall_angle_deg();
    let [w, h] = r.nozzle.to.1.half().map(|v| round(2.0 * v));
    json!({
        "body": body,
        "outlet": r.outlet,
        "socket": r.socket.half().map(|v| round(2.0 * v)),
        "socket_depth": r.depth,
        "end": r.end,
        "end_bore": if r.end == "slot" { json!([w, h]) } else { json!(w) },
        "transition_length": r.nozzle.transition,
        "wall_angle_deg": angle,
        "support_free": angle <= 45.0,
        "total_height": r.total_height(),
        "notes": [
            r.nozzle.print_note("Prints upright on the socket"),
            "Outlets differ between makers: enter the outside of yours, measured with calipers.",
            "The socket holds by friction only; secure it with tape or glue where it could fall off.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_too_thick_wall_is_refused() {
        let e = request(&json!({"duct_diameter": 10.0, "wall": 5.0})).unwrap_err();
        assert!(matches!(e, PlanError::Field { field: "wall", .. }));
        assert!(request(&json!({"duct_diameter": 10.0, "wall": 5.0, "end": "slot"})).is_ok());
    }

    #[test]
    fn the_smallest_outlet_still_has_a_bore() {
        let r = request(&json!({"outlet_width": 5.0, "outlet_height": 5.0, "clearance": 0.0})).unwrap();
        assert!(r.nozzle.from.1.half()[0] * 2.0 >= MIN_BORE);
    }
}

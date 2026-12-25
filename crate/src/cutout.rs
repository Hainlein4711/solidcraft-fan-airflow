//! Fan cutout: the fan's air opening, screw holes and an optional grille in a flat wall of an
//! existing part. The entry reads the face and the wall first, then plans every step from that.

use serde_json::{Value, json};

use crate::common::{NO_BODY, PlanError, SKETCH_CREATE, Step, boolean, choice, field, number, round, sketch_ref};
use crate::fans::Fan;
use crate::grid;
use crate::guard;

/// The wall is probed every `PROBE_STEP` along the normal, at `PROBE_POINTS` points (the most
/// `inspect.classify_points` takes).
const PROBE_STEP: f64 = 0.1;
const PROBE_POINTS: usize = 256;
/// A face counts as level (up or down when printed) above this cosine to world Z.
const LEVEL: f64 = 0.9;
/// How far a cut runs on past the wall's far side.
const OVERRUN: f64 = 0.2;
/// Material that must surround the opening and every screw hole.
const RIM: f64 = 1.0;
/// Distance from the wall's two sides at which the material around the cutout is checked.
const SKIN: f64 = 0.02;
/// How far behind the wall something counts as being in the fan's way.
const BEHIND: f64 = 0.5;
/// The thinnest wall that still gets a countersink, less its depth.
const LAND: f64 = 0.6;

type V3 = [f64; 3];

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub body: String,
    pub index: u64,
    pub point: V3,
    pub at_point: bool,
    pub offset: [f64; 2],
    pub rotation: f64,
    pub screw_holes: bool,
    pub countersink: bool,
    /// The grille, sized by the fan guard's own rules; `None` leaves the opening clear.
    pub grille: Option<guard::Request>,
    pub fan: Fan,
}

pub fn vec3(v: Option<&Value>) -> Option<V3> {
    let a = v?.as_array()?;
    match a.as_slice() {
        [x, y, z] => {
            let p = [x.as_f64()?, y.as_f64()?, z.as_f64()?];
            p.iter().all(|c| c.is_finite()).then_some(p)
        }
        _ => None,
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let missing = || field("face", "pick one point on a flat face");
    let pick = params
        .get("face")
        .and_then(Value::as_array)
        .filter(|a| a.len() == 1)
        .and_then(|a| a.first())
        .ok_or_else(missing)?;
    if pick.get("type").and_then(Value::as_str) != Some("face") {
        return Err(field("face", "must be a face, not an edge or a point"));
    }
    let body = pick
        .get("body")
        .and_then(Value::as_str)
        .filter(|b| !b.is_empty())
        .ok_or_else(missing)?;
    let index = pick.get("index").and_then(Value::as_u64).ok_or_else(missing)?;
    let point = vec3(pick.get("point")).ok_or_else(missing)?;
    let at_point = choice(params, "position", "centre", &["centre", "point"])? == "point";
    let offset = [
        number(params, "offset_x", 0.0, (-1000.0, 1000.0))?,
        number(params, "offset_y", 0.0, (-1000.0, 1000.0))?,
    ];
    let rotation = number(params, "rotation", 0.0, (-180.0, 180.0))?;
    let pattern = choice(params, "pattern", "none", &["none", "rings", "honeycomb", "slots"])?;
    let mut sizes = params.clone();
    if pattern == "none" {
        // Only the fan matters, so leftover pattern values cannot be wrong.
        sizes = json!({"fan": params.get("fan").cloned().unwrap_or(Value::Null), "gap": 3.0, "bar_width": 1.2});
    } else {
        sizes["thickness"] = Value::Null;
    }
    let sized = guard::request(&sizes)?;
    Ok(Request {
        body: body.to_string(),
        index,
        point,
        at_point,
        offset,
        rotation,
        screw_holes: boolean(params, "screw_holes", true)?,
        countersink: boolean(params, "countersink", false)?,
        fan: sized.fan,
        grille: (pattern != "none").then_some(sized),
    })
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V3) -> Option<V3> {
    let len = dot(a, a).sqrt();
    (len.is_finite() && len > 1e-9).then(|| a.map(|v| v / len))
}

/// `p + x·a + y·b + z·c`
fn along(p: V3, frame: [V3; 3], by: V3) -> V3 {
    std::array::from_fn(|i| p[i] + frame[0][i] * by[0] + frame[1][i] * by[1] + frame[2][i] * by[2])
}

/// Where the cutout goes: its centre on the face and the directions right, up and outwards, as
/// seen by someone looking at the face.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub centre: V3,
    pub frame: [V3; 3],
    pub upright: bool,
}

impl Place {
    /// The world point at `(x, y)` in the face and `z` outwards.
    pub fn at(&self, x: f64, y: f64, z: f64) -> V3 {
        along(self.centre, self.frame, [x, y, z]).map(round)
    }
}

fn faces(reply: &Value) -> impl Iterator<Item = &Value> {
    reply.get("faces").and_then(Value::as_array).into_iter().flatten()
}

pub fn place(r: &Request, model_faces: &Value) -> Result<Place, PlanError> {
    let face = faces(model_faces)
        .find(|f| f.get("index").and_then(Value::as_u64) == Some(r.index))
        .ok_or_else(|| field("face", "is no longer in the design; pick it again"))?;
    let n = vec3(face.get("plane_normal"))
        .and_then(unit)
        .ok_or_else(|| field("face", "must be flat"))?;
    let middle = vec3(face.get("centroid")).ok_or_else(|| field("face", "has no centre"))?;
    let upright = n[2].abs() <= LEVEL;
    // Up is the print's up on a wall and world Y on a level face.
    let up = if upright { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let k = dot(up, n);
    let y0 = unit([up[0] - k * n[0], up[1] - k * n[1], up[2] - k * n[2]])
        .ok_or_else(|| field("face", "must be flat"))?;
    let x0 = cross(y0, n);
    let start = if r.at_point { r.point } else { middle };
    let centre = along(start, [x0, y0, n], [r.offset[0], r.offset[1], 0.0]).map(round);
    let (s, c) = r.rotation.to_radians().sin_cos();
    let turn = |a: f64, b: f64| -> V3 { std::array::from_fn(|i| a * x0[i] + b * y0[i]) };
    Ok(Place {
        centre,
        frame: [turn(c, s), turn(-s, c), n],
        upright,
    })
}

/// Points from the centre into the wall, to find how thick it is.
pub fn probe(r: &Request, p: &Place) -> Value {
    let points: Vec<V3> = (0..PROBE_POINTS)
        .map(|k| p.at(0.0, 0.0, -PROBE_STEP * (k as f64 + 0.5)))
        .collect();
    json!({"body": r.body, "points": points})
}

fn inside(reply: &Value) -> Vec<bool> {
    reply
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| p.get("class").and_then(Value::as_str) == Some("inside"))
        .collect()
}

/// The wall's thickness at the centre. `flat` when its far side is a flat face parallel to the
/// picked one; the thickness is exact then, and otherwise at most one probe step too large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    pub thickness: f64,
    pub flat: bool,
}

pub fn wall(probed: &Value, p: &Place, model_faces: &Value) -> Result<Wall, PlanError> {
    let hits = inside(probed);
    let rough = match hits.iter().position(|hit| !hit) {
        Some(0) => {
            return Err(field(
                "face",
                "has no material at the cutout's centre; move it with the offsets or pick another point",
            ));
        }
        Some(k) => PROBE_STEP * (k as f64 + 0.5),
        None => {
            return Err(field(
                "face",
                format!(
                    "must belong to a wall at most {} mm thick",
                    PROBE_STEP * PROBE_POINTS as f64
                ),
            ));
        }
    };
    let n = p.frame[2];
    let exact = faces(model_faces)
        .filter(|f| {
            vec3(f.get("plane_normal"))
                .and_then(unit)
                .is_some_and(|m| dot(m, n) < -1.0 + 1e-9)
        })
        .filter_map(|f| {
            let c = vec3(f.get("centroid"))?;
            Some(dot([p.centre[0] - c[0], p.centre[1] - c[1], p.centre[2] - c[2]], n))
        })
        .find(|t| *t <= rough + 1e-6 && *t >= rough - PROBE_STEP - 1e-6);
    Ok(Wall {
        thickness: round(exact.unwrap_or(rough)),
        flat: exact.is_some(),
    })
}

/// Points around the opening and the screw holes, just inside both sides of the wall and just
/// behind it: first all of the front, then all of the back, then all behind.
pub fn surroundings(r: &Request, p: &Place, w: &Wall) -> Value {
    let ring = |c: [f64; 2], radius: f64, count: usize| {
        (0..count).map(move |i| {
            let (s, k) = (std::f64::consts::TAU * i as f64 / count as f64).sin_cos();
            [c[0] + radius * k, c[1] + radius * s]
        })
    };
    let mut at: Vec<[f64; 2]> = ring([0.0, 0.0], r.fan.opening() / 2.0 + RIM, 36).collect();
    if r.screw_holes {
        for hole in r.fan.holes([0.0, 0.0]) {
            at.extend(ring(hole, r.fan.hole_diameter / 2.0 + RIM, 8));
        }
    }
    let points: Vec<V3> = [-SKIN, SKIN - w.thickness, -w.thickness - BEHIND]
        .iter()
        .flat_map(|z| at.iter().map(|[x, y]| p.at(*x, *y, *z)))
        .collect();
    json!({"body": r.body, "points": points})
}

/// Refuses a cutout that leaves the wall; true when something stands behind the wall.
pub fn check_surroundings(r: &Request, classified: &Value) -> Result<bool, PlanError> {
    let hits = inside(classified);
    let count = hits.len() / 3;
    let ok = count > 0 && hits.iter().take(count).all(|h| *h);
    if !ok {
        return Err(field(
            "face",
            format!(
                "has no room for the {} mm fan here: the opening or a screw hole would meet an edge or a hole",
                r.fan.size
            ),
        ));
    }
    if !hits.iter().skip(count).take(count).all(|h| *h) {
        return Err(field(
            "face",
            "must belong to a wall of even thickness around the whole cutout",
        ));
    }
    Ok(hits.iter().skip(2 * count).any(|h| *h))
}

fn sketch(p: &Place, drawing: Vec<(&'static str, Value)>) -> Vec<Step> {
    let on_plane = |command, params| Step {
        command,
        params,
        part: NO_BODY,
        creates: false,
    };
    let mut out = vec![on_plane(
        SKETCH_CREATE,
        json!({"plane": {
            "origin": p.centre,
            "x_dir": p.frame[0].map(round),
            "y_dir": p.frame[1].map(round),
        }}),
    )];
    out.extend(drawing.into_iter().map(|(c, v)| on_plane(c, v)));
    out.push(on_plane("sketch.finish", json!({})));
    out
}

fn circle(c: [f64; 2], diameter: f64) -> (&'static str, Value) {
    crate::common::circle(c, diameter)
}

/// Extrudes a sketch from the face into the wall.
fn inwards(index: usize, distance: f64, op: &str) -> Step {
    Step {
        command: "solid.extrude",
        params: json!({
            "sketch": sketch_ref(index),
            "distance": round(distance),
            "direction": "negative",
            "operation": op,
        }),
        part: 0,
        creates: false,
    }
}

/// A bar across the opening, `at` from its centre, as a sketch rectangle.
fn bar(opening: f64, at: f64, width: f64, horizontal: bool) -> (&'static str, Value) {
    let half = grid::half_length(opening, at, width);
    let (a, b) = ([-half, at - width / 2.0], [half, at + width / 2.0]);
    let turn = |[x, y]: [f64; 2]| if horizontal { [x, y] } else { [y, x] };
    (
        "sketch.rectangle.two_point",
        json!({"p0": turn(a).map(round), "p1": turn(b).map(round)}),
    )
}

pub fn steps(r: &Request, p: &Place, w: &Wall) -> Result<Vec<Step>, PlanError> {
    if r.grille.is_some() && !w.flat {
        return Err(field(
            "pattern",
            "needs a wall whose far side is flat and parallel to the picked face; choose None",
        ));
    }
    let opening = r.fan.opening();
    let through = w.thickness + OVERRUN;
    let holes = r.fan.holes([0.0, 0.0]);
    let sink = ((r.fan.countersink_diameter() - r.fan.hole_diameter) / 2.0).min(w.thickness - LAND);
    let sunk = r.screw_holes && r.countersink && sink > 0.0;
    let honeycomb = r.grille.as_ref().is_some_and(|g| g.pattern == "honeycomb");

    let mut out = Vec::new();
    let mut sketches = 0;
    // Holes before the honeycomb: cutting into a plate with hundreds of cells takes much longer.
    if sunk {
        for [x, y] in holes {
            out.push(Step {
                command: "solid.hole",
                params: json!({
                    "position": p.at(x, y, 0.0),
                    "direction": p.frame[2].map(|v| round(-v)),
                    "diameter": r.fan.hole_diameter,
                    "depth": round(through),
                    "type": "countersink",
                    "cs_diameter": round(r.fan.hole_diameter + 2.0 * sink),
                    "cs_angle": 90,
                }),
                part: 0,
                creates: false,
            });
        }
    }
    let mut cut = Vec::new();
    if r.screw_holes && !sunk {
        cut.extend(holes.map(|c| circle(c, r.fan.hole_diameter)));
    }
    if !honeycomb {
        cut.push(circle([0.0, 0.0], opening));
    }
    if !cut.is_empty() {
        out.extend(sketch(p, cut));
        out.push(inwards(sketches, through, "cut"));
        sketches += 1;
    }
    let Some(g) = &r.grille else {
        return Ok(out);
    };
    let t = w.thickness;
    let mut join = |drawing: Vec<(&'static str, Value)>| {
        if !drawing.is_empty() {
            out.extend(sketch(p, drawing));
            out.push(inwards(sketches, t, "join"));
            sketches += 1;
        }
    };
    match g.pattern.as_str() {
        "rings" => {
            join(vec![bar(opening, 0.0, g.bar_width, true)]);
            join(vec![bar(opening, 0.0, g.bar_width, false)]);
            join(g.ring_circles().iter().map(|d| circle([0.0, 0.0], *d)).collect());
        }
        "slots" => {
            join(
                grid::positions(opening, g.gap, g.bar_width)
                    .iter()
                    .map(|x| bar(opening, *x, g.bar_width, false))
                    .collect(),
            );
            join(
                (1..=g.cross_bars)
                    .map(|i| opening * (i as f64 / (g.cross_bars + 1) as f64 - 0.5))
                    .map(|y| bar(opening, y, g.bar_width, true))
                    .collect(),
            );
        }
        _ => {
            out.extend(sketch(p, vec![circle([0.0, 0.0], opening)]));
            out.push(Step {
                command: "solid.cell_grid",
                params: json!({
                    "sketch": sketch_ref(sketches),
                    "shape": "hexagon",
                    "size": round(g.gap),
                    "web": round(g.bar_width),
                    "anchor": p.centre,
                    // On a wall every cell stands on a point and prints without a flat top.
                    "angle": if p.upright { "30 deg" } else { "0 deg" },
                    "clip": "whole",
                    "direction": "negative",
                    "depth": round(through),
                }),
                part: 0,
                creates: false,
            });
        }
    }
    Ok(out)
}

pub fn reply(r: &Request, p: &Place, w: &Wall, behind: bool) -> Value {
    let mut notes = Vec::new();
    if behind {
        notes.push("Something stands behind the wall next to the cutout: check that the fan fits there.".to_string());
    }
    if r.countersink && r.screw_holes && w.thickness <= LAND {
        notes.push("The wall is too thin for countersinks, so the screw holes are plain.".to_string());
    }
    if r.grille.is_some() {
        notes.push(
            "The gap is a dimension, not a safety rating: check the finger protection your device needs."
                .to_string(),
        );
    }
    json!({
        "body": r.body,
        "fan": r.fan.size,
        "centre": p.centre,
        "wall_thickness": w.thickness,
        "opening": r.fan.opening(),
        "pattern": r.grille.as_ref().map_or("none", |g| g.pattern.as_str()),
        "gap": r.grille.as_ref().map(guard::Request::actual_gap),
        "hole_spacing": r.fan.hole_spacing,
        "screw": if r.screw_holes { r.fan.screw() } else { "none" },
        "notes": notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(more: Value) -> Value {
        let mut p = json!({"face": [{"type": "face", "body": "Case", "index": 2, "point": [10.0, 0.0, 20.0]}]});
        for (k, v) in more.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    }

    fn model() -> Value {
        json!({"faces": [
            {"index": 2, "plane_normal": [0.0, -1.0, 0.0], "centroid": [100.0, 0.0, 40.0]},
            {"index": 5, "plane_normal": [0.0, 1.0, 0.0], "centroid": [90.0, 3.0, 40.0]},
            {"index": 7, "plane_normal": null, "centroid": [0.0, 0.0, 0.0]},
        ]})
    }

    fn classes(inside: usize, of: usize) -> Value {
        let results: Vec<Value> = (0..of)
            .map(|i| json!({"class": if i < inside { "inside" } else { "outside" }}))
            .collect();
        json!({"results": results})
    }

    #[test]
    fn the_frame_is_right_up_and_outwards_seen_from_outside() {
        let r = request(&params(json!({"offset_x": 5.0, "offset_y": -2.0}))).unwrap();
        let p = place(&r, &model()).unwrap();
        assert_eq!(p.centre, [105.0, 0.0, 38.0]);
        assert_eq!(p.at(1.0, 0.0, 0.0), [106.0, 0.0, 38.0]);
        assert_eq!(p.at(0.0, 1.0, 2.0), [105.0, -2.0, 39.0]);
        assert!(p.upright);
        for (a, b) in [(0, 1), (1, 2), (0, 2)] {
            assert!(dot(p.frame[a], p.frame[b]).abs() < 1e-9);
        }
    }

    #[test]
    fn the_picked_point_is_used_when_asked() {
        let r = request(&params(json!({"position": "point"}))).unwrap();
        assert_eq!(place(&r, &model()).unwrap().centre, [10.0, 0.0, 20.0]);
    }

    #[test]
    fn a_round_or_missing_face_is_refused() {
        let mut p = params(json!({}));
        for index in [7, 99] {
            p["face"][0]["index"] = json!(index);
            let e = place(&request(&p).unwrap(), &model()).unwrap_err();
            assert!(matches!(e, PlanError::Field { field: "face", .. }));
        }
    }

    #[test]
    fn the_wall_takes_its_thickness_from_the_far_face() {
        let r = request(&params(json!({}))).unwrap();
        let p = place(&r, &model()).unwrap();
        // 3 mm: the 30th point (2.95) is the last inside.
        assert_eq!(wall(&classes(30, 256), &p, &model()).unwrap(), Wall { thickness: 3.0, flat: true });
        let w = wall(&classes(50, 256), &p, &model()).unwrap();
        assert!(!w.flat && (w.thickness - 5.05).abs() < 1e-9);
        assert!(wall(&classes(0, 256), &p, &model()).is_err());
        assert!(wall(&classes(256, 256), &p, &model()).is_err());
    }

    #[test]
    fn every_check_fits_one_call_and_names_the_problem() {
        let r = request(&params(json!({}))).unwrap();
        let p = place(&r, &model()).unwrap();
        let w = Wall { thickness: 3.0, flat: true };
        let n = surroundings(&r, &p, &w)["points"].as_array().unwrap().len();
        assert!(n <= PROBE_POINTS && n.is_multiple_of(3));
        assert_eq!(check_surroundings(&r, &classes(2 * n / 3, n)), Ok(false));
        assert_eq!(check_surroundings(&r, &classes(n, n)), Ok(true));
        assert!(check_surroundings(&r, &classes(n / 3, n)).is_err());
        assert!(check_surroundings(&r, &classes(3, n)).is_err());
        assert!(check_surroundings(&r, &json!({})).is_err());
    }

    #[test]
    fn a_grille_needs_a_flat_far_side() {
        let r = request(&params(json!({"pattern": "slots"}))).unwrap();
        let p = place(&r, &model()).unwrap();
        assert!(steps(&r, &p, &Wall { thickness: 3.0, flat: false }).is_err());
        assert!(steps(&r, &p, &Wall { thickness: 3.0, flat: true }).is_ok());
    }

    #[test]
    fn without_a_pattern_its_values_do_not_matter() {
        assert!(request(&params(json!({"fan": "40", "gap": 20.0}))).is_ok());
        assert!(request(&params(json!({"fan": "40", "gap": 20.0, "pattern": "rings"}))).is_err());
    }
}

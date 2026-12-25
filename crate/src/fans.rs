//! Axial fan sizes and what every tool builds from them: the plate outline, the screw holes and
//! the air opening.

use serde_json::Value;

use crate::common::{PlanError, Step, choice, cone_step, cylinder_step, field, round};

const OVERRUN: f64 = 1.0;
/// The narrowest rim around the air opening, so that it stays printable.
const MIN_RIM: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fan {
    pub size: f64,
    /// Centre-to-centre distance of the screw holes.
    pub hole_spacing: f64,
    pub hole_diameter: f64,
    /// Diameter of the fan's blade circle.
    pub bore: f64,
}

const fn fan(size: f64, hole_spacing: f64, hole_diameter: f64, bore: f64) -> Fan {
    Fan {
        size,
        hole_spacing,
        hole_diameter,
        bore,
    }
}

/// The same sizes as the fans of the Reference Parts plugin, so printed parts fit its placeholders.
pub const FANS: &[Fan] = &[
    fan(40.0, 32.0, 3.4, 38.0),
    fan(50.0, 40.0, 4.3, 48.0),
    fan(60.0, 50.0, 4.3, 57.0),
    fan(70.0, 60.0, 4.3, 67.0),
    fan(80.0, 71.5, 4.3, 77.0),
    fan(92.0, 82.5, 4.3, 89.0),
    fan(120.0, 105.0, 4.3, 116.0),
    fan(140.0, 124.5, 4.3, 136.0),
];

const SIZES: &[&str] = &["40", "50", "60", "70", "80", "92", "120", "140"];

pub fn fan_param(params: &Value, key: &'static str, default: &str) -> Result<Fan, PlanError> {
    let size = choice(params, key, default, SIZES)?;
    FANS.iter()
        .find(|f| format!("{}", f.size) == size)
        .copied()
        .ok_or_else(|| field(key, "is not a fan size"))
}

impl Fan {
    /// The plate's corner radius: the corners are concentric with the screw holes.
    pub fn corner_radius(&self) -> f64 {
        round((self.size - self.hole_spacing) / 2.0)
    }

    /// The air opening: the blade circle, or less where the rim would get too thin.
    pub fn opening(&self) -> f64 {
        round(self.bore.min(self.size - 2.0 * MIN_RIM))
    }

    /// Distance of a screw hole from the fan's axis.
    pub fn hole_reach(&self) -> f64 {
        self.hole_spacing / 2.0 * std::f64::consts::SQRT_2
    }

    pub fn screw(&self) -> &'static str {
        if self.size < 50.0 { "M3" } else { "M4" }
    }

    pub fn holes(&self, c: [f64; 2]) -> [[f64; 2]; 4] {
        let h = self.hole_spacing / 2.0;
        [[-h, -h], [h, -h], [h, h], [-h, h]].map(|[x, y]| [round(c[0] + x), round(c[1] + y)])
    }

    /// The countersink's largest diameter: twice the hole, or less to stay inside the plate.
    pub fn countersink_diameter(&self) -> f64 {
        round((2.0 * self.hole_diameter).min(self.size - self.hole_spacing - 1.0))
    }
}

/// The four through holes of a plate from `z` to `z + thickness`, countersunk from above.
pub fn through_holes(
    part: usize,
    fan: &Fan,
    c: [f64; 2],
    z: f64,
    thickness: f64,
    countersink: bool,
) -> Vec<Step> {
    let d = fan.hole_diameter;
    let mut out = Vec::new();
    for [x, y] in fan.holes(c) {
        let base = [x, y, z - OVERRUN];
        out.push(cylinder_step(part, base, d, thickness + 2.0 * OVERRUN, "cut"));
        if countersink {
            // A 90° cone, run on above the plate by OVERRUN so that no face is coplanar.
            let depth = ((fan.countersink_diameter() - d) / 2.0).min(thickness - 0.6);
            out.push(cone_step(
                part,
                [x, y, z + thickness - depth],
                d,
                d + 2.0 * (depth + OVERRUN),
                depth + OVERRUN,
                "cut",
            ));
        }
    }
    out
}

/// How a fan is held where a screw cannot pass through the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlindHole {
    pub kind: &'static str,
    pub diameter: f64,
    pub depth: f64,
}

/// Room for a pan head and the screwdriver around a screw's axis.
pub const HEAD_ROOM: f64 = 4.5;

/// How the screws hold, for a reply's notes; `None` is a plate with through holes.
pub fn blind_note(fan: &Fan, blind: Option<&BlindHole>) -> String {
    match blind {
        None => "The screws go through the plate from the side away from the fan.".to_string(),
        Some(b) if b.kind == "insert" => format!(
            "The screws come through the fan into {} heat-set inserts in the underside.",
            fan.screw()
        ),
        Some(_) => format!(
            "The screws come through the fan and cut their own {} thread in the underside.",
            fan.screw()
        ),
    }
}

/// Material left behind a blind hole.
const FLOOR: f64 = 1.5;

impl BlindHole {
    /// Starting values: insert holes as in the FDM Toolkit plugin, pilot holes for screws that
    /// cut their own thread at about 0.85 × the thread. `diameter` 0 takes the table's.
    pub fn new(fan: &Fan, kind: &str, diameter: f64) -> BlindHole {
        let small = fan.screw() == "M3";
        let (kind, table, depth) = match (kind, small) {
            ("pilot", true) => ("pilot", 2.6, 8.0),
            ("pilot", false) => ("pilot", 3.4, 10.0),
            (_, true) => ("insert", 4.0, 7.0),
            (_, false) => ("insert", 5.6, 9.5),
        };
        BlindHole {
            kind,
            diameter: if diameter > 0.0 { diameter } else { table },
            depth,
        }
    }

    /// The thickness of a plate that holds the blind hole.
    pub fn plate(&self) -> f64 {
        round(self.depth + FLOOR)
    }

    /// Four blind holes into the face at `z`: upwards from a bottom face, else downwards.
    pub fn steps(&self, fan: &Fan, c: [f64; 2], z: f64, upwards: bool) -> Vec<Step> {
        let from = if upwards { z - OVERRUN } else { z - self.depth };
        fan.holes(c)
            .iter()
            .map(|[x, y]| {
                cylinder_step(0, [*x, *y, from], self.diameter, self.depth + OVERRUN, "cut")
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sizes_and_table_agree() {
        assert_eq!(SIZES.len(), FANS.len());
        for (size, fan) in SIZES.iter().zip(FANS) {
            assert_eq!(fan_param(&json!({"fan": size}), "fan", "120").unwrap(), *fan);
        }
        assert!(fan_param(&json!({"fan": "100"}), "fan", "120").is_err());
    }

    #[test]
    fn holes_and_countersinks_clear_the_opening_and_the_edge() {
        for f in FANS {
            let cs = f.countersink_diameter() / 2.0;
            assert!(f.hole_reach() - cs > f.opening() / 2.0, "{}", f.size);
            assert!(f.hole_spacing / 2.0 + cs < f.size / 2.0, "{}", f.size);
            assert!(cs * 2.0 > f.hole_diameter + 1.0, "{}", f.size);
            assert!(f.opening() <= f.size - 4.0);
        }
    }

    #[test]
    fn blind_holes_keep_a_wall_to_the_opening_and_the_edge() {
        for f in FANS {
            for kind in ["insert", "pilot"] {
                let r = BlindHole::new(f, kind, 0.0).diameter / 2.0;
                assert!(f.hole_reach() - r - f.opening() / 2.0 > 1.4, "{} {kind}", f.size);
                assert!(f.size / 2.0 - f.hole_spacing / 2.0 - r > 1.4, "{} {kind}", f.size);
            }
        }
    }
}

//! The free area a dialog shows, from the same numbers the entry's steps use.
//!
//! These are areas, not an air flow or a pressure drop: those need the fan's curve and a loss model.
//! A honeycomb's free area is left out, because SolidCraft decides which cells fit whole.

use std::f64::consts::PI;

use serde_json::{Value, json};

use crate::fans::fan_param;
use crate::{blower_adapter, duct_adapter, filter_frame, grid, guard, louvre, size_adapter, slot_nozzle};

fn disc(diameter: f64) -> f64 {
    PI / 4.0 * diameter * diameter
}

/// The area from the axes to `x` and `y` inside a disc of radius `r` about the origin; negative in
/// the second and fourth quadrant, so that four of them give any rectangle's share of the disc.
fn corner(r: f64, x: f64, y: f64) -> f64 {
    let (a, b) = (x.abs().min(r), y.abs().min(r));
    let under = |u: f64| (u * (r * r - u * u).max(0.0).sqrt() + r * r * (u / r).clamp(-1.0, 1.0).asin()) / 2.0;
    // Up to here the rectangle's top lies inside the disc.
    let flat = (r * r - b * b).max(0.0).sqrt().min(a);
    (b * flat + under(a) - under(flat)) * x.signum() * y.signum()
}

fn rect_in_disc(r: f64, x: [f64; 2], y: [f64; 2]) -> f64 {
    corner(r, x[1], y[1]) - corner(r, x[0], y[1]) - corner(r, x[1], y[0]) + corner(r, x[0], y[0])
}

/// What bars leave free of `-r..r`; `bars` are (from, to), in rising order.
fn between(r: f64, bars: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let from = std::iter::once(-r).chain(bars.iter().map(|b| b[1]));
    let to = bars.iter().map(|b| b[0]).chain(std::iter::once(r));
    from.zip(to).filter(|(a, b)| a < b).map(|(a, b)| [a, b]).collect()
}

/// The free area of a round opening behind upright bars and bars across.
fn behind_bars(opening: f64, upright: &[[f64; 2]], across: &[[f64; 2]]) -> f64 {
    let r = opening / 2.0;
    let rows = between(r, across);
    between(r, upright)
        .iter()
        .flat_map(|x| rows.iter().map(|y| rect_in_disc(r, *x, *y)))
        .sum()
}

fn bars(positions: impl IntoIterator<Item = f64>, width: f64) -> Vec<[f64; 2]> {
    positions.into_iter().map(|at| [at - width / 2.0, at + width / 2.0]).collect()
}

/// `n` bars that split the opening into equal parts.
fn cross(opening: f64, n: usize, width: f64) -> Vec<[f64; 2]> {
    bars((1..=n).map(|i| opening * (i as f64 / (n + 1) as f64 - 0.5)), width)
}

fn grille(g: &guard::Request) -> Option<f64> {
    let (opening, w) = (g.fan.opening(), g.bar_width);
    match g.pattern.as_str() {
        "rings" => {
            // Inside each circle, what the cross in the middle leaves free; then gap by gap.
            let middle = bars([0.0], w);
            let edges: Vec<f64> = std::iter::once(opening)
                .chain(g.ring_circles())
                .map(|d| behind_bars(d, &middle, &middle))
                .collect();
            Some(edges.as_chunks::<2>().0.iter().map(|gap| gap[0] - gap[1]).sum())
        }
        "slots" => Some(behind_bars(
            opening,
            &bars(grid::positions(opening, g.gap, w), w),
            &cross(opening, g.cross_bars, w),
        )),
        _ => None,
    }
}

fn of_opening(area: f64, opening: f64) -> String {
    format!("{area:.0} mm², {:.0} % of the {opening} mm opening", 100.0 * area / disc(opening))
}

fn grille_text(g: &guard::Request) -> String {
    match grille(g) {
        Some(area) => format!("Free area: {}.", of_opening(area, g.fan.opening())),
        None => opening_text("Opening behind the honeycomb", g.fan.opening()),
    }
}

fn opening_text(what: &str, diameter: f64) -> String {
    format!("{what}: {diameter} mm ({:.0} mm²).", disc(diameter))
}

fn ends(names: [&str; 2], areas: [f64; 2]) -> String {
    let [a, b] = areas;
    format!("{}: {a:.0} mm². {}: {b:.0} mm², {:.0} % of it.", names[0], names[1], 100.0 * b / a)
}

/// The field of `entry` that carries the text, and the text. None while the values make no part.
fn section(entry: &str, values: &Value) -> Option<(&'static str, String)> {
    Some(match entry {
        "cutout" => {
            if matches!(values["pattern"].as_str(), None | Some("none")) {
                let opening = fan_param(values, "fan", "120").ok()?.opening();
                ("fan", opening_text("Opening", opening))
            } else {
                // The wall gives the thickness.
                let mut sizes = values.clone();
                sizes["thickness"] = Value::Null;
                ("gap", grille_text(&guard::request(&sizes).ok()?))
            }
        }
        "guard" => ("gap", grille_text(&guard::request(values).ok()?)),
        "filter-frame" => {
            let r = filter_frame::request(values).ok()?;
            let bars = bars(grid::positions(r.opening(), r.gap, r.bar_width), r.bar_width);
            let area = behind_bars(r.opening(), &bars, &bars);
            ("gap", format!("Free area of each grid, without the mat: {}.", of_opening(area, r.opening())))
        }
        "duct-adapter" => {
            let r = duct_adapter::request(values).ok()?;
            ("wall", ends(["Fan opening", "Duct bore"], [disc(r.opening), disc(r.duct_id)]))
        }
        "size-adapter" => {
            let r = size_adapter::request(values).ok()?;
            let areas = [&r.lower, &r.upper].map(|f| disc(f.opening()));
            ("fan_b", ends(["Opening at the larger fan", "At the smaller fan"], areas))
        }
        "louvre-hood" => {
            let r = louvre::request(values).ok()?;
            let opening = r.fan.opening();
            let area = behind_bars(opening, &cross(opening, r.ribs, r.slat), &r.slats_on_the_fan_side());
            ("gap", format!("Free area on the fan side: {}.", of_opening(area, opening)))
        }
        "slot-nozzle" => {
            let n = slot_nozzle::request(values).ok()?.nozzle;
            ("slot_height", ends(["Fan opening", "Slot"], [n.from.1.area(), n.to.1.area()]))
        }
        "blower-adapter" => {
            let r = blower_adapter::request(values).ok()?;
            let areas = [r.nozzle.from.1.area(), r.nozzle.to.1.area()];
            ("wall", ends(["Bore at the blower", "Bore at the other end"], areas))
        }
        _ => return None,
    })
}

/// The dialog patches for `entry` with the fields `values`.
pub fn patches(entry: &str, values: &Value) -> Value {
    match section(entry, values) {
        Some((field, text)) => json!({ field: { "hint": text } }),
        None => json!({}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts small squares instead of integrating.
    fn counted(r: f64, x: [f64; 2], y: [f64; 2]) -> f64 {
        let n = 1500;
        let step = 2.0 * r / f64::from(n);
        let at = |i: i32| -r + (f64::from(i) + 0.5) * step;
        let hits = (0..n).flat_map(|i| (0..n).map(move |j| (at(i), at(j)))).filter(|(u, v)| {
            u * u + v * v <= r * r && *u >= x[0] && *u <= x[1] && *v >= y[0] && *v <= y[1]
        });
        hits.count() as f64 * step * step
    }

    #[test]
    fn a_rectangle_s_share_of_a_disc_is_exact() {
        assert!((rect_in_disc(10.0, [-10.0, 10.0], [-10.0, 10.0]) - disc(20.0)).abs() < 1e-9);
        assert!((rect_in_disc(10.0, [-2.0, 3.0], [1.0, 4.0]) - 15.0).abs() < 1e-9);
        assert!((rect_in_disc(10.0, [0.0, 30.0], [-30.0, 30.0]) - disc(20.0) / 2.0).abs() < 1e-9);
        for (x, y) in [([-9.0, -4.0], [2.0, 9.5]), ([3.0, 9.9], [-5.0, 5.0]), ([8.0, 10.0], [7.0, 10.0])] {
            let (exact, rough) = (rect_in_disc(10.0, x, y), counted(10.0, x, y));
            assert!((exact - rough).abs() < 0.2, "{x:?} {y:?}: {exact} {rough}");
        }
    }

    fn text(entry: &str, values: Value) -> String {
        let p = patches(entry, &values);
        let (_, patch) = p.as_object().unwrap().iter().next().unwrap();
        patch["hint"].as_str().unwrap().to_string()
    }

    #[test]
    fn a_round_opening_and_two_ends_are_named() {
        assert_eq!(text("cutout", json!({})), "Opening: 116 mm (10568 mm²).");
        assert_eq!(
            text("size-adapter", json!({})),
            "Opening at the larger fan: 10568 mm². At the smaller fan: 4536 mm², 43 % of it."
        );
        assert!(text("slot-nozzle", json!({})).contains("Slot: 1197 mm²"));
        assert!(text("guard", json!({"pattern": "honeycomb"})).starts_with("Opening behind the honeycomb: 116 mm"));
    }

    #[test]
    fn the_cutout_s_grille_has_the_guard_s_free_area() {
        for pattern in ["rings", "slots"] {
            let values = json!({"pattern": pattern, "gap": 6.0});
            assert_eq!(text("cutout", values.clone()), text("guard", values));
        }
    }

    #[test]
    fn a_wider_gap_frees_more() {
        for pattern in ["rings", "slots"] {
            let area = |gap: f64| grille(&guard::request(&json!({"pattern": pattern, "gap": gap})).unwrap()).unwrap();
            assert!(area(4.0) < area(8.0) && area(8.0) < area(16.0) && area(16.0) < disc(116.0), "{pattern}");
        }
    }

    #[test]
    fn every_hint_sits_on_a_field_of_its_dialog() {
        let titles = crate::host::TITLES;
        for entry in ["cutout", "guard", "filter-frame", "duct-adapter", "size-adapter", "louvre-hood", "slot-nozzle", "blower-adapter"] {
            let (key, _) = section(entry, &json!({})).expect(entry);
            assert!(titles.iter().any(|(e, k, _)| *e == entry && *k == key), "{entry}.{key}");
        }
    }

    #[test]
    fn values_that_make_no_part_show_nothing() {
        assert_eq!(patches("guard", &json!({"fan": "40", "gap": 20.0})), json!({}));
        assert_eq!(patches("edit-last", &json!({})), json!({}));
    }
}

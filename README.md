# Fan & Airflow for SolidCraft

![Fan & Airflow overview](images/workshop-card.png)

Printable parts for axial fans from 40 to 140 mm in [SolidCraft](https://solidcraft.io/): fan cutouts in walls you already have, guards, louvre hoods, clamped filter frames, slot nozzles, and adapters to round ducts, to blowers and between two fan sizes. Every new part prints without supports at the default settings. Built as exact native geometry in clean-room Rust/WebAssembly.

**Requires SolidCraft 0.70.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open Fan & Airflow on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-fan-airflow
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | Description |
|---|---|
| `fan-airflow.cutout` | Cuts a fan's opening, screw holes and an optional grille into a flat wall of an existing part. |
| `fan-airflow.guard` | Flat fan guard with rings, a honeycomb or slots. |
| `fan-airflow.louvre-hood` | Hood with slanted slats that shield the fan from rain, dirt and view. |
| `fan-airflow.filter-frame` | Tray and lid that clamp a round filter mat in front of the fan. |
| `fan-airflow.duct-adapter` | Fan plate with a cone and a sleeve for a round duct or hose: 100, 125, 150 mm or any diameter from 20 to 200 mm. |
| `fan-airflow.size-adapter` | Joins two fans of different sizes, or spaces two of the same size. |
| `fan-airflow.slot-nozzle` | Fan plate with a transition to a rectangular slot. |
| `fan-airflow.blower-adapter` | Socket for a blower's (radial fan's) rectangular outlet, with a round duct or a slot at the other end. |

The cutout changes the part you pick. Each new part is placed 10 mm to the right of everything already in the design. The reply gives the finished dimensions and the screw size.

### Fan sizes

| Fan | Hole spacing | Screw hole | Screw | Air opening |
|---|---|---|---|---|
| 40 mm | 32 mm | 3.4 mm | M3 | 36 mm |
| 50 mm | 40 mm | 4.3 mm | M4 | 46 mm |
| 60 mm | 50 mm | 4.3 mm | M4 | 56 mm |
| 70 mm | 60 mm | 4.3 mm | M4 | 66 mm |
| 80 mm | 71.5 mm | 4.3 mm | M4 | 76 mm |
| 92 mm | 82.5 mm | 4.3 mm | M4 | 88 mm |
| 120 mm | 105 mm | 4.3 mm | M4 | 116 mm |
| 140 mm | 124.5 mm | 4.3 mm | M4 | 136 mm |

The hole pattern is the one of the fans in [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts). Some fans differ, so measure yours before a long print. The filter frame, thick-walled duct adapters and slot nozzles have a slightly smaller opening.

### Free area in the dialog

New in 0.4.0. While you set up a part, its dialog shows how much of the opening stays free:

| Tool | Shown |
|---|---|
| `guard`, `cutout` | The free area behind rings or slots and its share of the opening. For a honeycomb and a plain cutout, only the opening. |
| `filter-frame` | The free area of each of the two grids, without the mat. |
| `louvre-hood` | The free area on the fan side. |
| `duct-adapter`, `size-adapter`, `slot-nozzle`, `blower-adapter` | The area at both ends and the second as a share of the first. |

The values follow exactly from the part's dimensions. They are areas, not an air flow or a pressure drop, which also depend on your fan.

### Fan cutout

Pick a point on the outside of a flat wall. The tool measures the wall, checks that the opening and the screw holes fit, and cuts them. It refuses a place where they would meet an edge or another hole, and it says when something stands behind the wall next to the cutout.

| Field | Default | Range | What it does |
|---|---|---|---|
| `face` | | | A point on a flat face of a wall up to 25.6 mm thick. |
| `position` | `centre` | `centre`, `point` | Puts the fan in the middle of the face or at the picked point. |
| `offset_x`, `offset_y` | 0 mm | -1000–1000 | Moves the fan to the right and upwards from there, as you look at the face. |
| `rotation` | 0° | -180–180 | Turns the whole cutout. |
| `fan` | 120 mm | see above | Fan size. |
| `screw_holes` | on | | The fan's four screw holes. |
| `countersink` | off | | 90° countersinks on the picked face. Walls too thin for them get plain holes. |
| `pattern` | `none` | `none`, `rings`, `honeycomb`, `slots` | Grille left standing in the opening. It needs a wall with two parallel sides. |
| `gap`, `bar_width`, `cross_bars` | 8 mm, 2 mm, 1 | | The grille, as in the fan guard. |

[FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts) also puts the hole patterns of 40, 60, 80, 92 and 120 mm fans on a face. Use this tool when you want a grille, a 50, 70 or 140 mm fan, or the check of the wall.

### Fan guard

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan` | 120 mm | see above | Fan size. |
| `countersink` | on | | 90° countersinks on the top face. |
| `pattern` | `rings` | `rings`, `honeycomb`, `slots` | Pattern in the air opening. Rings are held by a cross. |
| `gap` | 8 mm | 3–25 | Largest gap. Rings and slots divide the opening evenly, so the gap may come out a little smaller. For the honeycomb it is the width across flats, and large fans need at least about 4 mm because the number of cells is limited. |
| `bar_width` | 2 mm | 1.2–6 | Width of the rings, bars or webs. |
| `cross_bars` | 1 | 0–3 | Slots only: bars across the slots. |
| `thickness` | 3 mm | 1.6–10 | Guard thickness. |

The gap is a dimension, not a safety rating. Check which finger protection your device needs.

### Louvre hood

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan` | 120 mm | see above | Fan size. |
| `mount` | `through` | `through`, `insert`, `pilot` | Screws through the whole hood, or into its fan side (see [insert and pilot holes](#insert-and-pilot-holes)). |
| `countersink` | on | | 90° countersinks on the outside, for `through`. |
| `depth` | 15 mm | 6–60 | Depth of the hood. |
| `gap` | 8 mm | 3–25 | Gap between two slats. |
| `slat` | 1.6 mm | 1.2–5 | Slat thickness. |
| `angle` | 45° | 20–45 | How far the slats lean from the fan's axis. |
| `ribs` | 1 | 0–2 | Ribs across the slats. |

Mount the hood so that the slats slope down towards the outside. The reply says which side that is, and from which depth the slats hide the fan. The hood sheds splashes; it is not a tested weather protection (no IP rating).

### Filter frame

Builds two bodies, `Filter frame tray` and `Filter frame lid`. Cut the mat to the circle the reply names (116.8 mm for a 120 mm fan), put it into the tray, and screw tray and lid to the fan with the same four screws. The closed frame presses the mat to 80 % of its thickness.

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan` | 120 mm | see above | Fan size. |
| `countersink` | on | | 90° countersinks in the lid. |
| `mat_thickness` | 5 mm | 2–25 | Thickness of the filter mat before it is pressed. |
| `gap` | 15 mm | 5–40 | Largest gap of the support grid in tray and lid. |
| `bar_width` | 2 mm | 1.2–6 | Width of the grid's bars. |
| `plate` | 2.4 mm | 1.6–6 | Thickness of the lid and of the tray's floor. |

### Fan to duct adapter

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan` | 120 mm | see above | Fan size. |
| `mount` | `auto` | `auto`, `through`, `insert`, `pilot` | How the fan is screwed on, see below. |
| `hole_diameter` | 0 mm | 0, 2–6.5 | Insert or pilot hole diameter; 0 takes the starting value. |
| `plate` | 4 mm | 2–15 | Plate thickness. Insert and pilot holes make it thicker where they need the depth. |
| `duct` | 100 mm | `100`, `125`, `150`, `custom` | Duct diameter. |
| `duct_diameter` | 80 mm | 20–200 | Custom duct diameter. |
| `duct_fit` | `outer` | `outer`, `inner` | `outer`: the duct slides over the adapter, so give its inside diameter. `inner`: the duct slides into the adapter, so give its outside diameter. |
| `clearance` | 0.4 mm | 0–3 | Play between duct and adapter, on the diameter. |
| `duct_length` | 30 mm | 10–120 | Length of the straight sleeve. |
| `transition_length` | 0 mm | 0, 5–200 | Length of the cone; 0 takes the shortest that prints without supports. |
| `wall` | 2.4 mm | 1.2–5 | Wall thickness of cone and sleeve. |

`auto` lets the screws go through the plate where a screwdriver reaches them past the duct, and otherwise puts heat-set inserts into the plate's underside. For those, and for `pilot`, the screws come through the fan from the other side.

### Fan size adapter

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan_a`, `fan_b` | 120, 80 mm | see above | The two fans, in any order; the larger one goes to the bottom. |
| `mount` | `insert` | `insert`, `pilot` | Holes for heat-set inserts, or pilot holes for screws that cut their own thread. |
| `transition_length` | 0 mm | 0, 5–200 | Length between the two square ends; 0 takes the shortest that prints without supports. |

### Fan to slot nozzle

| Field | Default | Range | What it does |
|---|---|---|---|
| `fan` | 120 mm | see above | Fan size. |
| `mount` | `auto` | `auto`, `through`, `insert`, `pilot` | As in the duct adapter. |
| `plate` | 4 mm | 2–15 | Plate thickness. Insert and pilot holes make it thicker where they need the depth. |
| `slot_width` | 100 mm | 10–300 | Inside width of the slot. |
| `slot_height` | 12 mm | 3–100 | Inside height of the slot. |
| `lip_length` | 10 mm | 2–100 | Straight end at the slot. |
| `transition_length` | 0 mm | 0, 5–200 | Length of the transition; 0 takes the shortest that prints without supports. |
| `wall` | 2.4 mm | 1.2–5 | Wall thickness. |

Axial fans build up little pressure and move much less air through a narrow slot. The reply gives the slot's share of the fan's opening. For narrow slots, a blower is the better choice.

### Blower adapter

Outlet sizes differ between makers, even for blowers of the same size, so there are no presets: **measure the outside of your blower's outlet**. The defaults are only an example.

| Field | Default | Range | What it does |
|---|---|---|---|
| `outlet_width`, `outlet_height` | 20, 15 mm | 5–200 | Outside size of the blower's outlet. |
| `clearance` | 0.4 mm | 0–3 | Play between outlet and socket, on the whole width and height. |
| `socket_depth` | 10 mm | 3–60 | How far the outlet goes in. |
| `end` | `round` | `round`, `slot` | A round duct or a slot. |
| `duct_diameter` | 40 mm | 10–200 | Duct diameter. |
| `duct_fit` | `outer` | `outer`, `inner` | As in the duct adapter. |
| `duct_clearance` | 0.4 mm | 0–3 | Play between duct and adapter, on the diameter. |
| `slot_width`, `slot_height` | 60, 5 mm | 5–300, 2–100 | Inside size of the slot. |
| `end_length` | 15 mm | 2–120 | Straight end. |
| `transition_length` | 0 mm | 0, 5–200 | Length of the transition; 0 takes the shortest that prints without supports. |
| `wall` | 2 mm | 1.2–5 | Wall thickness. |

The adapter has no screw tabs. It holds by friction, tape or glue.

### Insert and pilot holes

| Screw | Insert hole | Pilot hole |
|---|---|---|
| M3 | 4.0 mm, 7 mm deep | 2.6 mm, 8 mm deep |
| M4 | 5.6 mm, 9.5 mm deep | 3.4 mm, 10 mm deep |

These are starting values. Check them against your inserts or screws, and choose screws that end before the bottom of the hole. [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit) can print a test plate for inserts.

## Previews

| Rings | Honeycomb | Slots |
|---|---|---|
| ![Ring fan guard](images/guard-rings.png) | ![Honeycomb fan guard](images/guard-honeycomb.png) | ![Slotted fan guard](images/guard-slots.png) |

| Filter frame | Fan to duct adapter | Fan size adapter |
|---|---|---|
| ![Filter frame tray and lid](images/filter-frame.png) | ![120 mm fan to 100 mm duct](images/duct-adapter.png) | ![120 to 80 mm fan adapter](images/size-adapter.png) |

| Fan cutout | Louvre hood |
|---|---|
| ![120 mm fan cutout with rings in a case wall](images/cutout.png) | ![120 mm louvre hood](images/louvre-hood.png) |

| Fan to slot nozzle | Blower adapter |
|---|---|
| ![120 mm fan to a 100 x 12 mm slot](images/slot-nozzle.png) | ![Blower adapter with a slot](images/blower-adapter.png) |

## Works well with

- **[Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter)**: elbows, Y-splitters, reducers and blast gates to continue the duct, and rectangle-to-round adapters for larger ducts.
- **[Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts)**: true-size fans to design around.
- **[Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures)**: electronics boxes to put a fan cutout into.

## Feedback

Found a bug or missing a fan size? Leave a comment on the plugin's SolidCraft Workshop page or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-fan-airflow/issues).

## Build & Test

```sh
./build.sh
```

Needs Rust with `wasm32-unknown-unknown`, `wasm-tools` and `solidcraft-cli` (on `PATH` or in `$SOLIDCRAFT_CLI`).

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Fan & Airflow is free and open-source (`MIT OR Apache-2.0`). If it saves you time, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).

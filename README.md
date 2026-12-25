# Fan & Airflow for SolidCraft

![Fan & Airflow overview](images/workshop-card.png)

Printable parts for axial fans from 40 to 140 mm in [SolidCraft](https://solidcraft.io/): fan guards, clamped filter frames, adapters from a fan to a round duct, and adapters between two fan sizes. Every part has the fan's screw pattern and prints without supports at the default settings. Built as exact native geometry in clean-room Rust/WebAssembly.

**Requires SolidCraft 0.68.0 or newer.** If the install fails, update SolidCraft first.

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
| `fan-airflow.guard` | Flat fan guard with rings, a honeycomb or slots. |
| `fan-airflow.filter-frame` | Tray and lid that clamp a round filter mat in front of the fan. |
| `fan-airflow.duct-adapter` | Fan plate with a cone and a sleeve for a round duct or hose: 100, 125, 150 mm or any diameter from 20 to 200 mm. |
| `fan-airflow.size-adapter` | Joins two fans of different sizes, or spaces two of the same size. |

Each new part is placed 10 mm to the right of everything already in the design. The reply gives the finished dimensions and the screw size.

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

The hole pattern is the one of the fans in [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts). Some fans differ, so measure yours before a long print. The filter frame and thick-walled duct adapters have a slightly smaller opening.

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

## Works well with

- **[Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter)**: elbows, Y-splitters, reducers and blast gates to continue the duct.
- **[Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts)**: true-size fans to design around.
- **[Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures)**: electronics boxes that a fan can cool.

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

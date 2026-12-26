#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs fan-airflow.zip (without tests).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/fan_airflow.wasm -o fan-airflow/fan-airflow.wasm
"$CLI" plugin check fan-airflow
"$CLI" plugin test fan-airflow --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs fan-airflow
rm -f fan-airflow.zip
(cd fan-airflow && zip -rq ../fan-airflow.zip plugin.json fan-airflow.wasm icons)
echo "done: fan-airflow.zip"

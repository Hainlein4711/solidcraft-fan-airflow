#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod blower_adapter;
mod common;
mod cutout;
mod duct_adapter;
mod fans;
mod filter_frame;
mod flow;
mod grid;
mod guard;
mod host;
mod louvre;
mod nozzle;
mod size_adapter;
mod slot_nozzle;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use craft::plugin::{forms, storage};
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::dialog_provider;
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::{
        blower_adapter, cutout, duct_adapter, filter_frame, flow, guard, host, louvre, size_adapter, slot_nozzle,
    };

    /// The host's commands, with a free name for every new named body.
    mod commands {
        use std::cell::RefCell;

        use super::craft::plugin::commands;
        use super::{PluginError, Value, json};
        use crate::host;

        thread_local! {
            /// This run's last `inspect.measure` reply: the names the design has.
            static MEASURED: RefCell<Option<String>> = const { RefCell::new(None) };
        }

        /// Forgets the last run's design.
        pub fn start() {
            MEASURED.set(None);
        }

        pub fn run(command: &str, args: &str) -> Result<String, PluginError> {
            if command == "inspect.measure" {
                let reply = commands::run(command, args)?;
                MEASURED.set(Some(reply.clone()));
                return Ok(reply);
            }
            if !args.contains("\"body_name\"") {
                return commands::run(command, args);
            }
            let mut call: Value = super::parse(args)?;
            if MEASURED.with_borrow(Option::is_none) {
                run("inspect.measure", "{}")?;
            }
            if let Some(wanted) = call["body_name"].as_str() {
                let name = MEASURED.with_borrow(|reply| {
                    host::free_name(wanted, reply.as_deref().unwrap_or_default())
                });
                call["body_name"] = json!(name);
            }
            commands::run(command, &call.to_string())
        }
    }

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            let result = match entry.as_str() {
                "cutout" => run_cutout(&params),
                "guard" => run_guard(&params),
                "filter-frame" => run_filter_frame(&params),
                "duct-adapter" => run_duct_adapter(&params),
                "size-adapter" => run_size_adapter(&params),
                "louvre-hood" => run_louvre(&params),
                "slot-nozzle" => run_slot_nozzle(&params),
                "blower-adapter" => run_blower_adapter(&params),
                "edit-last" => run_edit_last(),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            // A cutout changes a part the user is looking at, so the view stays.
            if result.is_ok() && entry != "edit-last" {
                if entry != "cutout" {
                    let _ = commands::run("view.fit", "{}");
                }
                if !is_preview() {
                    let saved = json!({ "entry": entry, "params": params });
                    let _ = storage::put_blob(
                        "last_run.json",
                        saved.to_string().as_bytes(),
                        false,
                        false,
                    );
                }
            }
            result.map_err(|e| name_field(&entry, e))
        }
    }

    impl dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            Ok(flow::patches(&entry, &parse(&values)?).to_string())
        }
    }

    fn is_preview() -> bool {
        commands::run("plugin.preview", "{}")
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("preview")?.as_bool())
            .unwrap_or(false)
    }

    fn run_edit_last() -> Result<String, PluginError> {
        let Ok(bytes) = storage::get_blob(None, "last_run.json", 0, 1_048_576) else {
            return Err(invalid(
                "edit-last",
                "no previous Fan & Airflow part found in this design yet: create a part first",
            ));
        };
        if bytes.is_empty() {
            return Err(invalid(
                "edit-last",
                "no previous Fan & Airflow part found in this design yet: create a part first",
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| invalid("edit-last", format!("invalid stored UTF-8: {e}")))?;
        let saved: Value = serde_json::from_str(&text)
            .map_err(|e| invalid("edit-last", format!("invalid stored JSON: {e}")))?;
        let entry = saved
            .get("entry")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("edit-last", "stored run has no entry name"))?;
        let params = saved.get("params").cloned().unwrap_or_else(|| json!({}));
        match forms::open(entry, &params.to_string()) {
            Ok(()) => Ok(json!({"opened": true, "entry": entry, "params": params}).to_string()),
            Err(_) => Ok(json!({
                "opened": false,
                "entry": entry,
                "params": params,
                "note": "Run Edit Last Part interactively in SolidCraft to reopen the pre-filled dialog."
            })
            .to_string()),
        }
    }

    /// The X position where a new part starts: to the right of everything in the design.
    fn origin() -> Result<f64, PluginError> {
        Ok(common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?))
    }

    fn run_cutout(params: &Value) -> Result<String, PluginError> {
        let ask = |command: &str, args: &Value| parse(&commands::run(command, &args.to_string())?);
        let r = cutout::request(params).map_err(from_plan)?;
        let faces = ask("model.faces", &json!({"body": r.body}))?;
        let place = cutout::place(&r, &faces).map_err(from_plan)?;
        let probed = ask("inspect.classify_points", &cutout::probe(&r, &place))?;
        let wall = cutout::wall(&probed, &place, &faces).map_err(from_plan)?;
        let around = ask("inspect.classify_points", &cutout::surroundings(&r, &place, &wall))?;
        let behind = cutout::check_surroundings(&r, &around).map_err(from_plan)?;
        let steps = cutout::steps(&r, &place, &wall).map_err(from_plan)?;
        run_steps(&steps, &[&r.body])?;
        Ok(cutout::reply(&r, &place, &wall, behind).to_string())
    }

    fn run_guard(params: &Value) -> Result<String, PluginError> {
        let r = guard::request(params).map_err(from_plan)?;
        let names = run_steps(&guard::steps(&r, origin()?), &[guard::BODY])?;
        Ok(guard::reply(&r, &names[0]).to_string())
    }

    fn run_filter_frame(params: &Value) -> Result<String, PluginError> {
        let r = filter_frame::request(params).map_err(from_plan)?;
        let names = run_steps(
            &filter_frame::steps(&r, origin()?),
            &[filter_frame::TRAY, filter_frame::LID],
        )?;
        Ok(filter_frame::reply(&r, &names).to_string())
    }

    fn run_duct_adapter(params: &Value) -> Result<String, PluginError> {
        let r = duct_adapter::request(params).map_err(from_plan)?;
        let names = run_steps(&duct_adapter::steps(&r, origin()?), &[duct_adapter::BODY])?;
        Ok(duct_adapter::reply(&r, &names[0]).to_string())
    }

    fn run_size_adapter(params: &Value) -> Result<String, PluginError> {
        let r = size_adapter::request(params).map_err(from_plan)?;
        let names = run_steps(&size_adapter::steps(&r, origin()?), &[size_adapter::BODY])?;
        Ok(size_adapter::reply(&r, &names[0]).to_string())
    }

    fn run_louvre(params: &Value) -> Result<String, PluginError> {
        let r = louvre::request(params).map_err(from_plan)?;
        let names = run_steps(&louvre::steps(&r, origin()?), &[louvre::BODY])?;
        Ok(louvre::reply(&r, &names[0]).to_string())
    }

    fn run_slot_nozzle(params: &Value) -> Result<String, PluginError> {
        let r = slot_nozzle::request(params).map_err(from_plan)?;
        let names = run_steps(&slot_nozzle::steps(&r, origin()?), &[slot_nozzle::BODY])?;
        Ok(slot_nozzle::reply(&r, &names[0]).to_string())
    }

    fn run_blower_adapter(params: &Value) -> Result<String, PluginError> {
        let r = blower_adapter::request(params).map_err(from_plan)?;
        let names = run_steps(&blower_adapter::steps(&r, origin()?), &[blower_adapter::BODY])?;
        Ok(blower_adapter::reply(&r, &names[0]).to_string())
    }

    fn run_steps(steps: &[Step], fallbacks: &[&str]) -> Result<Vec<String>, PluginError> {
        let mut names: Vec<String> = fallbacks.iter().map(|s| (*s).to_string()).collect();
        let mut sketches: Vec<Value> = Vec::new();
        for step in steps {
            let mut call = step.params.clone();
            common::resolve_sketch_refs(&mut call, &sketches).map_err(from_plan)?;
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.command == common::SKETCH_CREATE {
                let id = common::sketch_id(&parse(&reply)?)
                    .ok_or_else(|| invalid("reply", "sketch.create gave no sketch id"))?;
                sketches.push(id);
            }
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")?
                    .get(0)?
                    .as_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| invalid("reply", e.to_string()))
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    /// The error with its field's dialog title in the text.
    fn name_field(entry: &str, error: PluginError) -> PluginError {
        match error {
            PluginError::InvalidInput(FieldFailure { field, reason }) => {
                let reason = host::explain(entry, &field, &reason);
                PluginError::InvalidInput(FieldFailure { field, reason })
            }
            other => other,
        }
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}

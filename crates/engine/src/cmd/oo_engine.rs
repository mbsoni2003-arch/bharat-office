//! Commands controlling the optional ONLYOFFICE `x2t` document processing engine.

use serde_json::{Value, json};

use crate::io::oo::{self, ProcessingEngine};
use crate::{CmdError, CmdResult, CommandSpec, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("tools.processingEngine", "Document Processing Engine", "File › Options › General", set_engine)
            .params("{mode?: auto|native|onlyoffice}"),
        CommandSpec::new("tools.processingEngineStatus", "Processing Engine Status", "File › Options › General", status_cmd),
    ]
}

fn status_json() -> Value {
    let st = oo::status();
    json!({
        "mode": st.mode.code(),
        "label": st.mode.label(),
        "compiledIn": st.compiled_in,
        "available": st.available,
        "binaryPath": st.binary_path.map(|p| p.to_string_lossy().to_string()),
        "lastLoadedBy": st.last_loaded_by.label(),
    })
}

fn set_engine(_s: &mut Session, params: &Value) -> CmdResult {
    let next = match params.get("mode").and_then(Value::as_str) {
        Some(code) => ProcessingEngine::from_code(code)
            .ok_or_else(|| CmdError::Params(format!("unknown processing engine `{code}` (expected auto, native, or onlyoffice)")))?,
        None => oo::mode().next(),
    };
    oo::set_mode(next);
    Ok(status_json())
}

fn status_cmd(_s: &mut Session, _params: &Value) -> CmdResult {
    Ok(status_json())
}

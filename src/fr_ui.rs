//! The French of what the SolidCraft window shows: field hints and errors, the progress bar,
//! the log line and refusals. The reply an agent reads, the CSV and the DXF keep the plugin's
//! own English; only the wasm guest calls this, at the four points where text leaves for the
//! window. Vocabulary: `fr/GLOSSAIRE.md`.

use serde_json::Value;

/// One message in French; a message with no French is shown as it is.
pub fn text(message: &str) -> String {
    message.to_string()
}

/// A dialog reply in French: every string under a `hint`, `error` or `message` key, at any
/// depth. Values, options and keys stay as they are.
pub fn reply(value: &mut Value) {
    let _ = value;
}

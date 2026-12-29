//! SA-010 spike: minimal JSON envelope over `sanad_core::history::CommandHistory`.
//! Not a versioned contract yet; proves the core compiles and runs as WASM.

use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct Envelope {
    ok: bool,
    error: Option<String>,
    state: serde_json::Value,
    can_undo: bool,
    can_redo: bool,
}

#[wasm_bindgen]
pub struct SanadSession {
    history: CommandHistory,
}

#[wasm_bindgen]
impl SanadSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> SanadSession {
        SanadSession {
            history: CommandHistory::new(),
        }
    }

    /// Execute one JSON-encoded `Command`; returns the JSON envelope.
    pub fn execute(&mut self, command_json: &str) -> String {
        match serde_json::from_str::<Command>(command_json) {
            Ok(command) => match self.history.execute(&command) {
                ValidationResult::Ok => self.envelope(true, None),
                ValidationResult::Invalid(message) => self.envelope(false, Some(message)),
            },
            Err(e) => self.envelope(false, Some(format!("invalid command JSON: {e}"))),
        }
    }

    pub fn undo(&mut self) -> String {
        let changed = self.history.undo();
        self.envelope(changed, None)
    }

    pub fn redo(&mut self) -> String {
        let changed = self.history.redo();
        self.envelope(changed, None)
    }

    pub fn state(&self) -> String {
        self.envelope(true, None)
    }
}

impl SanadSession {
    fn envelope(&self, ok: bool, error: Option<String>) -> String {
        let envelope = Envelope {
            ok,
            error,
            state: serde_json::to_value(self.history.project()).unwrap_or(serde_json::Value::Null),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
        };
        serde_json::to_string(&envelope)
            .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"serialization failed\"}".into())
    }
}

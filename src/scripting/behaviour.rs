//! A behaviour script the game asks during play. One that fails is dropped, its error given once,
//! and it is not asked again (`AGENTS.md` rules 28 and 35).

use super::{Script, ScriptError};

/// A behaviour script, or the error of one that did not load until it was given.
pub struct Behaviour(Option<Result<Script, ScriptError>>);

impl Behaviour {
    /// Loads `source` as the script `name`.
    pub fn load(name: &str, source: &str) -> Self {
        Self::of(Script::load(name, source))
    }

    /// The script `loaded`, which needed something of its own to load.
    pub(super) fn of(loaded: Result<Script, ScriptError>) -> Self {
        Self(Some(loaded))
    }

    /// Whether the script failed, so that it is not asked any more.
    pub fn is_off(&self) -> bool {
        self.0.is_none()
    }

    /// What `question` gets from the script; `None` once the script failed. The error of the
    /// script, or of `question`, is given once.
    pub fn ask<R>(
        &mut self,
        question: impl FnOnce(&Script) -> Result<R, ScriptError>,
    ) -> Result<Option<R>, ScriptError> {
        let Some(loaded) = self.0.take() else {
            return Ok(None);
        };
        let script = loaded?;
        let answer = question(&script)?;
        self.0 = Some(Ok(script));
        Ok(Some(answer))
    }
}

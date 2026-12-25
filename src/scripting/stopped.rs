//! What the player is told of a script that was stopped
//! (`specification/MENUS.md`, Messages).

use bevy::prelude::*;

use super::{ScriptError, Stop};
use crate::messages::MessageLog;

/// The folder of mods, inside the data folder.
pub const MODS_FOLDER: &str = "mods";

/// Who a script of the name `script` belongs to, as the player reads it: a mod, named by its
/// file, or the base game.
fn owner(script: &str) -> String {
    match script
        .strip_prefix(MODS_FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
    {
        Some(file) => format!("The mod \"{}\"", file.strip_suffix(".lua").unwrap_or(file)),
        None if script == MODS_FOLDER => "The mods folder".to_owned(),
        None => "The base game".to_owned(),
    }
}

/// The longest part of an error's own text that a message shows, in characters.
const MOST_DETAIL: usize = 120;

/// The message the player reads about the script error `error`: whose script it was, what
/// happened to it, and that the rest of the game keeps running.
pub fn stopped_message(error: &ScriptError) -> String {
    let who = owner(&error.script);
    let what = match error.stop {
        Stop::OutOfMemory => "a script was stopped because the scripts ran out of script memory. \
             The script memory setting (Settings, Mods) can raise the limit."
            .to_owned(),
        Stop::OutOfTime => "a script was stopped because it ran too long.".to_owned(),
        Stop::Error => {
            let detail: String = error
                .message
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(MOST_DETAIL)
                .collect();
            format!("a script was stopped by an error and left out ({detail}).")
        }
    };
    format!("{who}: {what} The rest of the game keeps running.")
}

/// The answer of a script the game asks during play, if it gave one. Its error is logged and told
/// to the player.
pub fn answer<R>(
    answer: Result<Option<R>, ScriptError>,
    messages: &mut Option<ResMut<MessageLog>>,
) -> Option<R> {
    match answer {
        Ok(answer) => answer,
        Err(error) => {
            error!("{error}");
            if let Some(messages) = messages {
                messages.post(stopped_message(&error));
            }
            None
        }
    }
}

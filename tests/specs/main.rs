//! The checks that compare the game's data with the game spec, and those that
//! run the game's rules from outside the library. They sit in one test program,
//! because each test program links the whole engine, which costs minutes of
//! build time and gigabytes of memory (see TESTING.md).

mod block_materials;
mod block_textures;
mod breaking_times;
mod content_of_each_world;
mod dedicated_server;
mod mod_creatures;
mod packs_of_the_server;
mod rules_without_a_window;
mod two_players;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Held by a test that puts mods into the game's content: a program plays one
/// world at a time, so its tests share that content, and one must not take the
/// mods of another away. The mods of such a test only add kinds of their own,
/// which no other test looks at.
fn content_to_itself() -> MutexGuard<'static, ()> {
    static CONTENT: Mutex<()> = Mutex::new(());
    CONTENT.lock().unwrap_or_else(PoisonError::into_inner)
}

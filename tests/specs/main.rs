//! The checks that compare the game's data with the game spec, and those that
//! run the game's rules from outside the library. They sit in one test program,
//! because each test program links the whole engine, which costs minutes of
//! build time and gigabytes of memory (see TESTING.md).

mod block_materials;
mod block_textures;
mod breaking_times;
mod mod_creatures;
mod rules_without_a_window;
mod two_players;

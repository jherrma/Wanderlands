//! Wanderlands game library: every area of the game. The binary only starts
//! it (`main.rs`); the list of areas is all this file holds.

pub mod app;
pub mod app_state;
pub mod assets;
pub mod blocks;
pub mod combat;
pub mod controls;
pub mod crafting;
pub mod creatures;
pub mod day_night;
#[cfg(debug_assertions)]
pub mod debug_worldgen;
pub mod difficulty;
pub mod faces;
pub mod falling;
pub mod fire;
pub mod fluids;
pub mod food;
pub mod frame_rate;
pub mod glass;
pub mod hud;
pub mod ids;
pub mod inventory;
pub mod items;
pub mod light;
pub mod menu;
pub mod messages;
pub mod modes;
pub mod mods;
pub mod multiplayer;
pub mod player;
pub mod protocol;
pub mod render;
pub mod rules;
pub mod save;
pub mod scripting;
pub mod server;
pub mod settings;
pub mod sound;
pub mod storage;
pub mod text;
pub mod theme;
pub mod tick;
pub mod world;
pub mod worldgen;

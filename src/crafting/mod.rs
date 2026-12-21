//! Crafting.

pub mod grid;
pub mod overlap;
pub mod recipes;
#[cfg(not(target_arch = "wasm32"))]
pub mod scripted;

//! Game modes.

/// Whether breaking takes time or happens at once (`specification/GAME-MODES.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
}

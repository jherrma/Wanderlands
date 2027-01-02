//! Why a player cannot do what they want to do in the world. The rules check this for
//! every player alike, wherever their game runs.

/// Why something was not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    /// Not in what they do now, such as with a screen open.
    NotNow,
    /// It is too far away, or something is in between.
    Reach,
    /// It is no longer there.
    Gone,
    /// There is no item to do it with.
    NoItem,
    /// Not in their game mode.
    Mode,
}

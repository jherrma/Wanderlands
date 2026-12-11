//! Difficulty levels (`specification/DIFFICULTY.md`).

/// The four difficulty levels, from easiest to hardest. Each world has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    /// Every level, from easiest to hardest.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Peaceful,
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
    ];
}

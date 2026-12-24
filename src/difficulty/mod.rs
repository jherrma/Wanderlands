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

    /// The one of `values`, one for each level from easiest to hardest, for this level.
    pub fn of<T>(self, values: [T; 4]) -> T {
        let [peaceful, easy, medium, hard] = values;
        match self {
            Difficulty::Peaceful => peaceful,
            Difficulty::Easy => easy,
            Difficulty::Medium => medium,
            Difficulty::Hard => hard,
        }
    }
}

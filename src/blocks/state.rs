//! The states of one block: the variants of its kind, such as a log's tree
//! type and orientation, a stair's facing or a crop's growth stage
//! (`game-mechanics/BLOCKS.md`, Ids; Blocks: ids and states).
//!
//! A block's states are a set of named values. Each state has one name and
//! one value, both written with the characters of an id part (`game-mechanics/BLOCKS.md`,
//! Ids). The states
//! of a block are kept by name, so two blocks with the same states are equal
//! whatever order the states were set in. The set is checked only for its
//! form, never against the kind's own states: a block of a kind that is not
//! present keeps every state it had (`specification/WORLD.md`, Saves).

use std::fmt;
use std::sync::Arc;

/// The name of the tree-type state (`game-mechanics/BLOCKS.md`, Blocks: ids
/// and states).
pub const TREE_TYPE: &str = "tree_type";
/// The name of a log's orientation state.
pub const ORIENTATION: &str = "orientation";
/// The name of a log's grown state: whether it grew as part of a tree. A log
/// without it, as one the player placed or one of an older save, did not.
pub const GROWN: &str = "grown";
/// The name of the facing state of stairs, the furnace, the chest and the
/// wooden door, of the way a bed lies and of the side a torch is set on.
pub const FACING: &str = "facing";
/// The name of the furnace's lit state: whether it burns.
pub const LIT: &str = "lit";
/// The value of a state that holds, such as a furnace that is lit
/// (`game-mechanics/BLOCKS.md`, Blocks: ids and states: lit is yes or no).
pub const YES: &str = "yes";
/// The value of a state that does not hold.
pub const NO: &str = "no";
/// The name of a crop's growth-stage state.
pub const GROWTH_STAGE: &str = "growth_stage";
/// The name of the wet state of tilled dirt.
pub const WET: &str = "wet";
/// The name of the open state of a fence gate and a wooden door.
pub const OPEN: &str = "open";
/// The name of the half state of a wooden door, its lower or upper block, and
/// of a bed, its near or far square.
pub const HALF: &str = "half";
/// The name of the hinge state of a wooden door: left or right.
pub const HINGE: &str = "hinge";
/// The name of the joined state of a chest: which half of a large chest it is.
pub const JOINED: &str = "joined";
/// The name of the layers state of snow.
pub const LAYERS: &str = "layers";
/// The state that says how old a fire is, `0` to `15`.
pub const AGE: &str = "age";

/// The longest name or value of a state, in characters.
pub const MAX_PART_LEN: usize = 64;
/// The most states one block can have.
pub const MAX_STATES: usize = 32;

/// The states of a block that has none.
pub static NO_STATES: BlockStates = BlockStates::new();

/// Whether `part` can be the name or the value of a state.
pub fn is_valid_state_part(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= MAX_PART_LEN
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Why a state could not be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    /// The name breaks the rules of a state's name.
    InvalidName(String),
    /// The value breaks the rules of a state's value.
    InvalidValue(String),
    /// The block already has the most states it can have.
    TooMany,
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::InvalidName(name) => write!(f, "{name:?} is not a valid state name"),
            StateError::InvalidValue(value) => write!(f, "{value:?} is not a valid state value"),
            StateError::TooMany => write!(f, "a block has at most {MAX_STATES} states"),
        }
    }
}

/// The states of one block, kept in the order of their names. Copies share them
/// until one is changed, so many blocks alike cost little.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockStates(Option<Arc<Vec<(String, String)>>>);

impl BlockStates {
    /// No states.
    pub const fn new() -> Self {
        BlockStates(None)
    }

    fn states(&self) -> &[(String, String)] {
        self.0.as_deref().map_or(&[], Vec::as_slice)
    }

    /// Whether the two are the same in memory.
    #[cfg(test)]
    pub(crate) fn shares_with(&self, other: &Self) -> bool {
        std::ptr::eq(self.states(), other.states())
    }

    /// These states with the state `name` set to `value`.
    pub fn with(mut self, name: &str, value: &str) -> Result<Self, StateError> {
        self.set(name, value)?;
        Ok(self)
    }

    /// Sets the state `name` to `value`, replacing its value if it is set.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), StateError> {
        if !is_valid_state_part(name) {
            return Err(StateError::InvalidName(name.to_owned()));
        }
        if !is_valid_state_part(value) {
            return Err(StateError::InvalidValue(value.to_owned()));
        }
        let states = self.states();
        let at = states.binary_search_by(|(known, _)| known.as_str().cmp(name));
        if at.is_err() && states.len() >= MAX_STATES {
            return Err(StateError::TooMany);
        }
        let states = Arc::make_mut(self.0.get_or_insert_default());
        match at {
            Ok(at) => states[at].1 = value.to_owned(),
            Err(at) => states.insert(at, (name.to_owned(), value.to_owned())),
        }
        Ok(())
    }

    /// The value of the state `name`, if it is set.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.states()
            .binary_search_by(|(known, _)| known.as_str().cmp(name))
            .ok()
            .and_then(|at| self.states().get(at))
            .map(|(_, value)| value.as_str())
    }

    /// Whether no state is set.
    pub fn is_empty(&self) -> bool {
        self.states().is_empty()
    }

    /// How many states are set.
    pub fn len(&self) -> usize {
        self.states().len()
    }

    /// Every state as name and value, in the order of the names.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.states()
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}

/// The tree-type state `tree`, for tests.
#[cfg(test)]
#[expect(
    clippy::panic,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]
pub(crate) fn tree_states(tree: &str) -> BlockStates {
    match BlockStates::new().with(TREE_TYPE, tree) {
        Ok(states) => states,
        Err(error) => panic!("{tree} is not a valid tree type: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // game-mechanics/BLOCKS.md, Ids: a log's tree type and its orientation
    // are states of one kind; each is read back by its name.
    #[test]
    fn a_state_that_is_set_is_read_back() {
        let states = BlockStates::new()
            .with(TREE_TYPE, "birch")
            .and_then(|s| s.with(ORIENTATION, "x"));
        let states = states.unwrap_or_default();
        assert_eq!(states.get(TREE_TYPE), Some("birch"));
        assert_eq!(states.get(ORIENTATION), Some("x"));
        assert_eq!(states.get(FACING), None, "a state never set has no value");
        assert_eq!(states.len(), 2);
    }

    // Two blocks with the same states are the same, whatever order the
    // states were set in.
    #[test]
    fn the_order_states_are_set_in_does_not_matter() {
        let one = BlockStates::new()
            .with(FACING, "north")
            .and_then(|s| s.with(TREE_TYPE, "pine"));
        let other = BlockStates::new()
            .with(TREE_TYPE, "pine")
            .and_then(|s| s.with(FACING, "north"));
        assert!(one.is_ok());
        assert_eq!(one, other);
    }

    // A name or value outside the id characters (game-mechanics/BLOCKS.md,
    // Ids) is refused, and the states are left as they were.
    #[test]
    fn a_broken_name_or_value_is_refused() {
        let mut states = BlockStates::new();
        for bad in ["", "Tree", "tree type", "tree-type", "trée"] {
            assert_eq!(
                states.set(bad, "oak"),
                Err(StateError::InvalidName(bad.to_owned()))
            );
            assert_eq!(
                states.set(TREE_TYPE, bad),
                Err(StateError::InvalidValue(bad.to_owned()))
            );
        }
        let long = "a".repeat(MAX_PART_LEN + 1);
        assert!(states.set(&long, "oak").is_err(), "a name that is too long");
        assert!(states.is_empty(), "nothing was set");
    }

    // A block cannot be given more states than it can keep.
    #[test]
    fn a_block_has_at_most_the_most_states() {
        let mut states = BlockStates::new();
        for i in 0..MAX_STATES {
            assert_eq!(states.set(&format!("s{i}"), "1"), Ok(()));
        }
        assert_eq!(states.set("one_more", "1"), Err(StateError::TooMany));
        assert_eq!(states.set("s0", "2"), Ok(()), "a set state still changes");
    }

    // Differential check against a plain list where the last value of a name
    // wins.
    #[test]
    fn states_agree_with_a_plain_list_of_what_was_set() {
        let names = ["a", "b", "c", "tree_type", "facing"];
        let values = ["1", "2", "oak", "north"];
        let mut seed = 0x1234_5678_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize
        };
        let mut states = BlockStates::new();
        let mut list: Vec<(&str, &str)> = Vec::new();
        for _ in 0..500 {
            let name = names[next() % names.len()];
            let value = values[next() % values.len()];
            assert_eq!(states.set(name, value), Ok(()));
            list.push((name, value));
            for name in names {
                let expected = list.iter().rev().find(|(n, _)| *n == name).map(|s| s.1);
                assert_eq!(states.get(name), expected, "{name}");
            }
        }
        let read: Vec<&str> = states.iter().map(|(name, _)| name).collect();
        let mut sorted = read.clone();
        sorted.sort_unstable();
        assert_eq!(read, sorted, "kept in the order of the names");
    }
}

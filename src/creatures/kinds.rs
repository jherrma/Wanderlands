//! The creature kinds the game knows. For now there is one: the placeholder
//! creature, a plain box that stands still, which stands in for the real
//! creatures (`specification/MOBS.md`) until they have bodies, models and
//! behaviour of their own.

/// One creature kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreatureKind {
    /// The full id, `namespace:creature:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The width of its box, the same in both directions across the ground,
    /// in blocks.
    pub width: f32,
    /// The height of its box, in blocks.
    pub height: f32,
    /// Its health when it appears, in points.
    pub health: f32,
    /// The logical name of its texture, for the asset lookup.
    pub texture: &'static str,
}

/// The placeholder creature: a box of one block, the size of a block so it
/// reads as a stand-in. Its size and health are placeholders that no spec
/// sets (`game-mechanics/CREATURES.md` has no placeholder creature); its
/// health is small, so a few hits remove it.
pub const PLACEHOLDER_CUBE: CreatureKind = CreatureKind {
    id: "wanderlands:creature:placeholder_cube",
    width: 1.0,
    height: 1.0,
    health: 3.0,
    texture: "wanderlands:creature/placeholder_cube",
};

/// Every creature kind of the base game.
pub const KINDS: &[CreatureKind] = &[PLACEHOLDER_CUBE];

/// The creature kind with this full id, if the game knows it.
pub fn kind(id: &str) -> Option<&'static CreatureKind> {
    KINDS.iter().find(|kind| kind.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{IdKind, is_id_of};

    // game-mechanics/BLOCKS.md, Ids: a creature kind's id is of the kind `creature`.
    #[test]
    fn every_creature_kind_has_an_id_of_the_kind_creature() {
        for kind in KINDS {
            assert!(
                is_id_of(kind.id, IdKind::Creature),
                "{} is a creature id",
                kind.id
            );
        }
    }
}

//! Summoning a creature: the command that puts one creature into the world
//! at a place (`AGENTS.md` rule 30). It is a message that any code, test or
//! automation sends; nothing in the interface sends it yet, as the game has
//! no admin commands (`specification/GAME-MODES.md`), and so no game rule
//! that allows them either (`specification/MULTIPLAYER.md`, Server authority).
//! Whatever will let a player send it has to check that rule first.

use std::fmt;

use bevy::prelude::*;

use super::appearing::difficulty_of;
use super::body::has_room;
use super::ground::CreatureWorld;
use super::kinds::{Nature, kind};
use super::{CreatureBundle, creature};
use crate::difficulty::Difficulty;
use crate::save::OpenWorld;

/// The command: puts a creature into the world.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct SummonCreature {
    /// The full id of its kind.
    pub kind: String,
    /// Whether it is young; refused for a kind with no young.
    pub young: bool,
    /// Where it stands.
    pub feet: Vec3,
    /// Which way it faces, in radians, as the player's yaw.
    pub yaw: f32,
}

/// Why no creature was summoned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonError {
    UnknownKind,
    /// The kind has no young.
    NoYoung,
    /// The place or the direction is no number, or the place is not loaded.
    NoPlace,
    /// A hostile creature on peaceful, where there is none.
    Peaceful,
    /// Blocks take up the room it needs.
    NoRoom,
}

impl fmt::Display for SummonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SummonError::UnknownKind => "no such creature kind",
            SummonError::NoYoung => "this kind has no young",
            SummonError::NoPlace => "the place is not in the loaded world",
            SummonError::Peaceful => "there are no hostile creatures on peaceful",
            SummonError::NoRoom => "there is no room for it",
        })
    }
}

/// The creature the command `wanted` puts into `world` on `difficulty`.
pub fn summoned(
    wanted: &SummonCreature,
    world: &impl CreatureWorld,
    difficulty: Difficulty,
) -> Result<CreatureBundle, SummonError> {
    let kind = kind(&wanted.kind).ok_or(SummonError::UnknownKind)?;
    if wanted.young && kind.young.is_none() {
        return Err(SummonError::NoYoung);
    }
    if kind.nature == Nature::Hostile && difficulty == Difficulty::Peaceful {
        return Err(SummonError::Peaceful);
    }
    let there = wanted.feet.is_finite() && wanted.yaw.is_finite();
    if !there || !world.is_loaded(wanted.feet.floor().as_ivec3()) {
        return Err(SummonError::NoPlace);
    }
    let bundle = creature(kind, wanted.young, wanted.feet, wanted.yaw);
    if !has_room(bundle.1.creature_box(), |pos| world.collision(pos)) {
        return Err(SummonError::NoRoom);
    }
    Ok(bundle)
}

/// Carries out the commands of this tick.
pub(super) fn summon<W: CreatureWorld>(
    mut commands: Commands,
    mut wanted: MessageReader<SummonCreature>,
    world: Res<W>,
    open: Option<Res<OpenWorld>>,
) {
    let difficulty = difficulty_of(open.as_deref());
    for wanted in wanted.read() {
        match summoned(wanted, &*world, difficulty) {
            Ok(creature) => {
                commands.spawn(creature);
            }
            Err(error) => warn!("{} was not summoned: {error}", wanted.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::tests::Meadow;

    fn cow_at(feet: Vec3) -> SummonCreature {
        SummonCreature {
            kind: "wanderlands:creature:cow".to_owned(),
            young: false,
            feet,
            yaw: 0.0,
        }
    }

    #[test]
    fn a_command_no_creature_can_come_of_is_refused_with_its_reason() {
        let world = Meadow::default();
        let good = cow_at(Vec3::new(0.5, 65.0, 0.5));
        let refused =
            |wanted: SummonCreature| summoned(&wanted, &world, Difficulty::Peaceful).err();
        assert_eq!(refused(good.clone()), None);
        let unknown = SummonCreature {
            kind: "wanderlands:creature:dragon".to_owned(),
            ..good.clone()
        };
        assert_eq!(refused(unknown), Some(SummonError::UnknownKind));
        let gloomer = SummonCreature {
            kind: "wanderlands:creature:gloomer".to_owned(),
            ..good.clone()
        };
        assert_eq!(refused(gloomer), Some(SummonError::Peaceful));
        let young_wolf = SummonCreature {
            kind: "wanderlands:creature:wolf".to_owned(),
            young: true,
            ..good.clone()
        };
        assert_eq!(refused(young_wolf), Some(SummonError::NoYoung));
        assert_eq!(
            refused(cow_at(Vec3::new(f32::NAN, 65.0, 0.5))),
            Some(SummonError::NoPlace)
        );
        assert_eq!(
            refused(cow_at(Vec3::new(1.0e9, 65.0, 0.5))),
            Some(SummonError::NoPlace),
            "a place that is not loaded"
        );
        assert_eq!(
            refused(cow_at(Vec3::new(0.5, 64.5, 0.5))),
            Some(SummonError::NoRoom),
            "half in the ground"
        );
    }
}

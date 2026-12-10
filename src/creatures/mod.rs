//! Creatures: their kinds, their bodies and their health
//! (`specification/MOBS.md`). Other areas find a creature by its components:
//! the player points at its body and hits it, the highlight outlines its box
//! and drawing gives it a look. Where creatures appear is decided by the
//! world, which spawns them with [`creature`].

pub mod body;
pub mod health;
pub mod kinds;

use bevy::prelude::*;

use crate::app_state::AppState;
use body::CreatureBody;
use health::{Health, remove_dead};
use kinds::CreatureKind;

/// A creature, of the kind with this full id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creature {
    pub kind: &'static str,
}

/// A creature of `kind` standing with its feet at `feet`, with the full
/// health of its kind.
pub fn creature(kind: &CreatureKind, feet: Vec3) -> (Creature, CreatureBody, Health) {
    (
        Creature { kind: kind.id },
        CreatureBody {
            feet,
            width: kind.width,
            height: kind.height,
        },
        Health {
            points: kind.health,
        },
    )
}

/// Removes creatures whose health is gone.
pub struct CreaturesPlugin;

impl Plugin for CreaturesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, remove_dead.run_if(in_state(AppState::InGame)));
    }
}

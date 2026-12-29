//! Sleeping in a bed (`specification/PLAYER.md`, Sleeping; `specification/MULTIPLAYER.md`,
//! Playing together). A player who uses a bed at night waits in it until every living player
//! does; one who is alone does not wait. Then they all sleep: for as long as the picture
//! fades to black and back they do nothing and nothing hurts them, and when it is over the
//! next day begins. Who can sleep and how the night passes is said by the script
//! `data/scripts/core/sleeping.lua` ([`SleepingScript`]).
//!
//! No spec says what a player does who waits for others. They look and act as usual, and
//! wait no more once they walk away, die, or could not go to bed any more.

use bevy::prelude::*;

use super::ground::BlockEditor;
use super::movement::Body;
use super::screens::Screens;
use crate::app_state::InGameOverlay;
use crate::blocks::kinds::bed;
use crate::combat::damage::Health;
use crate::creatures::body::CreatureBody;
use crate::creatures::health::Living;
use crate::creatures::{Creature, is_hostile};
use crate::day_night::PlayTime;
use crate::messages::MessageLog;
use crate::scripting::sleeping::SleepingScript;
use crate::scripting::stopped::answer;

/// How far a player who waits in a bed may get from where they used it, in blocks: others
/// may push them a little.
const AWAY: f32 = 0.5;

/// `player` has used the bed that has a square at `bed`.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UsedBed {
    pub player: Entity,
    pub bed: IVec3,
}

/// A player who waits in a bed for the night to pass.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct InBed {
    bed: IVec3,
    /// Where they stood when they used it.
    feet: Vec3,
}

/// A player who sleeps.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sleeping {
    /// The ticks that are left of the sleep, and all of them.
    left: u32,
    lasts: u32,
    wakes_at: u32,
}

impl Sleeping {
    /// One with `left` ticks to go, as the game says whose world it is, who slept as
    /// `before`.
    pub fn told(left: u32, before: Option<&Self>) -> Self {
        Self {
            left,
            lasts: before.map_or(left, |before| before.lasts.max(left)),
            wakes_at: 0,
        }
    }

    /// The ticks until they wake.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// How dark the picture is: 0 as they fall asleep and wake, 1 in the middle.
    pub fn darkness(&self) -> f32 {
        let through = self.left as f32 / self.lasts as f32;
        1.0 - (2.0 * through - 1.0).abs()
    }
}

type Waiting = (Entity, &'static Body, &'static InBed);

/// How far the nearest hostile creature is from the bed with a square at `bed`.
fn nearest_hostile<G: BlockEditor>(
    world: &G,
    bed: IVec3,
    creatures: &Query<(&Creature, &CreatureBody), Living>,
) -> Option<f32> {
    let (low, high) = bed::whole_box(world, bed)?;
    let (low, high) = (bed.as_vec3() + low, bed.as_vec3() + high);
    let hostile = creatures
        .iter()
        .filter(|(creature, _)| is_hostile(creature));
    let apart = hostile.map(|(_, body)| {
        let area = body.creature_box();
        let gap = (low - area.max).max(area.min - high).max(Vec3::ZERO);
        gap.length()
    });
    apart.min_by(f32::total_cmp)
}

/// Whoever has used a bed waits in it, if they can sleep, and whoever cannot any more or
/// has gone away waits no longer.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn go_to_bed<G: BlockEditor>(
    mut commands: Commands,
    world: Res<G>,
    time: Option<Res<PlayTime>>,
    mut used: MessageReader<UsedBed>,
    players: Query<(&Body, Has<Sleeping>)>,
    waiting: Query<(Waiting, Option<&Health>)>,
    creatures: Query<(&Creature, &CreatureBody), Living>,
    mut script: NonSendMut<SleepingScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let time = time.map_or(0, |time| time.time_of_day());
    let mut can_sleep = |bed| {
        let hostile = nearest_hostile(&*world, bed, &creatures);
        let stands = world.block_id(bed) == Some(bed::BED.id);
        stands && answer(script.can_sleep(time, hostile), &mut messages) == Some(true)
    };
    for ((player, body, waits), health) in &waiting {
        let dead = health.is_some_and(Health::is_gone);
        if dead || body.feet.distance(waits.feet) > AWAY || !can_sleep(waits.bed) {
            commands.entity(player).remove::<InBed>();
        }
    }
    for &UsedBed { player, bed } in used.read() {
        if let Ok((body, false)) = players.get(player)
            && can_sleep(bed)
        {
            let feet = body.feet;
            commands.entity(player).insert(InBed { bed, feet });
        }
    }
}

/// The night passes once all living players wait in a bed: they fall asleep.
pub(super) fn fall_asleep(
    mut commands: Commands,
    waiting: Query<Entity, With<InBed>>,
    mut players: Query<(Option<&mut Health>, Has<Sleeping>), With<Body>>,
    mut screens: Screens,
    mut script: NonSendMut<SleepingScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let in_bed: Vec<Entity> = waiting.iter().collect();
    if in_bed.is_empty() || players.iter().any(|(_, sleeps)| sleeps) {
        return;
    }
    let living = players.iter();
    let living = living.filter(|(health, _)| !health.is_some_and(Health::is_gone));
    let passes = script.passes(living.count(), in_bed.len());
    let Some(Some(night)) = answer(passes, &mut messages) else {
        return;
    };
    for player in in_bed {
        commands.entity(player).remove::<InBed>().insert(Sleeping {
            left: night.lasts,
            lasts: night.lasts,
            wakes_at: night.wakes_at,
        });
        screens.open(player, InGameOverlay::Sleep);
        if let Ok((Some(mut health), _)) = players.get_mut(player) {
            // A tick more, as this one counts too.
            *health = health.safe_for(health.safe_ticks().max(night.lasts + 1));
        }
    }
}

/// One tick of sleep. When the picture is black the time of day goes on to the morning, so
/// that it is day as the players see it again.
pub(super) fn sleep(
    mut commands: Commands,
    mut time: ResMut<PlayTime>,
    mut sleepers: Query<(Entity, &mut Sleeping)>,
    mut screens: Screens,
) {
    let mut night = None;
    for (player, mut sleeping) in &mut sleepers {
        sleeping.left = sleeping.left.saturating_sub(1);
        night = Some(*sleeping);
        if sleeping.left == 0 {
            commands.entity(player).remove::<Sleeping>();
            screens.open(player, InGameOverlay::None);
        } else if screens.screen(player) != InGameOverlay::Sleep {
            // Another screen turned in the frame in which they fell asleep.
            screens.open(player, InGameOverlay::Sleep);
        }
    }
    let Some(Sleeping {
        left,
        lasts,
        wakes_at,
    }) = night
    else {
        // Whoever slept has left the world.
        time.bypass_change_detection().wake();
        return;
    };
    if left == lasts / 2 {
        time.sleep_to(wakes_at, left);
    }
    if left == 0 {
        time.wake();
    }
}

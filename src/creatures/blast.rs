//! The cackler's blast (`specification/MOBS.md`, The cackler's blast;
//! `game-mechanics/CREATURES.md`, The cackler's blast): it destroys the blocks
//! and the lying items near its centre, and hurts and pushes the player and
//! every creature near it.
//!
//! Whatever sets one off sends a [`Blast`], as the cackler does after its laugh
//! ([`super::cackling`]). How the blast looks and sounds is issue #892.
//!
//! Which blocks go, which of them leave something, how much it hurts and how far
//! it pushes with distance is said by the script `data/scripts/core/blast.lua`,
//! and whom it hurts and pushes by the damage rule ([`crate::combat::damage`]).
//! This module finds out what is around the blast and takes it away.
//!
//! How the spec is read where it leaves room:
//! - The blocks are counted from the block that holds the centre: those whose
//!   middle is within 3 blocks of its middle go, a rough ball, and the 3 by 3
//!   by 3 around it leaves nothing.
//! - What a furnace or a chest in that middle held still drops.
//! - Lying items and landed arrows are near where blocks are destroyed.
//! - The distance to a living thing is to the nearest point of its body.
//!   Blocks in between shield nobody.
//! - The push goes along the ground, as that of a hit does. In creative mode
//!   the player is pushed all the same, for there only the hurt is left out.

use std::marker::PhantomData;

use bevy::prelude::*;

use super::Creature;
use super::appearing::difficulty_of;
use super::arrows::{Arrow, body_box, pick_up_arrows};
use super::body::{CreatureBody, CreatureBox};
use super::fleeing::HurtBy;
use super::ground::CreatureWorld;
use super::health::{Living, live};
use super::kinds::Blaster;
use super::move_bodies;
use crate::app_state::playing;
use crate::blocks::breaking::{right_tool, survives_blast};
use crate::blocks::contents::BlockContents;
use crate::blocks::furnace_work::drop_what_it_held;
use crate::blocks::open_screen::BlockScreen;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::push_back::pushed_by;
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::inventory::drops::tick_items;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::breaking::{break_attached_to, break_whole, places_of, take_whole};
use crate::player::ground::BlockEditor;
use crate::player::movement::{Body, WIDTH};
use crate::player::{PlayerSuffers, move_player};
use crate::scripting::attacks::{BlastScript, Crater};
use crate::scripting::stopped::answer;

/// Sets off a blast.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    /// Its centre.
    pub at: Vec3,
    /// How far it reaches and what it does.
    pub by: Blaster,
}

#[cfg(test)]
impl Blast {
    /// One of the cackler, for the tests.
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    pub(crate) fn of_a_cackler(at: Vec3) -> Self {
        let by = super::kinds::CACKLER.blasts.expect("the cackler blasts");
        Self { at, by }
    }
}

/// Carries out the blasts in the world `W`. The world area adds it for the
/// world it shows.
pub struct BlastPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for BlastPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CreatureWorld + BlockEditor> Plugin for BlastPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_non_send::<BlastScript>()
            .add_message::<Blast>()
            .add_message::<HurtBy>()
            .add_systems(
                FixedUpdate,
                // Once everything has moved, and before creatures show a hurt and
                // die of it.
                blast::<W>
                    .after(move_player::<W>)
                    .after(PlayerSuffers)
                    .after(move_bodies::<W>)
                    .after(tick_items::<W>)
                    .after(pick_up_arrows)
                    .before(live)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            );
    }
}

/// The places that `crater` in the block `centre` takes, and whether each leaves items.
fn places_of_crater(centre: IVec3, crater: &Crater) -> impl Iterator<Item = (IVec3, bool)> {
    let places = crater.iter();
    places.filter_map(move |&(step, leaves)| Some((centre.checked_add(step)?, leaves)))
}

/// Whether `point` lies where `crater` in the block `centre` is.
fn is_destroyed(centre: IVec3, crater: &Crater, point: Vec3) -> bool {
    let place = point.floor().as_ivec3();
    places_of_crater(centre, crater).any(|(pos, _)| pos == place)
}

/// Destroys the blocks that `crater` in the block `centre` takes, and breaks what was attached to
/// them, which gives its drop as ever; `now` is the ticks of play so far. Returns the places blocks
/// were taken from.
fn destroy_blocks<W: BlockEditor>(
    world: &mut W,
    mut contents: Option<&mut BlockContents>,
    (centre, crater): (IVec3, &Crater),
    now: u64,
) -> Vec<IVec3> {
    let places: Vec<(IVec3, bool)> = places_of_crater(centre, crater)
        .filter(|&(pos, _)| world.block_id(pos).is_some_and(|id| !survives_blast(id)))
        .collect();
    let mut emptied = Vec::new();
    for &(pos, leaves) in &places {
        // The other half of a door or a bed is gone already.
        let Some(id) = world.block_id(pos).map(str::to_owned) else {
            continue;
        };
        emptied.extend(places_of(world, pos));
        if leaves {
            break_whole(world, pos, id.clone(), right_tool(&id), now);
        } else {
            take_whole(world, pos);
        }
        if let Some(contents) = contents.as_deref_mut() {
            drop_what_it_held(world, contents, pos, &id);
        }
    }
    for pos in emptied {
        break_attached_to(world, pos, now);
    }
    places.into_iter().map(|(pos, _)| pos).collect()
}

/// A blast that goes off, and the script that says how it hurts.
struct Hurting<'a, 'w> {
    at: Vec3,
    by: &'a Blaster,
    /// The damage at its centre.
    full: f32,
    script: &'a mut BlastScript,
    messages: &'a mut Option<ResMut<'w, MessageLog>>,
}

impl Hurting<'_, '_> {
    /// Hurts a living thing that fills `area`, if the blast reaches it. Returns how far it is
    /// pushed.
    fn hurt(&mut self, area: CreatureBox, target: Target, health: &mut Health) -> f32 {
        let distance = self.at.distance(self.at.clamp(area.min, area.max));
        let near = 1.0 - distance / self.by.reach;
        if near <= 0.0 {
            return 0.0;
        }
        let hurts = self.script.hurts(near, self.full, self.by);
        let Some((amount, push)) = answer(hurts, self.messages) else {
            return 0.0;
        };
        let source = Source::Blast;
        if health.hit(target, Damage { source, amount }).pushes {
            push
        } else {
            0.0
        }
    }
}

/// Carries out the blasts of this tick. The items that were lying near go
/// before the blocks, whose own items stay; the pushes come last, so that no
/// destroyed block holds anything back.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
fn blast<W: CreatureWorld + BlockEditor>(
    mut commands: Commands,
    mut blasts: MessageReader<Blast>,
    mut world: ResMut<W>,
    mut contents: Option<ResMut<BlockContents>>,
    difficulty: Option<Res<Difficulty>>,
    mode: Option<Res<GameMode>>,
    mut script: NonSendMut<BlastScript>,
    mut messages: Option<ResMut<MessageLog>>,
    arrows: Query<(Entity, &Arrow)>,
    mut players: Query<(&mut Body, &mut Health), Without<Creature>>,
    mut creatures: Query<(Entity, &mut CreatureBody, &mut Health), (With<Creature>, Living)>,
    mut hurts: MessageWriter<HurtBy>,
    mut screen: BlockScreen,
    time: Option<Res<PlayTime>>,
) {
    let now = time.map_or(0, |time| time.ticks);
    let mode = mode.as_deref().copied().unwrap_or_default();
    let difficulty = difficulty_of(difficulty);
    for Blast { at, by } in blasts.read() {
        let (at, full) = (*at, by.damages.on(difficulty));
        let centre = at.floor().as_ivec3();
        if !at.is_finite() || !world.is_loaded(centre) {
            continue;
        }
        let Some(crater) = answer(script.crater(by), &mut messages) else {
            continue;
        };
        world
            .lying_items_mut()
            .retain(|item| !is_destroyed(centre, &crater, item.position));
        for (entity, arrow) in &arrows {
            if arrow.has_landed() && is_destroyed(centre, &crater, arrow.place) {
                commands.entity(entity).try_despawn();
            }
        }
        let gone = destroy_blocks(&mut *world, contents.as_deref_mut(), (centre, &crater), now);
        screen.close_if_gone(&gone);
        let collision = |pos: IVec3| world.collision(pos);
        let mut hurting = Hurting {
            at,
            by,
            full,
            script: &mut script,
            messages: &mut messages,
        };
        for (mut body, mut health) in &mut players {
            // The dead are not hit until they return to the world.
            if health.is_gone() {
                continue;
            }
            let push = hurting.hurt(body_box(&body), Target::Player(mode), &mut health);
            let size = (WIDTH, body.height());
            body.feet = pushed_by(push, body.feet, size, at, body.yaw, collision);
        }
        for (creature, mut body, mut health) in &mut creatures {
            let area = body.creature_box();
            let push = hurting.hurt(area, Target::Creature, &mut health);
            if push > 0.0 {
                hurts.write(HurtBy {
                    creature,
                    by: None,
                    from: at,
                });
            }
            let size = (body.form.width, body.form.height);
            body.feet = pushed_by(push, body.feet, size, at, body.yaw, collision);
        }
    }
}

#[cfg(test)]
mod tests;

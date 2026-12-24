//! The cackler's blast (`specification/MOBS.md`, The cackler's blast;
//! `game-mechanics/CREATURES.md`, The cackler's blast): it destroys the blocks
//! and the lying items near its centre, and hurts and pushes the player and
//! every creature near it.
//!
//! Whatever sets one off sends a [`Blast`], as the cackler does after its laugh
//! ([`super::cackling`]). How the blast looks and sounds is issue #892.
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

use bevy::ecs::system::SystemParam;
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
use crate::app_state::{InGameOverlay, UsedBlock, playing};
use crate::blocks::breaking::{right_tool, survives_blast};
use crate::blocks::furnace_work::drop_what_it_held;
use crate::blocks::kinds::chest::UsedChest;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::combat::push_back::pushed_by;
use crate::inventory::drops::tick_items;
use crate::modes::GameMode;
use crate::player::breaking::{attached_to, break_whole, take_whole};
use crate::player::ground::BlockEditor;
use crate::player::movement::{Body, WIDTH};
use crate::player::{PlayerSuffers, move_player};
use crate::save::OpenWorld;
use crate::save::load::ChunkStore;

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
        app.add_message::<Blast>()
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

/// The places whose blocks a blast in the block `centre` that destroys blocks
/// within `destroys` reaches.
fn places_around(centre: IVec3, destroys: i32) -> impl Iterator<Item = IVec3> {
    let steps = -destroys..=destroys;
    steps
        .clone()
        .flat_map(move |y| steps.clone().map(move |z| (y, z)))
        .flat_map(move |(y, z)| (-destroys..=destroys).map(move |x| IVec3::new(x, y, z)))
        .filter(move |step| step.length_squared() <= destroys * destroys)
        .filter_map(move |step| centre.checked_add(step))
}

/// Whether the block at `pos` leaves nothing in the blast `by` in the block `centre`.
fn leaves_nothing((centre, by): (IVec3, &Blaster), pos: IVec3) -> bool {
    (pos - centre).abs().max_element() <= by.leaves_nothing
}

/// Whether `point` lies where the blast `by` in the block `centre` destroys.
fn is_destroyed((centre, by): (IVec3, &Blaster), point: Vec3) -> bool {
    let place = point.floor().as_ivec3();
    places_around(centre, by.destroys).any(|pos| pos == place)
}

/// Destroys the blocks around the centre of `blast`, and breaks what was attached to them,
/// which gives its drop as ever. Returns the places blocks were taken from.
fn destroy_blocks<W: BlockEditor>(
    world: &mut W,
    mut store: Option<&mut ChunkStore>,
    blast: (IVec3, &Blaster),
) -> Vec<IVec3> {
    let (centre, by) = blast;
    let mut places: Vec<IVec3> = places_around(centre, by.destroys)
        .filter(|&pos| world.block_id(pos).is_some_and(|id| !survives_blast(id)))
        .collect();
    // Those that leave something first, so that a door that is only partly in
    // the middle leaves its item.
    places.sort_by_key(|&pos| leaves_nothing(blast, pos));
    for &pos in &places {
        // The other half of a door is gone already.
        let Some(id) = world.block_id(pos).map(str::to_owned) else {
            continue;
        };
        if leaves_nothing(blast, pos) {
            take_whole(world, pos, &id);
        } else {
            break_whole(world, pos, id.clone(), Some(right_tool(&id)));
        }
        if let Some(store) = store.as_deref_mut() {
            drop_what_it_held(world, store, pos, &id);
        }
    }
    for &pos in &places {
        for attached in attached_to(world, pos) {
            if let Some(id) = world.block_id(attached).map(str::to_owned) {
                let tool = right_tool(&id);
                break_whole(world, attached, id, Some(tool));
            }
        }
    }
    places
}

/// Hurts a living thing that fills `area` by its share of `full`, the damage
/// at the centre `at` of the blast `by`. Returns how far it is pushed: not at all when the short
/// protection held or nothing hurt it, except in creative mode.
fn hurt(
    (at, by, full): (Vec3, &Blaster, f32),
    area: CreatureBox,
    target: Target,
    health: &mut Health,
) -> f32 {
    let distance = at.distance(at.clamp(area.min, area.max));
    let share = (1.0 - distance / by.reach).max(0.0);
    let hurt = health.take(
        target,
        Damage {
            source: Source::Hit,
            amount: full * share,
        },
    );
    if hurt || target == Target::Player(GameMode::Creative) {
        by.push * share
    } else {
        0.0
    }
}

/// The screen of a block that is open.
#[derive(SystemParam)]
struct BlockScreen<'w> {
    overlay: Option<Res<'w, State<InGameOverlay>>>,
    next: Option<ResMut<'w, NextState<InGameOverlay>>>,
    block: Option<Res<'w, UsedBlock>>,
    chest: Option<Res<'w, UsedChest>>,
}

impl BlockScreen<'_> {
    /// Closes the screen if its block was at one of `gone`: nothing can be put
    /// into a block that is no longer there.
    fn close_if_gone(&mut self, gone: &[IVec3]) {
        let is_gone = match self.overlay.as_ref().map(|overlay| *overlay.get()) {
            Some(InGameOverlay::Furnace | InGameOverlay::Workbench) => {
                (self.block.as_ref()).is_some_and(|used| gone.contains(&used.0))
            }
            Some(InGameOverlay::Chest) => (self.chest.as_ref())
                .is_some_and(|used| used.0.iter().any(|place| gone.contains(&place))),
            _ => false,
        };
        if is_gone && let Some(next) = &mut self.next {
            next.set(InGameOverlay::None);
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
    mut store: Option<ResMut<ChunkStore>>,
    open: Option<Res<OpenWorld>>,
    mode: Option<Res<GameMode>>,
    arrows: Query<(Entity, &Arrow)>,
    mut players: Query<(&mut Body, &mut Health), Without<Creature>>,
    mut creatures: Query<(Entity, &mut CreatureBody, &mut Health), (With<Creature>, Living)>,
    mut hurts: MessageWriter<HurtBy>,
    mut screen: BlockScreen,
) {
    let mode = mode.as_deref().copied().unwrap_or_default();
    let difficulty = difficulty_of(open.as_deref());
    for Blast { at, by } in blasts.read() {
        let (at, full) = (*at, by.damages.on(difficulty));
        let centre = at.floor().as_ivec3();
        if !at.is_finite() || !world.is_loaded(centre) {
            continue;
        }
        world
            .lying_items_mut()
            .retain(|item| !is_destroyed((centre, by), item.position));
        for (entity, arrow) in &arrows {
            if arrow.has_landed() && is_destroyed((centre, by), arrow.place) {
                commands.entity(entity).try_despawn();
            }
        }
        let gone = destroy_blocks(&mut *world, store.as_deref_mut(), (centre, by));
        screen.close_if_gone(&gone);
        let collision = |pos: IVec3| world.collision(pos);
        for (mut body, mut health) in &mut players {
            // The dead are not hit until they return to the world.
            if health.is_gone() {
                continue;
            }
            let push = hurt(
                (at, by, full),
                body_box(&body),
                Target::Player(mode),
                &mut health,
            );
            let size = (WIDTH, body.height());
            body.feet = pushed_by(push, body.feet, size, at, body.yaw, collision);
        }
        for (creature, mut body, mut health) in &mut creatures {
            let area = body.creature_box();
            let push = hurt((at, by, full), area, Target::Creature, &mut health);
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

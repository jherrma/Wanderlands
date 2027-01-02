//! Items lying in the world: dropping them from the hotbar, their fall to
//! the ground, and picking them up again (`specification/ITEMS.md`,
//! Inventory and stacking; `game-mechanics/MISC.md`, Stacking and inventory,
//! Picking up).
//!
//! Every dropped item is a lying item of its own: items of one kind lying
//! near each other do not join into one stack, and they may overlap. Q drops
//! one item from the hotbar slot in hand and Control and Q the whole stack;
//! the item starts at the player's feet and falls straight down. A broken
//! block's drop lies where the block was. An item within 1 block of the
//! player's body is picked up at once, as much of it as fits into the
//! inventory; the rest stays on the ground. An item that nobody picks up
//! disappears once it has lain for its time, counted in ticks while its
//! chunk is loaded (`game-mechanics/MISC.md`, Items on the ground).
//!
//! The stack on the pointer is dropped the same way when the inventory
//! screen closes, and when the player clicks the right mouse button outside
//! the screen's panels ([`super::pointer`]). So are the items of the
//! crafting grid that do not fit back into the inventory when the screen
//! closes. All of this holds for the workbench screen as for the inventory
//! screen.
//!
//! An item the player drops starts right at the player's body, so it would
//! be picked up again at once. It is therefore picked up only after the
//! player has once been further from it than the pickup distance.
//!
//! A lying item is never left inside a block: when a block comes to fill its
//! place, it moves out to the nearest free place, upward first, at the next
//! tick ([`push_out`]; `game-mechanics/MISC.md`, Items on the ground).
//!
//! In water an item floats and is carried along ([`super::floating`]).
//!
//! How near an item is picked up and how long it lies is in the script
//! `data/scripts/core/carrying.lua`, and what becomes of everything a player
//! carries when they die in `data/scripts/core/returning.lua`.
//!
//! The world area keeps the lying items with the world's blocks, so they are
//! saved and unloaded with their chunk, and implements [`ItemWorld`] for it.

use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;

use crate::app_state::{AppState, InGameOverlay, playing, rules_run_here};
use crate::controls::Action;
use crate::falling::{DRAG, GRAVITY, TERMINAL_SPEED};
use crate::items::stack::ItemStack;
use crate::messages::MessageLog;
use crate::player::denial::Denial;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::player::ground::{Collision, Ground};
use crate::player::input::PlayerInput;
use crate::player::movement::{Body, WIDTH};
use crate::player::screens::{OpenScreen, ScreenTurned, ScreensTurn, add_screens};
use crate::scripting::content::active;
use crate::scripting::each_world::ScriptsOfEachWorld;
use crate::scripting::returning::ReturningScript;
use crate::scripting::stopped::answer;
use crate::world::block_world::BlockWorld;

use super::Inventory;
use super::floating::fall_or_float;
use super::pointer::{DropHeldStack, HeldStack};

/// A request to drop `stack` at the feet of `player`, as items the player
/// drops: what an action of the player leaves over with no slot free for it.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct DropAtFeet {
    pub player: Entity,
    pub stack: ItemStack,
}

/// The size of a lying item, in blocks: the edge of the small block it is
/// drawn as, too. Placeholder: no spec gives the size of a lying item.
pub const ITEM_SIZE: f32 = 0.25;

/// The key that drops from the hotbar slot in hand: one item, or with
/// Control the whole stack (`specification/CONTROLS.md`).
pub const DROP_KEY: KeyCode = KeyCode::KeyQ;

/// How far above a block's top an item still counts as lying on it, in
/// blocks: what is left of rounding.
pub(super) const RESTING: f32 = 1.0e-4;

/// One item lying in the world: a stack of its own, never joined with
/// another lying item.
#[derive(Debug, Clone, PartialEq)]
pub struct LyingItem {
    /// The world's number for this item, given when it was put down; no
    /// other lying item has it while it lies.
    pub key: u64,
    /// The chunk the item belongs to: it is saved and unloaded with it.
    pub chunk: IVec2,
    pub stack: ItemStack,
    /// The centre of the item's bottom, in blocks.
    pub position: Vec3,
    /// How fast it moves, in blocks per tick; negative y while falling.
    pub velocity: Vec3,
    /// How many ticks it has lain while its chunk was loaded
    /// (`game-mechanics/MISC.md`, Items on the ground).
    pub ticks_lying: u32,
    /// Whether the player can pick it up now. False for an item the player
    /// just dropped, until the player is once out of the pickup distance.
    pub can_pick_up: bool,
}

/// What dropping and picking up need of the world the items lie in. The
/// world area implements it for the world it shows.
pub trait ItemWorld: Ground + Resource<Mutability = Mutable> {
    /// The items lying in the loaded part of the world.
    fn lying_items(&self) -> &[LyingItem];
    /// The items lying in the loaded part of the world, to change.
    fn lying_items_mut(&mut self) -> &mut Vec<LyingItem>;
    /// Puts `stack` down as a new lying item of its own with its bottom at
    /// `position`, belonging to the chunk of that place.
    fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool);
    /// Whether the place lies in a loaded part of the world.
    fn holds(&self, pos: IVec3) -> bool;
    /// Whether the place holds lava or fire, which destroy an item lying
    /// in it (`specification/FIRE.md`, Fire and items;
    /// `specification/FLUIDS.md`, Lava and items). A world with neither
    /// burns nothing, which is the default.
    fn burns(&self, _pos: IVec3) -> bool {
        false
    }
}

/// The distance from `point` to the player's box, 0 inside it.
pub fn distance_to_body(point: Vec3, body: &Body) -> f32 {
    let half = WIDTH / 2.0;
    let height = body.height();
    let low = body.feet - Vec3::new(half, 0.0, half);
    let high = body.feet + Vec3::new(half, height, half);
    point.distance(point.clamp(low, high))
}

/// Picks up every item of `items` that lies within the pickup distance of
/// `body` and can be picked up, as much of each as fits into `inventory`;
/// the rest stays on the ground. An item out of reach can be picked up from
/// then on. Returns how many items were picked up.
pub fn pick_up(inventory: &mut Inventory, items: &mut Vec<LyingItem>, body: &Body) -> u32 {
    let within = active().carrying().picks_up_within;
    let mut picked = 0;
    for item in items.iter_mut() {
        if distance_to_body(item.position, body) > within {
            item.can_pick_up = true;
            continue;
        }
        if !item.can_pick_up {
            continue;
        }
        let taken = inventory.add(&item.stack);
        item.stack.count -= taken;
        picked += taken;
    }
    items.retain(|item| item.stack.count > 0);
    picked
}

/// One tick of the time `items` have lain: each counts one tick more, and
/// an item whose count reaches the time items lie disappears. The world keeps
/// only the items of loaded chunks, so the time counts only while an item's
/// chunk is loaded; a saved item keeps its count.
pub fn age(items: &mut Vec<LyingItem>) {
    let lies = active().carrying().item_lies;
    for item in items.iter_mut() {
        item.ticks_lying = item.ticks_lying.saturating_add(1);
    }
    items.retain(|item| item.ticks_lying < lies);
}

/// Destroys every item of `items` whose place `burns`: an item in lava or
/// fire is destroyed at once, whatever the item and whatever its time left
/// (`game-mechanics/MISC.md`, Items on the ground). An item beside lava or
/// fire is not in it and stays.
pub fn burn(items: &mut Vec<LyingItem>, burns: impl Fn(IVec3) -> bool) {
    items.retain(|item| !burns(item.position.floor().as_ivec3()));
}

/// Takes one item, or the whole stack, from the hotbar slot in hand and puts
/// it down at `feet` as a lying item of its own. Returns whether anything
/// was dropped.
pub fn drop_from_selected(
    inventory: &mut Inventory,
    world: &mut impl ItemWorld,
    feet: Vec3,
    whole_stack: bool,
) -> bool {
    match inventory.take_selected(whole_stack) {
        Some(stack) => {
            world.put_item(feet, stack, false);
            true
        }
        None => false,
    }
}

/// The top of what a block's collision fills, if it fills anything, at the
/// point `at` across the ground: a part of its square, such as a door's
/// panel or a stair's step, fills only the ground it stands on.
pub(super) fn top_of(collision: Collision, level: i32, at: Vec3) -> Option<f32> {
    let within = at - at.floor();
    collision
        .boxes()
        .filter(|(low, high)| {
            let over = [0, 2]
                .into_iter()
                .all(|i| low[i] <= within[i] && within[i] < high[i]);
            over && low.y < high.y
        })
        .map(|(_, high)| level as f32 + high.y)
        .reduce(f32::max)
}

/// One tick of an item's fall: straight down, sped up by gravity and slowed
/// by drag as a falling block is (`game-mechanics/FALLING-BLOCKS.md`, Fall
/// speed), until it lands on the top of a block. An item in a part of the
/// world that is not loaded waits.
pub fn fall(
    item: &mut LyingItem,
    collision: impl Fn(IVec3) -> Collision,
    holds: impl Fn(IVec3) -> bool,
) {
    let (x, y, z) = (
        item.position.x.floor() as i32,
        item.position.y,
        item.position.z.floor() as i32,
    );
    if !holds(IVec3::new(x, y.floor() as i32, z)) {
        return;
    }
    let speed = ((item.velocity.y - GRAVITY) * DRAG).max(-TERMINAL_SPEED);
    let below = y + speed;
    // A block may reach up into the place above its own, as a fence does, so
    // the block below the lowest place the item reaches counts too.
    let lowest = (below - 1.0).floor() as i32;
    let landing = (lowest..=y.floor() as i32)
        .filter_map(|level| top_of(collision(IVec3::new(x, level, z)), level, item.position))
        .filter(|&top| top <= y + RESTING && top >= below)
        .reduce(f32::max);
    if let Some(top) = landing {
        item.position.y = top;
        item.velocity.y = 0.0;
        return;
    }
    item.position.y = below;
    item.velocity.y = speed;
}

/// The places an item inside a block tries, as steps from its own place, in
/// the order it tries them (`game-mechanics/MISC.md`, Items on the ground):
/// the 26 places around it, those sharing a face first, then an edge, then
/// a corner, and in each group the places above first, then those at the
/// same height, then those below.
fn ways_out() -> [IVec3; 26] {
    let mut steps = [IVec3::ZERO; 26];
    let mut n = 0;
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                let step = IVec3::new(x, y, z);
                if step != IVec3::ZERO {
                    steps[n] = step;
                    n += 1;
                }
            }
        }
    }
    // A stable sort keeps the order of the loops within a group, so the
    // order is the same on every run.
    steps.sort_by_key(|step| (step.x.abs() + step.y.abs() + step.z.abs(), -step.y));
    steps
}

/// Moves an item that a block has come to fill out of it
/// (`specification/ITEMS.md`, Inventory and stacking): out of a block that
/// fills only the lower part of its place onto its top, otherwise to the
/// first free place of [`ways_out`]. A free place is a loaded place that
/// stops nothing. With no free place around it, the item stays where it is
/// and tries again at the next tick; it is never removed. An item that is in
/// no block, or in a part of the world that is not loaded, is not moved.
/// An item moved over the border of its chunk belongs to the chunk it then
/// lies in. Returns whether the item moved.
pub fn push_out(
    item: &mut LyingItem,
    collision: impl Fn(IVec3) -> Collision,
    holds: impl Fn(IVec3) -> bool,
) -> bool {
    let place = item.position.floor().as_ivec3();
    if !holds(place) {
        return false;
    }
    let Some(top) = top_of(collision(place), place.y, item.position) else {
        return false;
    };
    if top <= item.position.y + RESTING {
        return false;
    }
    if top < place.y as f32 + 1.0 {
        item.position.y = top;
        item.velocity = Vec3::ZERO;
        return true;
    }
    let Some((step, free)) = ways_out()
        .into_iter()
        .map(|step| (step, place.saturating_add(step)))
        .find(|(_, at)| holds(*at) && collision(*at) == Collision::Passable)
    else {
        return false;
    };
    // The item keeps where it lay within its square, and comes to lie on
    // what reaches up into the free place from below, such as a fence.
    let below = top_of(
        collision(free.saturating_sub(IVec3::Y)),
        free.y.saturating_sub(1),
        item.position,
    )
    .unwrap_or(f32::MIN);
    item.position.x += step.x as f32;
    item.position.z += step.z as f32;
    item.position.y = below.max(free.y as f32);
    item.velocity = Vec3::ZERO;
    item.chunk = BlockWorld::chunk_of(free);
    true
}

/// Dropping, falling and pickup of the items lying in the world `W`. The
/// world area adds it for the world it shows.
pub struct DroppedItemsPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for DroppedItemsPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: ItemWorld> Plugin for DroppedItemsPlugin<W> {
    fn build(&self, app: &mut App) {
        add_screens(app);
        app.add_message::<DropHeldStack>()
            .add_message::<DropAtFeet>()
            .add_message::<PlayerDid>()
            .init_script::<ReturningScript>()
            .add_systems(
                Update,
                drop_with_q::<W>
                    .run_if(playing)
                    .run_if(in_state(AppState::InGame)),
            )
            // After the frame's clicks, so that a request drops the stack it
            // was made for, in the same frame, before a later click changes
            // what the pointer carries.
            .add_systems(
                PostUpdate,
                (drop_asked_stacks::<W>, drop_at_feet::<W>)
                    .run_if(in_state(AppState::InGame))
                    .run_if(rules_run_here),
            )
            .add_systems(
                RunFixedMainLoop,
                mind_turned_screens::<W>
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .after(ScreensTurn)
                    .run_if(in_state(AppState::InGame))
                    .run_if(rules_run_here),
            )
            .add_systems(
                FixedUpdate,
                tick_items::<W>
                    .run_if(playing)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// What a player drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dropped {
    /// One item from the hotbar slot in hand.
    One,
    /// The whole stack in hand.
    InHand,
    /// The whole stack on the pointer.
    OnPointer,
}

/// Who drops something.
type Dropping = (
    &'static OpenScreen,
    &'static Body,
    &'static mut Inventory,
    &'static mut HeldStack,
);

/// A player drops `what` where they stand, also while a screen is open, but not in their
/// sleep.
fn drop_by<W: ItemWorld>(
    (open, body, mut inventory, mut held): <Dropping as QueryData>::Item<'_, '_>,
    what: Dropped,
    world: &mut W,
) -> Result<(), Denial> {
    if open.coming() == InGameOverlay::Sleep {
        return Err(Denial::NotNow);
    }
    let dropped = match what {
        Dropped::One => drop_from_selected(&mut inventory, world, body.feet, false),
        Dropped::InHand => drop_from_selected(&mut inventory, world, body.feet, true),
        Dropped::OnPointer => drop_held(world, body, &mut held),
    };
    dropped.then_some(()).ok_or(Denial::NoItem)
}

/// One player drops something.
pub(crate) fn drop_for<W: ItemWorld>(
    In((player, what)): In<(Entity, Dropped)>,
    mut world: ResMut<W>,
    mut players: Query<Dropping>,
) -> Result<(), Denial> {
    let player = players.get_mut(player).map_err(|_| Denial::NotNow)?;
    // Lying items are no blocks, so the land is not marked changed.
    drop_by(player, what, world.bypass_change_detection())
}

/// Q drops one item from the hotbar slot in hand, Control and Q the whole
/// stack, during play and on the inventory screen alike. D-pad down of a
/// controller drops one item during play only: on a screen the d-pad moves the
/// selection.
fn drop_with_q<W: ItemWorld>(
    world: Option<ResMut<W>>,
    mut players: Query<(&PlayerInput, Dropping)>,
) {
    let Some(mut world) = world else {
        return;
    };
    // Lying items are not blocks: the world is not marked changed, so its
    // chunks are not looked at again for drawing.
    let world = world.bypass_change_detection();
    for (input, player) in &mut players {
        if input.just_pressed(Action::Drop) {
            let whole = input.pressed(Action::WholeStack);
            let what = if whole { Dropped::InHand } else { Dropped::One };
            // Nobody waits for the answer.
            _ = drop_by(player, what, world);
        }
    }
}

/// Drops the whole stack `held` on a pointer at `body`, the player's, as items the
/// player drops. Returns whether there was one.
fn drop_held<W: ItemWorld>(world: &mut W, body: &Body, held: &mut HeldStack) -> bool {
    let stack = held.0.take();
    let dropped = stack.is_some();
    if let Some(stack) = stack {
        world.put_item(body.feet, stack, false);
    }
    dropped
}

/// Drops the stack on the pointer of each player who asks for it, with a right
/// click outside the screen's panels or with a controller. Without a world the
/// stack stays on the pointer.
fn drop_asked_stacks<W: ItemWorld>(
    mut asked: MessageReader<DropHeldStack>,
    world: Option<ResMut<W>>,
    mut players: Query<Dropping>,
) {
    let Some(mut world) = world else {
        return;
    };
    for DropHeldStack { player } in asked.read() {
        if let Ok(player) = players.get_mut(*player) {
            // Nobody waits for the answer.
            _ = drop_by(player, Dropped::OnPointer, world.bypass_change_detection());
        }
    }
}

/// Drops the stacks asked for with [`DropAtFeet`] at the player's feet.
fn drop_at_feet<W: ItemWorld>(
    mut asked: MessageReader<DropAtFeet>,
    world: Option<ResMut<W>>,
    players: Query<&Body>,
) {
    let Some(mut world) = world else {
        return;
    };
    for DropAtFeet { player, stack } in asked.read() {
        if let Ok(body) = players.get(*player) {
            world
                .bypass_change_detection()
                .put_item(body.feet, stack.clone(), false);
        }
    }
}

/// What a player carries when a screen of theirs opens or closes, also into the
/// in-game menu. Without a world everything stays where it is.
///
/// - A screen with slots closes: the whole stack on the pointer is dropped.
/// - The inventory or the workbench screen closes: the crafting grid is emptied.
///   Its items go back into the inventory, and what does not fit is dropped.
/// - The workbench screen opens: it gets its empty 3 by 3 grid.
/// - The player dies: every item they carry is dropped where they died, each stack
///   as a lying item of its own (`specification/ITEMS.md`), if the script says so;
///   without its answer they keep them. The screen that was open has closed first.
///   The dead player picks nothing up ([`tick_items`]); the script says whether
///   they can at once when they return.
fn mind_turned_screens<W: ItemWorld>(
    mut turned: MessageReader<ScreenTurned>,
    world: Option<ResMut<W>>,
    mut players: Query<(&Body, &mut Inventory, &mut HeldStack)>,
    mut script: NonSendMut<ReturningScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let Some(mut world) = world else {
        return;
    };
    let world = world.bypass_change_detection();
    for &ScreenTurned { player, from, to } in turned.read() {
        let Ok((body, mut inventory, mut held)) = players.get_mut(player) else {
            continue;
        };
        if InGameOverlay::WITH_SLOTS.contains(&from) && held.0.is_some() {
            drop_held(world, body, &mut held);
        }
        let mut rest = Vec::new();
        if matches!(from, InGameOverlay::Inventory | InGameOverlay::Workbench) {
            rest.extend(inventory.close_crafting());
        }
        if to == InGameOverlay::Workbench {
            rest.extend(inventory.open_workbench());
        }
        for stack in rest {
            world.put_item(body.feet, stack, false);
        }
        if to == InGameOverlay::Death
            && let Some(dies) = answer(script.dies(), &mut messages).filter(|dies| dies.drops)
        {
            for stack in inventory.take_all() {
                world.put_item(body.feet, stack, dies.at_once);
            }
        }
    }
}

/// One tick of the lying items: each that a block has come to fill moves out
/// of it, each falls or is carried by water, then each item in lava or fire
/// is destroyed, then each player picks up what lies within reach, then each
/// item that has lain its time disappears. Moving out at every tick covers every way a block comes to
/// an item's place; the destroying runs after the moving, so an item moved
/// into lava or fire is destroyed in the same tick.
pub(crate) fn tick_items<W: ItemWorld>(
    world: Option<ResMut<W>>,
    mut players: Query<(Entity, &Body, &OpenScreen, &mut Inventory)>,
    mut events: MessageWriter<PlayerDid>,
) {
    let Some(mut world) = world else {
        return;
    };
    let world = world.bypass_change_detection();
    let mut items = std::mem::take(world.lying_items_mut());
    for item in &mut items {
        push_out(item, |pos| world.collision(pos), |pos| world.holds(pos));
        fall_or_float(
            item,
            |pos| world.collision(pos),
            |pos| world.holds(pos),
            |pos| world.water_level(pos),
        );
    }
    // Before pickup, so an item that fell into lava or fire is never picked
    // up from there.
    burn(&mut items, |pos| world.burns(pos));
    // A dead player picks nothing up until they return to the world.
    for (player, body, open, mut inventory) in &mut players {
        if open.screen() == InGameOverlay::Death {
            continue;
        }
        if pick_up(inventory.bypass_change_detection(), &mut items, body) > 0 {
            inventory.set_changed();
            // One sound for everything picked up in the tick.
            events.write(PlayerDid {
                player,
                event: PlayerEvent::Pickup,
            });
        }
    }
    age(&mut items);
    *world.lying_items_mut() = items;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{STACK_LIMIT, Slot};
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;
    use crate::world::block_world::CHUNK_WIDTH;

    const DIRT: &str = "wanderlands:item:dirt";
    const SAND: &str = "wanderlands:item:sand";
    /// The top of the ground of the test world.
    const GROUND: i32 = 64;

    /// A test world: solid at level 64 and below, everywhere, but for the
    /// places dug out in `dug`, and solid in the places of `placed`; every
    /// place loaded.
    #[derive(Resource, Default)]
    struct Floor {
        items: Vec<LyingItem>,
        next: u64,
        dug: Vec<IVec3>,
        placed: Vec<IVec3>,
        burning: Vec<IVec3>,
    }

    impl Ground for Floor {
        fn is_solid(&self, pos: IVec3) -> bool {
            (pos.y <= GROUND && !self.dug.contains(&pos)) || self.placed.contains(&pos)
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, GROUND as f32 + 1.0, 0.5)
        }
    }

    impl ItemWorld for Floor {
        fn lying_items(&self) -> &[LyingItem] {
            &self.items
        }

        fn lying_items_mut(&mut self) -> &mut Vec<LyingItem> {
            &mut self.items
        }

        fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool) {
            self.next += 1;
            self.items.push(LyingItem {
                key: self.next,
                chunk: IVec2::ZERO,
                stack,
                position,
                velocity: Vec3::ZERO,
                ticks_lying: 0,
                can_pick_up,
            });
        }

        fn holds(&self, _pos: IVec3) -> bool {
            true
        }

        fn burns(&self, pos: IVec3) -> bool {
            self.burning.contains(&pos)
        }
    }

    fn lying(stack: ItemStack, position: Vec3) -> LyingItem {
        LyingItem {
            key: 1,
            chunk: IVec2::ZERO,
            stack,
            position,
            velocity: Vec3::ZERO,
            ticks_lying: 0,
            can_pick_up: true,
        }
    }

    fn standing() -> Body {
        Body::at(Vec3::new(0.5, GROUND as f32 + 1.0, 0.5), 0.0)
    }

    /// The ground at the player's feet, `away` blocks along x from the
    /// side of the player's box.
    fn beside_body(away: f32) -> Vec3 {
        standing().feet + Vec3::new(WIDTH / 2.0 + away, 0.0, 0.0)
    }

    fn holding(id: &str, count: u32) -> Inventory {
        let mut inventory = Inventory::default();
        inventory.add(&ItemStack::new(id, count));
        inventory
    }

    #[test]
    fn q_drops_one_item_as_a_lying_item() {
        let mut inventory = holding(DIRT, 5);
        let mut world = Floor::default();
        let feet = standing().feet;
        assert!(drop_from_selected(&mut inventory, &mut world, feet, false));
        assert_eq!(world.items.len(), 1);
        assert_eq!(world.items[0].stack, ItemStack::new(DIRT, 1));
        assert_eq!(world.items[0].position, feet, "it starts at the feet");
        assert_eq!(
            inventory.get(Slot::Hotbar(0)),
            Some(&ItemStack::new(DIRT, 4))
        );
    }

    #[test]
    fn control_and_q_drop_the_whole_stack_as_one_lying_item() {
        let mut inventory = holding(DIRT, 5);
        let mut world = Floor::default();
        assert!(drop_from_selected(
            &mut inventory,
            &mut world,
            standing().feet,
            true
        ));
        assert_eq!(world.items.len(), 1);
        assert_eq!(world.items[0].stack, ItemStack::new(DIRT, 5));
        assert_eq!(inventory.get(Slot::Hotbar(0)), None);
    }

    #[test]
    fn q_with_an_empty_slot_in_hand_drops_nothing() {
        let mut inventory = Inventory::default();
        let mut world = Floor::default();
        assert!(!drop_from_selected(
            &mut inventory,
            &mut world,
            standing().feet,
            false
        ));
        assert!(world.items.is_empty());
    }

    #[test]
    fn dropped_items_of_one_kind_stay_separate() {
        // The user's decision: items on the ground do not join into one
        // stack, even of the same kind and in the same place.
        let mut inventory = holding(DIRT, 3);
        let mut world = Floor::default();
        for _ in 0..3 {
            drop_from_selected(&mut inventory, &mut world, standing().feet, false);
        }
        assert_eq!(world.items.len(), 3, "three lying items");
        assert!(
            world
                .items
                .iter()
                .all(|i| i.stack == ItemStack::new(DIRT, 1))
        );
        let mut keys: Vec<u64> = world.items.iter().map(|i| i.key).collect();
        keys.dedup();
        assert_eq!(keys.len(), 3, "each is an item of its own");
        // A tick does not join them either.
        let mut far = standing();
        far.feet.x += 10.0;
        pick_up(&mut Inventory::default(), &mut world.items, &far);
        assert_eq!(world.items.len(), 3);
    }

    #[test]
    fn an_item_within_one_block_is_picked_up() {
        // game-mechanics/MISC.md, Picking up: within 1 block.
        let mut inventory = Inventory::default();
        let mut items = vec![lying(ItemStack::new(DIRT, 2), beside_body(0.99))];
        assert_eq!(pick_up(&mut inventory, &mut items, &standing()), 2);
        assert!(items.is_empty(), "nothing is left on the ground");
        assert_eq!(
            inventory.get(Slot::Hotbar(0)),
            Some(&ItemStack::new(DIRT, 2))
        );
    }

    #[test]
    fn an_item_further_than_one_block_stays() {
        // game-mechanics/MISC.md, Picking up: within 1 block.
        let mut inventory = Inventory::default();
        let mut items = vec![lying(ItemStack::new(DIRT, 2), beside_body(1.01))];
        assert_eq!(pick_up(&mut inventory, &mut items, &standing()), 0);
        assert_eq!(items.len(), 1);
        assert_eq!(inventory, Inventory::default());
    }

    /// The sounds heard in one tick in which `items` lie at the feet of a
    /// player who carries `inventory`.
    fn heard_picking_up(inventory: Inventory, items: &[ItemStack]) -> Vec<PlayerEvent> {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = Floor::default();
        for stack in items {
            world.put_item(beside_body(0.0), stack.clone(), true);
        }
        let mut app = App::new();
        app.insert_resource(world)
            .give(inventory)
            .add_message::<PlayerDid>();
        app.give(standing());
        assert!(app.world_mut().run_system_once(tick_items::<Floor>).is_ok());
        let sounds = app.world().resource::<Messages<PlayerDid>>();
        let sounds = sounds.iter_current_update_messages();
        sounds.map(|did| did.event).collect()
    }

    #[test]
    fn picking_up_is_heard_once_however_many_items_it_takes() {
        // specification/SOUND.md, Which events make a sound, Items: picking
        // up an item; issue #361: one sound for one or more items.
        let one = [ItemStack::new(DIRT, 1)];
        let more = [ItemStack::new(DIRT, 7), ItemStack::new(SAND, 3)];
        for items in [&one[..], &more[..]] {
            assert_eq!(
                heard_picking_up(Inventory::default(), items),
                [PlayerEvent::Pickup]
            );
        }
    }

    #[test]
    fn an_item_that_does_not_fit_is_not_heard() {
        // Issue #361: a pickup that takes nothing plays no sound, one that
        // takes a part of the stack does.
        let full = || Some(ItemStack::new(SAND, STACK_LIMIT));
        let full_inventory = || {
            Inventory::from_slots(
                std::array::from_fn(|_| full()),
                std::array::from_fn(|_| full()),
                0,
            )
        };
        let items = [ItemStack::new(DIRT, 10)];
        assert_eq!(heard_picking_up(full_inventory(), &items), []);
        assert_eq!(heard_picking_up(full_inventory(), &[]), []);
        let mut hotbar: [Option<ItemStack>; 9] = std::array::from_fn(|_| full());
        hotbar[3] = Some(ItemStack::new(DIRT, 60));
        let nearly_full = Inventory::from_slots(hotbar, std::array::from_fn(|_| full()), 0);
        assert_eq!(heard_picking_up(nearly_full, &items), [PlayerEvent::Pickup]);
    }

    #[test]
    fn only_the_part_that_fits_is_picked_up() {
        // specification/ITEMS.md: the part that fits is picked up and the
        // rest stays on the ground.
        let full = || Some(ItemStack::new(SAND, STACK_LIMIT));
        let mut hotbar: [Option<ItemStack>; 9] = std::array::from_fn(|_| full());
        hotbar[3] = Some(ItemStack::new(DIRT, 60));
        let mut inventory = Inventory::from_slots(hotbar, std::array::from_fn(|_| full()), 0);
        let mut items = vec![lying(ItemStack::new(DIRT, 10), beside_body(0.0))];
        assert_eq!(pick_up(&mut inventory, &mut items, &standing()), 4);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].stack, ItemStack::new(DIRT, 6), "6 stay");
        assert_eq!(
            inventory.get(Slot::Hotbar(3)),
            Some(&ItemStack::new(DIRT, 64))
        );
    }

    #[test]
    fn a_dropped_item_is_picked_up_only_after_the_player_left_it() {
        let mut inventory = holding(DIRT, 1);
        let mut world = Floor::default();
        let body = standing();
        drop_from_selected(&mut inventory, &mut world, body.feet, false);
        assert_eq!(pick_up(&mut inventory, &mut world.items, &body), 0);
        assert_eq!(world.items.len(), 1, "not picked up at once");
        let mut away = body;
        away.feet.x += 2.0;
        pick_up(&mut inventory, &mut world.items, &away);
        assert_eq!(pick_up(&mut inventory, &mut world.items, &body), 1);
        assert!(world.items.is_empty(), "picked up on coming back");
    }

    fn floor_collision(pos: IVec3) -> Collision {
        if pos.y <= GROUND {
            Collision::FULL
        } else {
            Collision::Passable
        }
    }

    #[test]
    fn a_dropped_item_falls_straight_down_to_the_ground() {
        // specification/ITEMS.md: it falls straight down to the ground below.
        let start = Vec3::new(3.25, GROUND as f32 + 10.0, -2.75);
        let mut item = lying(ItemStack::new(DIRT, 1), start);
        for _ in 0..100 {
            fall(&mut item, floor_collision, |_| true);
        }
        assert_eq!(
            item.position,
            Vec3::new(start.x, GROUND as f32 + 1.0, start.z),
            "on top of the ground, in the same column"
        );
        assert_eq!(item.velocity, Vec3::ZERO);
    }

    #[test]
    fn an_item_in_a_part_of_the_world_not_loaded_waits() {
        let at = Vec3::new(0.5, GROUND as f32 + 10.0, 0.5);
        let mut item = lying(ItemStack::new(DIRT, 1), at);
        fall(&mut item, floor_collision, |_| false);
        assert_eq!(item.position, at);
    }

    /// The collision of the floor with full blocks placed at `placed`.
    fn with_placed(placed: &[IVec3]) -> impl Fn(IVec3) -> Collision + '_ {
        move |pos| {
            if placed.contains(&pos) {
                Collision::FULL
            } else {
                floor_collision(pos)
            }
        }
    }

    #[test]
    fn an_item_under_a_placed_block_moves_up_onto_it_and_is_kept() {
        // specification/ITEMS.md: an item a block comes to fill moves to the
        // nearest free place, upward first, and keeps its stack.
        let start = Vec3::new(3.25, GROUND as f32 + 1.0, -2.75);
        let mut item = lying(ItemStack::new(DIRT, 5), start);
        item.ticks_lying = 100;
        let placed = [start.floor().as_ivec3()];
        assert!(push_out(&mut item, with_placed(&placed), |_| true));
        for _ in 0..10 {
            fall(&mut item, with_placed(&placed), |_| true);
        }
        assert_eq!(
            item.position,
            Vec3::new(start.x, GROUND as f32 + 2.0, start.z),
            "on top of the placed block, in the same column"
        );
        assert_eq!(item.stack, ItemStack::new(DIRT, 5), "the stack is kept");
        assert_eq!(item.ticks_lying, 100, "it keeps the time it has lain");
    }

    #[test]
    fn an_item_blocked_above_moves_to_the_free_place_beside_it() {
        // specification/ITEMS.md: an item that cannot move up moves to the
        // nearest free place instead; game-mechanics/MISC.md, Items on the
        // ground: a place sharing a face comes before one sharing an edge.
        let place = IVec3::new(0, GROUND + 1, 0);
        let placed = [
            place,
            place + IVec3::Y,
            place - IVec3::X,
            place + IVec3::Z,
            place - IVec3::Z,
        ];
        let mut item = lying(
            ItemStack::new(DIRT, 1),
            Vec3::new(0.5, GROUND as f32 + 1.0, 0.5),
        );
        assert!(push_out(&mut item, with_placed(&placed), |_| true));
        assert_eq!(
            item.position.floor().as_ivec3(),
            place + IVec3::X,
            "in the one free place that shares a face"
        );
    }

    #[test]
    fn an_item_moved_over_a_chunk_border_belongs_to_the_chunk_it_lies_in() {
        // specification/ITEMS.md, Inventory and stacking: an item's time
        // runs, and it waits, with the chunk it lies in.
        let place = IVec3::new(CHUNK_WIDTH - 1, GROUND + 1, 0);
        let mut item = lying(ItemStack::new(DIRT, 1), place.as_vec3() + Vec3::X * 0.5);
        let beside = place + IVec3::X;
        let only_beside_is_free = |pos: IVec3| {
            if pos == beside {
                Collision::Passable
            } else {
                Collision::FULL
            }
        };
        assert!(push_out(&mut item, only_beside_is_free, |_| true));
        assert_eq!(item.position.floor().as_ivec3(), beside);
        assert_eq!(item.chunk, IVec2::X, "the chunk across the border");
    }

    #[test]
    fn an_item_comes_to_rest_on_a_fence_and_stays_there() {
        // specification/ITEMS.md: it falls to the ground below, and is never
        // left inside a block; game-mechanics/BLOCKS.md, Blocks: shapes: a
        // fence's collision is 1.5 blocks high.
        let fence = IVec3::new(0, GROUND + 1, 0);
        let blocks = |pos: IVec3| {
            if pos == fence {
                Collision::Box { height: 1.5 }
            } else {
                floor_collision(pos)
            }
        };
        let start = Vec3::new(0.5, GROUND as f32 + 6.0, 0.5);
        let mut item = lying(ItemStack::new(DIRT, 1), start);
        let mut heights = Vec::new();
        for _ in 0..200 {
            push_out(&mut item, blocks, |_| true);
            fall(&mut item, blocks, |_| true);
            heights.push(item.position.y);
        }
        let top = fence.y as f32 + 1.5;
        assert!(
            heights.iter().all(|&y| y >= top),
            "it never sinks into the fence"
        );
        assert_eq!(heights[100..], [top; 100], "it lies still on top");
    }

    #[test]
    fn an_item_with_no_free_place_around_it_stays_and_is_kept() {
        // game-mechanics/MISC.md, Items on the ground (open proposal): with
        // no free place within 1 block the item stays where it is and is
        // never removed.
        let at = Vec3::new(0.5, GROUND as f32 + 1.0, 0.5);
        let mut item = lying(ItemStack::new(DIRT, 3), at);
        assert!(!push_out(&mut item, |_| Collision::FULL, |_| true));
        assert_eq!(item.position, at, "it stays where it is");
        assert_eq!(item.stack, ItemStack::new(DIRT, 3), "and is kept");
    }

    #[test]
    fn an_item_moved_out_of_a_placed_block_into_lava_or_fire_is_destroyed() {
        // specification/ITEMS.md: lava and fire count as free places when an
        // item is moved out of a block, and an item that ends in lava or fire
        // is destroyed. Through the game tick.
        use bevy::ecs::system::RunSystemOnce;
        let place = IVec3::new(0, GROUND + 1, 0);
        let mut world = Floor::default();
        world.put_item(
            Vec3::new(0.5, (GROUND + 1) as f32, 0.5),
            ItemStack::new(DIRT, 2),
            true,
        );
        world.placed.push(place);
        world.burning.push(place + IVec3::Y);
        let mut app = App::new();
        app.insert_resource(world);
        app.add_message::<PlayerDid>();
        app.give(standing());
        assert!(app.world_mut().run_system_once(tick_items::<Floor>).is_ok());
        assert!(
            app.world().resource::<Floor>().items.is_empty(),
            "the item moved up out of the block into the burning place and was destroyed"
        );
    }

    #[test]
    fn items_in_a_pit_end_on_the_surface_when_the_pit_is_filled() {
        // specification/ITEMS.md: items lying in a pit rise as the player
        // fills it with blocks and end up on the new surface; several items
        // in one place each move the same way. Through the game tick.
        use bevy::ecs::system::RunSystemOnce;
        let column = |y: i32| IVec3::new(10, y, 10);
        let mut world = Floor {
            dug: (GROUND - 2..=GROUND).map(column).collect(),
            ..Floor::default()
        };
        for n in 0..3 {
            let at = Vec3::new(10.25 + 0.25 * n as f32, (GROUND - 2) as f32, 10.5);
            world.put_item(at, ItemStack::new(DIRT, 1 + n), true);
        }
        let mut app = App::new();
        app.insert_resource(world);
        app.add_message::<PlayerDid>();
        app.give(standing());
        for y in GROUND - 2..=GROUND {
            app.world_mut()
                .resource_mut::<Floor>()
                .placed
                .push(column(y));
            for _ in 0..10 {
                assert!(app.world_mut().run_system_once(tick_items::<Floor>).is_ok());
            }
        }
        let items = &app.world().resource::<Floor>().items;
        let counts: Vec<u32> = items.iter().map(|i| i.stack.count).collect();
        assert_eq!(counts, vec![1, 2, 3], "no item is lost");
        for item in items {
            assert_eq!(
                item.position.y,
                GROUND as f32 + 1.0,
                "on the new surface, not buried"
            );
        }
    }

    /// A world app with the player standing on the floor and `held` on the
    /// pointer, the inventory screen open.
    fn screen_open_holding(held: Option<ItemStack>) -> App {
        screen_open_with(held, |_| {})
    }

    /// [`screen_open_holding`], with `add` adding more to the app first.
    fn screen_open_with(held: Option<ItemStack>, add: impl FnOnce(&mut App)) -> App {
        use crate::app_state::PauseState;
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<Floor>()
            .init_resource::<ButtonInput<KeyCode>>()
            .give(HeldStack(held))
            .add_plugins(crate::player::local::OwnInputPlugin)
            .add_plugins(DroppedItemsPlugin::<Floor>::default());
        add(&mut app);
        app.give(standing());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        set_overlay(&mut app, InGameOverlay::Inventory);
        app
    }

    fn set_overlay(app: &mut App, overlay: InGameOverlay) {
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(overlay);
        app.update();
    }

    /// The stacks lying in the world and the stack on the pointer.
    fn lying_and_held(app: &App) -> (Vec<ItemStack>, Option<ItemStack>) {
        let lying = app.world().resource::<Floor>().items.iter();
        (
            lying.map(|item| item.stack.clone()).collect(),
            app.own::<HeldStack>().0.clone(),
        )
    }

    #[test]
    fn the_stack_on_the_pointer_is_dropped_when_the_inventory_closes() {
        // specification/ITEMS.md, The inventory screen: an item still held
        // on the pointer when the screen closes is dropped into the world.
        let mut app = screen_open_holding(Some(ItemStack::new(DIRT, 7)));
        set_overlay(&mut app, InGameOverlay::None);
        assert_eq!(lying_and_held(&app), (vec![ItemStack::new(DIRT, 7)], None));
        let item = &app.world().resource::<Floor>().items[0];
        assert_eq!(item.position, standing().feet, "at the player's feet");
        assert!(!item.can_pick_up, "as an item the player drops");
    }

    #[test]
    fn the_stack_on_the_pointer_is_dropped_when_the_chest_screen_closes() {
        // specification/ITEMS.md, The inventory screen: an item still held
        // on the pointer when the screen closes is dropped into the world.
        let mut app = screen_open_holding(None);
        set_overlay(&mut app, InGameOverlay::None);
        set_overlay(&mut app, InGameOverlay::Chest);
        app.give(HeldStack(Some(ItemStack::new(DIRT, 7))));
        set_overlay(&mut app, InGameOverlay::None);
        assert_eq!(lying_and_held(&app), (vec![ItemStack::new(DIRT, 7)], None));
    }

    /// `inventory` with `stack` put into its crafting grid slot `slot`.
    fn with_in_grid(mut inventory: Inventory, slot: usize, stack: ItemStack) -> Inventory {
        let mut held = Some(stack);
        inventory.click(
            Slot::Craft(slot),
            &mut held,
            MouseButton::Left,
            GameMode::Survival,
        );
        inventory
    }

    /// How many items of the kind `id` the hotbar and the grid hold.
    fn items_of(inventory: &Inventory, id: &str) -> u32 {
        let slots = inventory.hotbar().iter().chain(inventory.grid().iter());
        slots
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| s.count)
            .sum()
    }

    #[test]
    fn closing_the_inventory_puts_the_items_of_the_crafting_grid_back() {
        // game-mechanics/RECIPES.md, Recipes: grids: items left in the grid
        // when the screen closes go back into the inventory.
        let mut app = screen_open_holding(None);
        let inventory = with_in_grid(Inventory::default(), 0, ItemStack::new(DIRT, 3));
        app.give(with_in_grid(inventory, 3, ItemStack::new(SAND, 2)));
        set_overlay(&mut app, InGameOverlay::None);
        let inventory = app.own::<Inventory>();
        assert_eq!(
            (items_of(inventory, DIRT), items_of(inventory, SAND)),
            (3, 2)
        );
        assert_eq!(inventory.get(Slot::Craft(0)), None, "taken out of the grid");
        assert_eq!(lying_and_held(&app), (vec![], None), "nothing dropped");
    }

    #[test]
    fn items_of_the_crafting_grid_with_no_room_are_dropped_when_the_inventory_closes() {
        // game-mechanics/RECIPES.md, Recipes: grids: items with no room in
        // the inventory are dropped into the world.
        let mut app = screen_open_holding(None);
        let full = holding(SAND, STACK_LIMIT * 36);
        app.give(with_in_grid(full, 2, ItemStack::new(DIRT, 3)));
        set_overlay(&mut app, InGameOverlay::None);
        assert_eq!(lying_and_held(&app), (vec![ItemStack::new(DIRT, 3)], None));
        let item = &app.world().resource::<Floor>().items[0];
        assert_eq!(item.position, standing().feet, "at the player's feet");
        assert_eq!(
            app.own::<Inventory>().get(Slot::Craft(2)),
            None,
            "taken out of the grid"
        );
    }

    /// A world with an empty inventory and the workbench screen open, the
    /// pointer carrying `held`.
    fn workbench_open_holding(held: Option<ItemStack>) -> App {
        let mut app = screen_open_holding(None);
        app.give(Inventory::default());
        set_overlay(&mut app, InGameOverlay::None);
        set_overlay(&mut app, InGameOverlay::Workbench);
        app.own_mut::<HeldStack>().0 = held;
        app
    }

    #[test]
    fn the_workbench_screen_opens_with_a_3_by_3_grid() {
        // game-mechanics/RECIPES.md, Recipes: grids: the workbench grid is 3
        // by 3 slots, so its ninth slot takes a stack.
        let mut app = workbench_open_holding(None);
        let mut held = Some(ItemStack::new(DIRT, 3));
        let mut inventory = app.own_mut::<Inventory>();
        inventory.click(
            Slot::Craft(8),
            &mut held,
            MouseButton::Left,
            GameMode::Survival,
        );
        assert_eq!(held, None, "the ninth slot took the stack");
    }

    #[test]
    fn reopening_the_workbench_shows_an_empty_grid() {
        // specification/RECIPES.md, Crafting: closing the workbench screen
        // takes every item out of its grid, into the inventory or the world,
        // so the grid is empty when the screen opens again (issue #159).
        let mut app = workbench_open_holding(None);
        let inventory = app.own::<Inventory>().clone();
        app.give(with_in_grid(inventory, 0, ItemStack::new(DIRT, 3)));
        set_overlay(&mut app, InGameOverlay::None);
        set_overlay(&mut app, InGameOverlay::Workbench);
        let inventory = app.own::<Inventory>();
        let left: Vec<_> = (0..9)
            .filter_map(|slot| inventory.get(Slot::Craft(slot)))
            .collect();
        assert_eq!(left, Vec::<&ItemStack>::new(), "no item in the grid");
    }

    #[test]
    fn the_drop_key_does_nothing_while_the_player_sleeps() {
        // specification/PLAYER.md, Sleeping: the fade is all there is.
        let mut app = screen_open_with(None, |app| {
            let mut inventory = Inventory::default();
            inventory.add(&ItemStack::new(DIRT, 7));
            app.give(inventory);
        });
        let mut press = |overlay| {
            set_overlay(&mut app, overlay);
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(DROP_KEY);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset(DROP_KEY);
            app.update();
            lying_and_held(&app).0.len()
        };
        assert_eq!(press(InGameOverlay::Sleep), 0);
        assert_eq!(press(InGameOverlay::Inventory), 1, "the key works");
    }

    #[test]
    fn d_pad_down_drops_one_item_in_play_and_none_on_a_screen() {
        // specification/CONTROLS.md, Default layout: d-pad down drops one item
        // from the selected hotbar slot; on a screen with slots the d-pad
        // moves from slot to slot.
        use crate::controls::simulated;
        let mut app = screen_open_with(None, |app| {
            let mut inventory = Inventory::default();
            inventory.add(&ItemStack::new(DIRT, 7));
            app.give(inventory);
        });
        let pad = simulated::connect(&mut app);
        simulated::tap(&mut app, pad, GamepadButton::DPadDown);
        assert_eq!(lying_and_held(&app).0, vec![], "none on the screen");
        set_overlay(&mut app, InGameOverlay::None);
        simulated::tap(&mut app, pad, GamepadButton::DPadDown);
        assert_eq!(lying_and_held(&app).0, vec![ItemStack::new(DIRT, 1)]);
    }

    // specification/MULTIPLAYER.md, Playing together: players write in the message area.
    #[test]
    fn a_letter_typed_into_the_message_area_drops_nothing() {
        let mut app = screen_open_with(None, |app| {
            let mut inventory = Inventory::default();
            inventory.add(&ItemStack::new(DIRT, 7));
            app.give(inventory);
        });
        for (screen, dropped) in [(InGameOverlay::Messages, 0), (InGameOverlay::Inventory, 1)] {
            set_overlay(&mut app, screen);
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(DROP_KEY);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            app.update();
            assert_eq!(lying_and_held(&app).0.len(), dropped, "{screen:?}");
        }
    }

    #[test]
    fn a_mouse_button_that_drops_in_play_stays_a_click_on_a_screen() {
        // specification/CONTROLS.md, Changing the keys: the mouse buttons of the
        // screens with slots are fixed.
        use crate::controls::{bindings, simulated};
        let mut app = screen_open_with(None, |app| {
            let mut inventory = Inventory::default();
            inventory.add(&ItemStack::new(DIRT, 7));
            app.give(inventory);
        });
        simulated::connect(&mut app);
        let right = bindings::Trigger::Mouse(MouseButton::Right);
        let mut bindings = app.world_mut().resource_mut::<bindings::Bindings>();
        bindings.give_trigger(Action::Drop, right, None);
        let click = |app: &mut App| {
            for held in [true, false] {
                simulated::set_mouse_button(app, MouseButton::Right, held);
                app.update();
            }
        };
        click(&mut app);
        assert_eq!(lying_and_held(&app).0, vec![], "none on the screen");
        set_overlay(&mut app, InGameOverlay::None);
        click(&mut app);
        assert_eq!(lying_and_held(&app).0, vec![ItemStack::new(DIRT, 1)]);
    }

    #[test]
    fn an_item_disappears_once_it_has_lain_its_time() {
        // game-mechanics/MISC.md, Items on the ground: an item nobody picks
        // up disappears after its time, counted in ticks.
        let mut items = vec![lying(ItemStack::new(DIRT, 1), beside_body(5.0))];
        for _ in 1..active().carrying().item_lies {
            age(&mut items);
        }
        assert_eq!(items.len(), 1, "still there one tick before its time");
        age(&mut items);
        assert!(items.is_empty(), "gone once it has lain its time");
    }

    #[test]
    fn items_on_the_ground_disappear_in_the_game_tick() {
        // game-mechanics/MISC.md, Items on the ground: the time counts in the
        // game tick, so the items of the world disappear there.
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        let mut world = Floor::default();
        world.put_item(beside_body(5.0), ItemStack::new(DIRT, 1), true);
        world.items[0].ticks_lying = active().carrying().item_lies - 1;
        app.insert_resource(world);
        app.add_message::<PlayerDid>();
        app.give(standing());
        assert!(app.world_mut().run_system_once(tick_items::<Floor>).is_ok());
        assert!(app.world().resource::<Floor>().items.is_empty());
    }

    /// A world in play with the inventory `inventory`, the player standing
    /// on the ground, no screen open.
    fn playing_with(inventory: Inventory) -> App {
        let mut app = screen_open_holding(None);
        set_overlay(&mut app, InGameOverlay::None);
        app.give(inventory);
        app
    }

    #[test]
    fn what_an_action_leaves_over_lies_at_the_players_feet() {
        // No spec says where new tools go that lose their place beside a worn
        // one while no slot is free; items are never lost.
        let mut app = playing_with(Inventory::default());
        let left = ItemStack::new(DIRT, 4);
        let player = app.own_entity();
        app.world_mut().write_message(DropAtFeet {
            player,
            stack: left.clone(),
        });
        app.update();
        let (lying, _) = lying_and_held(&app);
        assert_eq!(lying, vec![left]);
    }

    #[test]
    fn dying_drops_every_item_of_the_hotbar_and_the_inventory() {
        // specification/PLAYER.md, Death and return: when the player dies,
        // they drop all their items.
        let mut inventory = holding(DIRT, STACK_LIMIT * 10);
        inventory.add(&ItemStack::new(SAND, 5));
        let mut app = playing_with(inventory);
        set_overlay(&mut app, InGameOverlay::Death);
        let lying = app.world().resource::<Floor>().items.iter();
        let dirt: u32 = lying
            .filter(|i| i.stack.id == DIRT)
            .map(|i| i.stack.count)
            .sum();
        assert_eq!(dirt, STACK_LIMIT * 10, "every dirt item, grid included");
        let inventory = app.own::<Inventory>();
        assert_eq!(
            (items_of(inventory, DIRT), items_of(inventory, SAND)),
            (0, 0),
            "nothing is left in the inventory"
        );
    }

    #[test]
    fn the_script_decides_what_becomes_of_the_items_of_the_dead() {
        // AGENTS.md rules 28 and 62. The broken script comes last: no spec says
        // what holds then, and items are never lost.
        for (script, lies, at_once) in [
            (
                "function dies() return { drops = true, at_once = true } end",
                1,
                true,
            ),
            (
                "function dies() return { drops = true, at_once = false } end",
                1,
                false,
            ),
            (
                "function dies() return { drops = false, at_once = true } end",
                0,
                false,
            ),
            ("this is not lua", 0, false),
        ] {
            let mut app = playing_with(holding(DIRT, 3));
            app.world_mut().insert_non_send(ReturningScript::of(script));
            set_overlay(&mut app, InGameOverlay::Death);
            let items = &app.world().resource::<Floor>().items;
            assert_eq!(items.len(), lies, "{script}");
            assert_eq!(
                items.iter().any(|item| item.can_pick_up),
                at_once,
                "{script}"
            );
            let kept = items_of(app.own::<Inventory>(), DIRT);
            assert_eq!(kept, if lies > 0 { 0 } else { 3 }, "{script}");
        }
    }

    #[test]
    fn dying_drops_each_stack_where_the_player_died() {
        // specification/ITEMS.md: the player drops their items where they
        // died.
        let mut app = playing_with(holding(DIRT, 3));
        set_overlay(&mut app, InGameOverlay::Death);
        let items = &app.world().resource::<Floor>().items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].position, standing().feet);
    }

    #[test]
    fn dying_with_a_screen_open_also_drops_the_crafting_grid_and_the_pointer() {
        // specification/PLAYER.md, Death and return: all their items, also
        // those in the crafting grid and on the pointer.
        let mut app = screen_open_holding(Some(ItemStack::new(SAND, 4)));
        let inventory = with_in_grid(holding(DIRT, 2), 1, ItemStack::new(DIRT, 6));
        app.give(inventory);
        set_overlay(&mut app, InGameOverlay::Death);
        let (lying, held) = lying_and_held(&app);
        let dirt: u32 = lying.iter().filter(|s| s.id == DIRT).map(|s| s.count).sum();
        let sand: u32 = lying.iter().filter(|s| s.id == SAND).map(|s| s.count).sum();
        assert_eq!((dirt, sand, held), (8, 4, None));
        let inventory = app.own::<Inventory>();
        assert_eq!(inventory.get(Slot::Craft(1)), None, "the grid is empty");
    }

    #[test]
    fn the_dead_player_picks_nothing_up() {
        // specification/PLAYER.md, Death and return: the items are dropped
        // where the player died, so the dead player does not take them back.
        use bevy::ecs::system::RunSystemOnce;
        let mut app = playing_with(holding(DIRT, 3));
        set_overlay(&mut app, InGameOverlay::Death);
        assert!(app.world_mut().run_system_once(tick_items::<Floor>).is_ok());
        let (lying, _) = lying_and_held(&app);
        assert_eq!(lying, vec![ItemStack::new(DIRT, 3)]);
    }

    #[test]
    fn taking_all_takes_every_item_and_leaves_none() {
        // specification/PLAYER.md, Death and return: all their items. A
        // property over inventories with up to 40 stacks added and up to
        // four stacks in the crafting grid.
        for stacks in 0..=40u32 {
            for in_grid in 0..=4usize {
                let mut inventory = Inventory::default();
                for n in 0..stacks {
                    inventory.add(&ItemStack::new(DIRT, 1 + n % STACK_LIMIT));
                }
                for slot in 0..in_grid {
                    let stack = ItemStack::new(SAND, 1 + slot as u32);
                    inventory = with_in_grid(inventory, slot, stack);
                }
                let before = (
                    items_of(&inventory, DIRT),
                    (1..=in_grid as u32).sum::<u32>(),
                );
                let taken = inventory.take_all();
                let dirt: u32 = taken.iter().filter(|s| s.id == DIRT).map(|s| s.count).sum();
                let sand: u32 = taken.iter().filter(|s| s.id == SAND).map(|s| s.count).sum();
                assert_eq!(
                    (dirt, sand),
                    before,
                    "{stacks} stacks, {in_grid} in the grid"
                );
                assert_eq!(inventory.take_all(), vec![], "nothing is left");
            }
        }
    }

    #[test]
    fn an_item_comes_to_rest_on_the_part_of_a_stair_under_it() {
        // specification/ITEMS.md: it falls to the ground below;
        // game-mechanics/BLOCKS.md, Blocks: shapes: a stair is half a block
        // high on the half it faces and a block high on the other.
        let stair = IVec3::new(0, GROUND + 1, 0);
        let facing = crate::blocks::kinds::stairs::Facing::West;
        let blocks = |pos: IVec3| {
            if pos == stair {
                Collision::Stairs { facing }
            } else {
                floor_collision(pos)
            }
        };
        for (x, height) in [(0.25, 0.5), (0.75, 1.0)] {
            let start = Vec3::new(x, GROUND as f32 + 6.0, 0.5);
            let mut item = lying(ItemStack::new(DIRT, 1), start);
            for _ in 0..100 {
                fall(&mut item, blocks, |_| true);
            }
            assert_eq!(item.position.y, stair.y as f32 + height, "at x {x}");
        }
    }
}

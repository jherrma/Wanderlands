//! Eating: the player holds food in hand and keeps the right mouse button
//! or the left trigger down; after a short moment one food item is used up, the hunger bar fills
//! by that food's hunger points and saturation grows by the same amount
//! (`specification/FOOD-AND-HUNGER.md`, Eating; `game-mechanics/FOOD.md`,
//! Food). Letting go of the button or changing the item in hand stops eating
//! with nothing used up. A player whose bar is full cannot start eating, and
//! one who still holds the button when an item is eaten goes on with the
//! next item of the stack. A right click that uses the pointed block or
//! plants the food in hand eats nothing ([`super::placing`]). Some raw food
//! may poison the player who ate it ([`super::poisoning`]). How long eating
//! takes, who can start to eat and what food gives is in the script
//! `data/scripts/core/hunger.lua` ([`HungerScript`]).
//!
//! While the player eats, a bite sounds every few ticks, as the player's own
//! sound (`specification/SOUND.md`, Goals). What the player sees while eating
//! is in [`crate::hud::eating_view`].

use bevy::ecs::query::ROQueryItem;
use bevy::prelude::*;

use super::hunger::PlayerHunger;
use super::input::PlayerInput;
use super::poisoning::Poisoning;
use super::screens::OpenScreen;
use super::using::Using;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::food::food;
use crate::inventory::Inventory;
use crate::messages::MessageLog;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::scripting::hunger::HungerScript;
use crate::scripting::poisoning::PoisoningScript;
use crate::scripting::stopped::answer;
use crate::world::streaming::MadeWorld;

/// The ticks between two bites while the player eats
/// (`game-mechanics/SOUND.md`, Reach and timing). The first bite is on the
/// first tick, as the first tap of digging is (`crate::sound::blocks`).
pub const BITE_TICKS: u32 = 4;

/// A player who is eating: the hotbar slot and the food being eaten, the
/// ticks eaten so far, and those it takes.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Eating {
    pub slot: usize,
    pub id: String,
    pub ticks: u32,
    pub lasts: u32,
}

impl Eating {
    /// Eating of the item in hand of `inventory`, or `None` when it is not
    /// food that can be eaten or the bar of `hunger` is full.
    fn start(
        inventory: &Inventory,
        hunger: &PlayerHunger,
        script: &mut HungerScript,
        messages: &mut Option<ResMut<MessageLog>>,
    ) -> Option<Self> {
        let held = inventory.item_in_hand()?;
        hunger_points(&held.id)?;
        let lasts = answer(script.eating_lasts(hunger.points), messages)??;
        Some(Self {
            slot: inventory.selected(),
            id: held.id.clone(),
            ticks: 0,
            lasts,
        })
    }

    /// The ticks left until it is eaten.
    pub(crate) fn left(&self) -> u32 {
        self.lasts.saturating_sub(self.ticks)
    }

    /// Eating what is in hand of `inventory` for `left` more ticks, as the game says
    /// whose world it is. `before` is what the player ate a tick ago.
    pub(crate) fn told(left: u32, inventory: &Inventory, before: Option<&Self>) -> Option<Self> {
        let held = inventory.item_in_hand()?;
        let lasts = before.map_or(left, |before| before.lasts.max(left));
        Some(Self {
            slot: inventory.selected(),
            id: held.id.clone(),
            ticks: lasts - left,
            lasts,
        })
    }

    /// Whether the food being eaten is still in hand of `inventory`.
    fn still_in_hand(&self, inventory: &Inventory) -> bool {
        inventory.selected() == self.slot
            && inventory
                .item_in_hand()
                .is_some_and(|held| held.id == self.id)
    }
}

/// What one tick of eating reads and changes of a player who eats.
type Eater = (
    Entity,
    (&'static PlayerInput, &'static OpenScreen),
    &'static mut Inventory,
    &'static mut PlayerHunger,
    &'static mut Eating,
    Option<&'static mut Poisoning>,
    Option<&'static Health>,
);

/// The hunger points eating `id` gives, or `None` if it cannot be eaten.
fn hunger_points(id: &str) -> Option<u32> {
    food(id).map(|food| food.hunger)
}

/// Starts eating when a player uses in this frame ([`Using`]) with food in
/// hand and the bar is not full; a press starts from the beginning also when a
/// release and this press both came since the last tick. It runs after placing,
/// which says when it used the pointed block, planted the food, or used
/// bonemeal on a crop or a sapling.
pub(super) fn start_eating(
    players: Query<Starting>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut commands: Commands,
) {
    for player in &players {
        start(player, &mut script, &mut messages, &mut commands);
    }
}

/// [`start_eating`] for one player alone.
pub(crate) fn start_eating_for(
    In(player): In<Entity>,
    players: Query<Starting>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut commands: Commands,
) {
    if let Ok(player) = players.get(player) {
        start(player, &mut script, &mut messages, &mut commands);
    }
}

/// What starting to eat reads of a player.
type Starting = (
    Entity,
    &'static Using,
    &'static Inventory,
    &'static PlayerHunger,
    Has<Eating>,
);

fn start(
    (player, using, inventory, hunger, eats): ROQueryItem<Starting>,
    script: &mut HungerScript,
    messages: &mut Option<ResMut<MessageLog>>,
    commands: &mut Commands,
) {
    // Holding on does not start over what is being eaten.
    if !using.now() || !using.may_eat() || (eats && using.repeated()) {
        return;
    }
    if let Some(eating) = Eating::start(inventory, hunger, script, messages) {
        commands.entity(player).insert(eating);
    }
}

/// One tick of eating. Eating stops, with nothing used up, when the button
/// is up, an in-game screen is open or the food is no longer in
/// hand. A bite sounds on every `BITE_TICKS`th tick, counted from the eating
/// ticks, so that none is lost when several ticks run in one frame. On the
/// last tick one item is used up, the bar and saturation fill, and food that
/// can poison may do so, drawn from the seed of the world (without a world
/// there is no seed, so nothing poisons), but not while nothing can hurt a
/// player who just returned after death (`specification/PLAYER.md`, Death and
/// return); while the button is still held, eating starts again at once with
/// the next item, until the bar is full or the stack runs out.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn eat(
    world: Option<Res<MadeWorld>>,
    mut players: Query<Eater>,
    mut script: NonSendMut<HungerScript>,
    mut poison: NonSendMut<PoisoningScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut events: MessageWriter<PlayerDid>,
    mut commands: Commands,
) {
    for (player, (input, open), mut inventory, mut hunger, mut eating, poisoning, health) in
        &mut players
    {
        let held = input.pressed(Action::Use) && open.acts();
        if !held || !eating.still_in_hand(&inventory) {
            commands.entity(player).remove::<Eating>();
            continue;
        }
        if eating.ticks.is_multiple_of(BITE_TICKS) {
            events.write(PlayerDid {
                player,
                event: PlayerEvent::Bite,
            });
        }
        eating.ticks += 1;
        if eating.ticks < eating.lasts {
            continue;
        }
        let fed = hunger_points(&eating.id)
            .and_then(|points| answer(script.eat(*hunger, points), &mut messages));
        if let Some(fed) = fed
            && inventory.take_selected(false).is_some()
        {
            // An empty bar that fills ends starving at once.
            *hunger = PlayerHunger { starving: 0, ..fed };
            if let (Some(mut poisoning), Some(world)) = (poisoning, world.as_deref())
                && food(&eating.id).is_some_and(|food| food.can_poison)
                && !health.is_some_and(Health::is_safe)
            {
                poisoning.risk(world.seed(), &mut poison, &mut messages);
            }
        }
        match Eating::start(&inventory, &hunger, &mut script, &mut messages) {
            Some(next) => *eating = next,
            None => {
                commands.entity(player).remove::<Eating>();
            }
        }
    }
}

/// What eating one item takes, for tests: 1.6 seconds (`game-mechanics/FOOD.md`,
/// Food).
#[cfg(test)]
pub(crate) const EATING_TICKS: u32 = 32;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::local::OwnInputPlugin;
    use crate::player::testing::OwnPlayer;
    use crate::scripting::each_world::ScriptsOfEachWorld;

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::app_state::{AppState, InGameOverlay, PauseState, playing};
    use crate::food::{
        BREAD_ID, COOKED_PORK_ID, EGG_ID, FISH_ID, RAW_BEEF_ID, RAW_CHICKEN_ID, RAW_MUTTON_ID,
        RAW_PORK_ID,
    };
    use crate::inventory::HOTBAR_SLOTS;
    use crate::items::stack::ItemStack;
    use crate::player::hunger::MAX_HUNGER;
    use crate::player::poisoning::meals_before;
    use crate::player::using;
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use crate::worldgen::WorldSeed;

    /// The seed of the world whose food may poison.
    const SEED: WorldSeed = WorldSeed::chosen(54);

    /// Bread fills the bar by 5 (`game-mechanics/FOOD.md`, Food: values).
    const BREAD_POINTS: u32 = 5;

    /// Game ticks that have run.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// The bites heard so far, counted the way they are read elsewhere: once
    /// a frame, from all the ticks of that frame.
    #[derive(Resource, Default)]
    struct Bites(u32);

    fn count_bites(mut sounds: MessageReader<PlayerDid>, mut bites: ResMut<Bites>) {
        bites.0 += sounds
            .read()
            .filter(|did| did.event == PlayerEvent::Bite)
            .count() as u32;
    }

    /// An app in play with one player whose bar holds `points` and
    /// saturation `saturation`, with `stack` in hotbar slot 0, in hand, and
    /// slot 1 empty. One update is one tick.
    fn app_holding(points: u32, saturation: u32, stack: ItemStack) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Ticks>()
            .init_resource::<Bites>()
            .init_script::<HungerScript>()
            .init_script::<PoisoningScript>()
            .add_message::<PlayerDid>()
            .add_plugins(OwnInputPlugin)
            .add_systems(
                FixedUpdate,
                (count_tick, eat.run_if(playing), using::count_use_ticks).chain(),
            )
            .add_systems(
                Update,
                (
                    (using::note_use, start_eating).chain().run_if(playing),
                    count_bites,
                )
                    .chain(),
            );
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        hotbar[0] = Some(stack);
        let hunger = PlayerHunger {
            points,
            saturation,
            ..PlayerHunger::default()
        };
        app.give((
            PlayerInput::default(),
            Using::default(),
            OpenScreen::default(),
            Inventory::from_slots(hotbar, Default::default(), 0),
            hunger,
        ));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// Presses the right mouse button and keeps it held: the update of the
    /// press starts eating, and the ticks after it count.
    fn press_right(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
    }

    fn release_right(app: &mut App) {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Right);
        mouse.clear();
    }

    fn run_ticks(app: &mut App, ticks: u32) {
        let start = app.world().resource::<Ticks>().0;
        while app.world().resource::<Ticks>().0 - start < ticks {
            app.update();
        }
        assert_eq!(app.world().resource::<Ticks>().0 - start, ticks);
    }

    fn hunger_of(app: &mut App) -> PlayerHunger {
        let mut players = app.world_mut().query::<&PlayerHunger>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    /// How many items hotbar slot 0 holds.
    fn left_in_hand_slot(app: &App) -> u32 {
        app.own::<Inventory>().hotbar()[0]
            .as_ref()
            .map_or(0, |stack| stack.count)
    }

    fn bites_of(app: &App) -> u32 {
        app.world().resource::<Bites>().0
    }

    fn select(app: &mut App, slot: usize) {
        assert!(app.own_mut::<Inventory>().select(slot));
    }

    #[test]
    fn a_bite_sounds_every_4_ticks_from_the_first_tick_of_eating() {
        // game-mechanics/SOUND.md, Reach and timing: while the player eats,
        // a bite plays every 4 ticks, the first on the first tick, as the
        // taps of digging do (12 ticks of digging give 3 taps). So one eat
        // of 32 ticks has 8 bites, after 1, 5, 9, ... ticks.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        for tick in 1..=EATING_TICKS {
            run_ticks(&mut app, 1);
            assert_eq!(
                bites_of(&app),
                tick.div_ceil(4),
                "after {tick} ticks of eating"
            );
        }
        assert_eq!(bites_of(&app), 8, "one full eat");
    }

    #[test]
    fn no_bite_is_lost_when_several_ticks_run_in_one_frame() {
        // game-mechanics/SOUND.md, Reach and timing: a bite every 4 ticks,
        // however the ticks fall into frames. 8 ticks a frame hold two bites.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(TICK * 8);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK * 8));
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(bites_of(&app), 8);
    }

    #[test]
    fn no_bite_sounds_when_nothing_is_eaten() {
        // specification/FOOD-AND-HUNGER.md, Eating: a player whose bar is
        // full cannot eat, so there is nothing to bite.
        let mut app = app_holding(MAX_HUNGER, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(bites_of(&app), 0);
    }

    #[test]
    fn no_bite_sounds_after_letting_go() {
        // specification/FOOD-AND-HUNGER.md, Eating: letting go stops eating,
        // and the bites stop with it.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, 6);
        assert_eq!(bites_of(&app), 2, "bites at the 1st and 5th tick");
        release_right(&mut app);
        run_ticks(&mut app, 20);
        assert_eq!(bites_of(&app), 2);
    }

    #[test]
    fn eating_one_item_takes_32_ticks() {
        // game-mechanics/FOOD.md, Food: eating takes 1.6 seconds (32 ticks).
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS - 1);
        assert_eq!(left_in_hand_slot(&app), 3, "nothing eaten before the end");
        assert_eq!(hunger_of(&mut app).points, 10);
        run_ticks(&mut app, 1);
        assert_eq!(left_in_hand_slot(&app), 2, "one item used up at the end");
    }

    #[test]
    fn eating_fills_the_bar_by_the_food_s_hunger_points() {
        // specification/FOOD-AND-HUNGER.md, Eating.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(hunger_of(&mut app).points, 10 + BREAD_POINTS);
    }

    #[test]
    fn eating_adds_saturation_equal_to_the_food_s_hunger_points() {
        // specification/FOOD-AND-HUNGER.md, Eating; game-mechanics/FOOD.md,
        // Food: saturation.
        let mut app = app_holding(10, 2, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(hunger_of(&mut app).saturation, 2 + BREAD_POINTS);
    }

    #[test]
    fn letting_go_before_the_end_uses_up_nothing() {
        // specification/FOOD-AND-HUNGER.md, Eating: letting go of the use
        // action stops eating; nothing is used up and the bar does not
        // change. Pressing again starts from the beginning.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS - 1);
        release_right(&mut app);
        run_ticks(&mut app, 1);
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS - 1);
        assert_eq!(left_in_hand_slot(&app), 3);
        assert_eq!(hunger_of(&mut app).points, 10);
    }

    #[test]
    fn letting_go_and_pressing_again_between_two_ticks_starts_anew() {
        // specification/FOOD-AND-HUNGER.md, Eating: letting go stops eating
        // with nothing used up, so a new press eats for the full time again.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS / 2);
        release_right(&mut app);
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS - 1);
        assert_eq!(left_in_hand_slot(&app), 3, "the old ticks do not count");
    }

    #[test]
    fn changing_the_item_in_hand_stops_eating() {
        // specification/FOOD-AND-HUNGER.md, Eating: changing the item in hand
        // stops eating, with nothing used up, even when the food comes back
        // into hand with the button still held.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS / 2);
        select(&mut app, 1);
        run_ticks(&mut app, 1);
        select(&mut app, 0);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 3);
        assert_eq!(hunger_of(&mut app).points, 10);
    }

    #[test]
    fn opening_a_screen_stops_eating() {
        // No source of truth: specification/FOOD-AND-HUNGER.md, Eating, does
        // not say what an open screen does to eating. The choice made here:
        // a screen such as the inventory takes the mouse for its own slots,
        // so eating stops as if the button had been let go.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS / 2);
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Inventory);
        run_ticks(&mut app, 1);
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::None);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 3);
    }

    #[test]
    fn a_full_bar_cannot_start_eating() {
        // specification/FOOD-AND-HUNGER.md, Eating.
        let mut app = app_holding(MAX_HUNGER, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, 2 * EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 3);
        assert_eq!(hunger_of(&mut app).saturation, 0);
    }

    #[test]
    fn food_beyond_a_full_bar_is_lost() {
        // specification/FOOD-AND-HUNGER.md, Eating: the bar fills to full and
        // the rest of the hunger points is lost.
        let mut app = app_holding(MAX_HUNGER - 2, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(hunger_of(&mut app).points, MAX_HUNGER);
    }

    #[test]
    fn saturation_grows_by_the_full_amount_when_the_bar_overflows() {
        // specification/FOOD-AND-HUNGER.md, Eating: saturation grows by the
        // food's full amount, also where the bar takes only part of it.
        let mut app = app_holding(MAX_HUNGER - 2, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(hunger_of(&mut app).saturation, BREAD_POINTS);
    }

    #[test]
    fn saturation_never_grows_above_10() {
        // game-mechanics/FOOD.md, Food: saturation, never above 10.
        let mut app = app_holding(10, 8, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(hunger_of(&mut app).saturation, 10);
    }

    #[test]
    fn holding_on_eats_the_next_item_of_the_stack() {
        // specification/FOOD-AND-HUNGER.md, Eating: still holding the use
        // action with the bar not full, eating starts again at once with the
        // next item, until the stack runs out.
        let mut app = app_holding(4, 0, ItemStack::new(BREAD_ID, 2));
        press_right(&mut app);
        run_ticks(&mut app, 2 * EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 0);
        assert_eq!(hunger_of(&mut app).points, 4 + 2 * BREAD_POINTS);
    }

    #[test]
    fn holding_on_stops_when_the_bar_is_full() {
        // specification/FOOD-AND-HUNGER.md, Eating: eating again goes on
        // until the bar is full. 12 + 5 is 17, + 5 fills the bar; the third
        // loaf stays.
        let mut app = app_holding(12, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, 4 * EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 1);
    }

    #[test]
    fn what_cannot_be_eaten_is_not_eaten() {
        // specification/FOOD-AND-HUNGER.md, Boiled egg: a raw egg cannot be
        // eaten.
        let mut app = app_holding(10, 0, ItemStack::new(EGG_ID, 3));
        press_right(&mut app);
        run_ticks(&mut app, 2 * EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 3);
    }

    /// Whether a player of the world of `SEED` is poisoned right after eating
    /// one `food`, having eaten `meals` that can poison before.
    fn poisoned_by(food: &str, meals: u32) -> bool {
        poisoned_with(Health::of(20.0), food, meals)
    }

    /// [`poisoned_by`] for a player with this `health`.
    fn poisoned_with(health: Health, food: &str, meals: u32) -> bool {
        let mut app = app_holding(4, 0, ItemStack::new(food, 1));
        app.insert_resource(MadeWorld::new(SEED));
        let mut players = app
            .world_mut()
            .query_filtered::<Entity, With<PlayerHunger>>();
        let found: Vec<_> = players.iter(app.world()).collect();
        assert_eq!(found.len(), 1, "one player");
        let player = found[0];
        app.world_mut()
            .entity_mut(player)
            .insert((Poisoning { left: 0, meals }, health));
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        assert_eq!(left_in_hand_slot(&app), 0, "{food} is eaten");
        app.world()
            .get::<Poisoning>(player)
            .is_some_and(|poisoning| poisoning.left > 0)
    }

    #[test]
    fn raw_pork_chicken_mutton_and_fish_poison_by_chance_and_other_food_never() {
        // specification/FOOD-AND-HUNGER.md, Poisoning.
        let (bad, good) = (meals_before(SEED, true), meals_before(SEED, false));
        assert!(bad.is_some() && good.is_some(), "both outcomes occur");
        let (bad, good) = (bad.unwrap_or_default(), good.unwrap_or_default());
        for id in [RAW_PORK_ID, RAW_CHICKEN_ID, RAW_MUTTON_ID, FISH_ID] {
            assert!(poisoned_by(id, bad), "{id} on an unlucky draw");
            assert!(!poisoned_by(id, good), "{id} on a lucky draw");
        }
        for id in [RAW_BEEF_ID, COOKED_PORK_ID, BREAD_ID] {
            assert!(!poisoned_by(id, bad), "{id} never poisons");
        }
    }

    #[test]
    fn a_player_who_just_returned_is_not_poisoned() {
        // specification/PLAYER.md, Death and return: in the time in which
        // nothing can hurt the player, they also cannot be poisoned.
        let bad = meals_before(SEED, true).unwrap_or_default();
        let safe = Health::of(20.0).safe_for(1);
        assert!(!poisoned_with(safe, RAW_CHICKEN_ID, bad));
    }

    #[test]
    fn eating_ends_starving_at_once() {
        // specification/FOOD-AND-HUNGER.md, Eating: eating ends starving at
        // once, so the wait for the next hurt starts anew.
        let mut app = app_holding(0, 0, ItemStack::new(BREAD_ID, 1));
        let mut players = app.world_mut().query::<&mut PlayerHunger>();
        for mut hunger in players.iter_mut(app.world_mut()) {
            hunger.starving = 70;
        }
        press_right(&mut app);
        run_ticks(&mut app, EATING_TICKS);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.points, hunger.starving), (BREAD_POINTS, 0));
    }
}

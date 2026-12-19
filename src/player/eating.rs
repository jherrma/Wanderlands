//! Eating: the player holds food in hand and keeps the right mouse button
//! down; after a short moment one food item is used up, the hunger bar fills
//! by that food's hunger points and saturation grows by the same amount
//! (`specification/FOOD-AND-HUNGER.md`, Eating; `game-mechanics/FOOD.md`,
//! Food). Letting go of the button or changing the item in hand stops eating
//! with nothing used up. A player whose bar is full cannot start eating, and
//! one who still holds the button when an item is eaten goes on with the
//! next item of the stack. A right click that uses the pointed block or
//! plants the food in hand eats nothing ([`super::placing`]).
//!
//! While the player eats, a bite sounds every few ticks, as the player's own
//! sound (`specification/SOUND.md`, Goals). What the player sees while eating
//! is in [`crate::hud::eating_view`].

use bevy::prelude::*;

use super::hunger::{MAX_HUNGER, PlayerHunger};
use crate::app_state::{InGameOverlay, overlay_open};
use crate::food::{self, Hunger};
use crate::inventory::Inventory;
use crate::sound::play::PlayerSound;
use crate::tick::TICKS_PER_SECOND;

/// The ticks eating one food item takes: 1.6 seconds
/// (`game-mechanics/FOOD.md`, Food).
pub const EATING_TICKS: u32 = 8 * TICKS_PER_SECOND as u32 / 5;

/// The ticks between two bites while the player eats
/// (`game-mechanics/SOUND.md`, Reach and timing). The first bite is on the
/// first tick, as the first tap of digging is (`crate::sound::blocks`).
pub const BITE_TICKS: u32 = 4;

/// A player who is eating: the hotbar slot and the food being eaten, and
/// the ticks eaten so far.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Eating {
    pub slot: usize,
    pub id: String,
    pub ticks: u32,
}

impl Eating {
    /// Eating of the item in hand of `inventory`, or `None` when it is not
    /// food that can be eaten or the bar of `hunger` is full.
    fn start(inventory: &Inventory, hunger: &PlayerHunger) -> Option<Self> {
        let held = inventory.item_in_hand()?;
        hunger_points(&held.id)?;
        (hunger.points < MAX_HUNGER).then(|| Self {
            slot: inventory.selected(),
            id: held.id.clone(),
            ticks: 0,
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

/// The hunger points eating `id` gives, or `None` if it cannot be eaten.
fn hunger_points(id: &str) -> Option<u32> {
    match food::kind(id)?.hunger {
        Hunger::Fills(points) => Some(points),
        Hunger::NotEdible => None,
    }
}

/// Starts eating when the right mouse button is pressed with food in hand and
/// the bar is not full, from the beginning also when a release and this press
/// both came since the last tick. It runs after placing, which takes the press
/// away when it uses the pointed block or plants the food.
pub(super) fn start_eating(
    mouse: Res<ButtonInput<MouseButton>>,
    inventory: Option<Res<Inventory>>,
    players: Query<(Entity, &PlayerHunger)>,
    mut commands: Commands,
) {
    let Some(inventory) = inventory else {
        return;
    };
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }
    for (player, hunger) in &players {
        if let Some(eating) = Eating::start(&inventory, hunger) {
            commands.entity(player).insert(eating);
        }
    }
}

/// One tick of eating. Eating stops, with nothing used up, when the right
/// mouse button is up, an in-game screen is open or the food is no longer in
/// hand. A bite sounds on every `BITE_TICKS`th tick, counted from the eating
/// ticks, so that none is lost when several ticks run in one frame. On the
/// last tick one item is used up and the bar and saturation fill;
/// while the button is still held, eating starts again at once with the next
/// item, until the bar is full or the stack runs out.
pub(super) fn eat(
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    inventory: Option<ResMut<Inventory>>,
    mut players: Query<(Entity, &mut PlayerHunger, &mut Eating)>,
    mut sounds: MessageWriter<PlayerSound>,
    mut commands: Commands,
) {
    let held = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Right))
        && !overlay_open(overlay.as_deref());
    let mut inventory = inventory;
    for (player, mut hunger, mut eating) in &mut players {
        let Some(inventory) = inventory.as_deref_mut().filter(|_| held) else {
            commands.entity(player).remove::<Eating>();
            continue;
        };
        if !eating.still_in_hand(inventory) {
            commands.entity(player).remove::<Eating>();
            continue;
        }
        if eating.ticks.is_multiple_of(BITE_TICKS) {
            sounds.write(PlayerSound::Bite);
        }
        eating.ticks += 1;
        if eating.ticks < EATING_TICKS {
            continue;
        }
        if let Some(points) = hunger_points(&eating.id)
            && inventory.take_selected(false).is_some()
        {
            hunger.eat(points);
        }
        match Eating::start(inventory, &hunger) {
            Some(next) => *eating = next,
            None => {
                commands.entity(player).remove::<Eating>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::app_state::{AppState, PauseState, player_controls, playing};
    use crate::food::{BREAD_ID, EGG_ID};
    use crate::inventory::HOTBAR_SLOTS;
    use crate::items::stack::ItemStack;
    use crate::tick::TICK;

    /// Bread fills the bar by 5 (`game-mechanics/FOOD.md`, Food: values).
    const BREAD_POINTS: u32 = 5;

    /// Game ticks that have run.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// The bites heard so far, counted the way the sound area reads them: once
    /// a frame, from all the ticks of that frame.
    #[derive(Resource, Default)]
    struct Bites(u32);

    fn count_bites(mut sounds: MessageReader<PlayerSound>, mut bites: ResMut<Bites>) {
        bites.0 += sounds
            .read()
            .filter(|sound| **sound == PlayerSound::Bite)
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
            .add_message::<PlayerSound>()
            .add_systems(FixedUpdate, (count_tick, eat.run_if(playing)).chain())
            .add_systems(
                Update,
                (start_eating.run_if(player_controls), count_bites).chain(),
            );
        let mut hotbar: [Option<ItemStack>; HOTBAR_SLOTS] = Default::default();
        hotbar[0] = Some(stack);
        app.insert_resource(Inventory::from_slots(hotbar, Default::default(), 0));
        app.world_mut().spawn(PlayerHunger {
            points,
            saturation,
            ..PlayerHunger::default()
        });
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
        app.world().resource::<Inventory>().hotbar()[0]
            .as_ref()
            .map_or(0, |stack| stack.count)
    }

    fn bites_of(app: &App) -> u32 {
        app.world().resource::<Bites>().0
    }

    fn select(app: &mut App, slot: usize) {
        assert!(app.world_mut().resource_mut::<Inventory>().select(slot));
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
    fn the_bites_go_on_every_4_ticks_into_the_next_item() {
        // game-mechanics/SOUND.md, Reach and timing: a bite every 4 ticks
        // while the player eats. specification/FOOD-AND-HUNGER.md, Eating:
        // holding on eats the next item at once, so eating goes on and the
        // bites keep their beat: the last bite of the first loaf is after 29
        // ticks, the first of the second after 33.
        let mut app = app_holding(10, 0, ItemStack::new(BREAD_ID, 3));
        press_right(&mut app);
        for tick in 1..=2 * EATING_TICKS {
            run_ticks(&mut app, 1);
            assert_eq!(
                bites_of(&app),
                tick.div_ceil(4),
                "after {tick} ticks of eating"
            );
        }
        assert_eq!(left_in_hand_slot(&app), 1, "two loaves eaten");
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

    #[test]
    fn eating_ends_starving_at_once() {
        // specification/FOOD-AND-HUNGER.md, Eating: eating ends starving at
        // once, so the wait for the next hurt starts anew.
        let mut hunger = PlayerHunger {
            points: 0,
            starving: 70,
            ..PlayerHunger::default()
        };
        hunger.eat(BREAD_POINTS);
        assert_eq!(hunger.starving, 0);
    }
}

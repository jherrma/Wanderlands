//! The player: a body that walks and falls in the shown world, seen from its
//! eyes. This file adds the systems of the files below to the game.

pub mod air;
pub mod bonemeal;
pub mod breaking;
pub mod burning;
pub mod cursor;
pub mod death;
pub mod denial;
pub mod eating;
pub mod events;
pub mod eyes;
pub mod fall;
pub(crate) mod felling;
pub mod ground;
pub mod health;
pub mod hitting;
mod hold;
pub mod hunger;
pub mod input;
mod item_use;
pub mod lighter;
pub mod local;
pub mod movement;
pub mod placing;
pub mod pointing;
pub mod poisoning;
mod return_place;
pub mod screens;
pub mod sleeping;
pub mod spawn;
pub(crate) mod start_place;
#[cfg(test)]
pub(crate) mod testing;
pub mod treading;
pub mod username;
pub mod using;
pub mod view;
pub mod wear;

#[cfg(target_os = "macos")]
mod mac_mouse;

use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::{AppState, OpensOverlay, SharedWorld, moves_on, playing, rules_run_here};
use crate::blocks::open_screen::close_out_of_reach;
use crate::combat::burning::{Burning, PlayerBurns};
use crate::controls::Action;
use crate::day_night::{PlayTime, count_play_tick};
use crate::falling::hurt::Buried;
use crate::inventory::Inventory;
use crate::messages::MessageLog;
use crate::messages::ToldAway;
use crate::modes::{GameMode, WorldMode};
use crate::scripting::air::AirScript;
use crate::scripting::burning::BurningScript;
use crate::scripting::each_world::ScriptsOfEachWorld;
use crate::scripting::falls::FallsScript;
use crate::scripting::hunger::HungerScript;
use crate::scripting::poisoning::PoisoningScript;
use crate::scripting::returning::ReturningScript;
use crate::scripting::sleeping::SleepingScript;
use crate::scripting::stopped::answer;
use crate::scripting::using::UseScript;
use crate::tick::TICKS_PER_SECOND;
use breaking::BlockBroken;
use ground::{BlockEditor, Ground};
use input::{DOUBLE_PRESS_TICKS, FLY_DOUBLE_PRESS_TICKS, KeyPresses, PlayerInput, move_input};
use local::LocalPlayer;
use movement::{Body, tick_in_fluids};
use screens::OpenScreen;
use view::{PreviousFeet, camera_transform};

/// The player: a body with its health, hunger and breaking progress. The
/// systems that read the world it stands in are added by [`GroundPlugin`], and
/// what the player at this computer needs by [`local::LocalPlayerPlugins`].
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        screens::add_screens(app);
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_resource::<WorldMode>()
            .init_script::<HungerScript>()
            .init_script::<PoisoningScript>()
            .add_message::<BlockBroken>()
            // The bites of eating are told, to be heard and shown.
            .add_message::<events::PlayerDid>()
            .add_systems(
                FixedUpdate,
                (
                    health::fall_over.run_if(moves_on),
                    (health::show_hurts, health::show_deaths)
                        .after(PlayerSuffers)
                        .run_if(playing),
                ),
            )
            // Poisoning hurts from the tick after the meal on. Eating fills
            // the bar, and time makes hunger fall, an empty bar
            // hurt and a fed player heal, in the ticks of the world, which the
            // in-game menu pauses. A bar emptied in a tick starts counting
            // toward the hurt in that same tick, and a point healed is spent
            // by the next tick's exhaust.
            .add_systems(
                FixedUpdate,
                (
                    poisoning::hurt,
                    eating::eat,
                    hunger::exhaust,
                    hunger::starve,
                    hunger::heal,
                )
                    .chain()
                    .in_set(PlayerSuffers)
                    .run_if(playing),
            );
        app.add_plugins(crate::combat::damage::DamagePlugin);
    }
}

/// The player's body moves by one tick.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerMoves;

/// What hurts the player without anybody's doing: hunger, poisoning and a block
/// that lands on them. The hits of creatures come after it, so that a tick in
/// which both are due always ends the same way.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerSuffers;

/// The player in the world `G`: it starts on it, walks and falls in it,
/// points at its blocks and its creatures, and hits the creatures. The world
/// area adds it for the world it shows.
pub struct GroundPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for GroundPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: Ground> Plugin for GroundPlugin<G> {
    fn build(&self, app: &mut App) {
        wear::add_messages(app);
        app.init_script::<BurningScript>()
            .init_script::<AirScript>()
            .init_script::<FallsScript>()
            .init_script::<HungerScript>()
            .init_script::<ReturningScript>()
            .add_message::<treading::Trodden>()
            .add_message::<crate::creatures::hunting::HurtByPlayer>()
            .add_systems(
                OnEnter(AppState::InGame),
                spawn_player::<G>.run_if(not(resource_exists_and_equals(SharedWorld::Empty))),
            )
            .add_systems(FixedUpdate, hitting::count_hit_ticks.run_if(playing))
            .add_systems(
                Update,
                hitting::note_hit
                    .before(hitting::hit_pointed::<G>)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                // The world, the player's body included, is paused while the
                // in-game menu is open. Breathing reads where the body ended
                // the tick, and healing comes after breathing, so that it
                // stops in the tick the air runs out. Breathing comes after
                // starving, so that a drowning hit and a starving hit in one
                // tick always land in the same order. Fire, lava and burning read
                // where the body ended the tick too, and hurt before
                // starving and before a landed block the player is inside
                // ([`PlayerBurns`]), so that the lesser hit does not hold off
                // the lava's. They hurt before poisoning as well, so that a
                // tick in which both are due always ends the same way.
                (
                    move_player::<G>.in_set(PlayerMoves),
                    burning::burn::<G>
                        .in_set(PlayerBurns)
                        .before(poisoning::hurt),
                    air::breathe::<G>.after(hunger::starve).before(hunger::heal),
                )
                    .chain()
                    .run_if(playing),
            )
            .add_systems(
                FixedUpdate,
                eyes::hear_the_surface::<G>
                    .after(PlayerMoves)
                    .run_if(moves_on),
            )
            // The player dies when their health runs out, and returns to the
            // world from the death screen (`specification/PLAYER.md`).
            .add_message::<death::ReturnToWorld>()
            .add_message::<death::Returned>()
            .add_message::<ToldAway>()
            .add_systems(
                Update,
                (
                    death::die.run_if(moves_on),
                    death::return_to_world::<G>
                        .in_set(death::ReturnsToWorld)
                        .run_if(rules_run_here),
                    death::arrive::<G>
                        .in_set(death::Arrives)
                        .after(death::ReturnsToWorld)
                        // The land they arrive on is made only during play.
                        .run_if(playing),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(Update, note_presses.run_if(moves_on))
            .add_systems(
                Update,
                (
                    // Where the player looks in this frame.
                    pointing::update_pointed::<G>.after(view::TurnsView),
                    hitting::hit_pointed::<G>.run_if(playing),
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// The player breaks and places the blocks of the world `G`. The world area
/// adds it for the world it shows.
pub struct BlockEditingPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for BlockEditingPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: BlockEditor> Plugin for BlockEditingPlugin<G> {
    fn build(&self, app: &mut App) {
        wear::add_messages(app);
        app.init_script::<HungerScript>()
            .init_script::<UseScript>()
            .add_message::<placing::BlockPlaced>()
            .add_message::<ToldAway>()
            .add_message::<placing::DoorUsed>()
            .add_message::<sleeping::UsedBed>()
            .init_script::<SleepingScript>()
            .add_systems(
                FixedUpdate,
                (
                    sleeping::sleep,
                    sleeping::go_to_bed::<G>,
                    sleeping::fall_asleep,
                )
                    .chain()
                    .after(count_play_tick)
                    .after(PlayerMoves)
                    .run_if(playing)
                    .run_if(resource_exists::<PlayTime>),
            )
            .add_message::<treading::Trodden>()
            .add_systems(
                FixedUpdate,
                (
                    breaking::break_pointed::<G>
                        .after(PlayerMoves)
                        .run_if(playing),
                    using::count_use_ticks.run_if(moves_on),
                ),
            )
            .add_systems(
                FixedUpdate,
                (treading::tread::<G>, close_out_of_reach)
                    .after(move_player::<G>)
                    .run_if(playing),
            )
            .add_systems(
                Update,
                using::note_use
                    .before(placing::place_pointed::<G>)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                placing::place_pointed::<G>
                    .after(pointing::update_pointed::<G>)
                    .in_set(OpensOverlay)
                    .run_if(playing),
            )
            // After the ticks, in which beds break, and before the player
            // returns, or a chunk they broke a bed in is unloaded, or a new
            // bed is put in the place of the broken one.
            .add_systems(
                Update,
                spawn::forget_broken_bed::<G>
                    .before(death::ReturnsToWorld)
                    .before(placing::place_pointed::<G>)
                    .run_if(in_state(AppState::InGame))
                    .run_if(rules_run_here),
            )
            // A right click that placing used, on a usable block or to
            // plant, starts no eating.
            .add_systems(
                Update,
                eating::start_eating
                    .after(placing::place_pointed::<G>)
                    .run_if(playing),
            );
    }
}

/// Where the player enters the world when it is not the ground's start: the
/// body a saved world puts the player back in (`specification/WORLD.md`,
/// Saves). It is used once, when the player enters.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct EnterAt(pub Body);

/// The player's health, hunger, air, poisoning, burning and spawn point, and
/// whether they are hurt inside a block: what a saved world keeps of the
/// player besides the body and the inventory
/// (`specification/WORLD.md`, Saves; `specification/PLAYER.md`, Spawn point;
/// `specification/FOOD-AND-HUNGER.md`, Hunger and Saturation;
/// `specification/FLUIDS.md`, Air under water).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vitals {
    pub health: crate::combat::damage::Health,
    pub hunger: hunger::PlayerHunger,
    pub air: air::PlayerAir,
    pub poisoning: poisoning::Poisoning,
    pub burning: Burning,
    pub bed: spawn::BedSpawn,
    /// How many ticks ago the player was last hurt inside a landed block, or
    /// inside the blocks where they returned; `None` when they are inside none
    /// ([`Buried::since_hit`]).
    pub buried: Option<u32>,
}

impl Default for Vitals {
    /// A new player has full health, a full hunger bar, no saturation
    /// (`specification/FOOD-AND-HUNGER.md`) and full air, is neither
    /// poisoned nor burning, and has used no bed.
    fn default() -> Self {
        Self {
            health: health::full_health(),
            hunger: hunger::PlayerHunger::default(),
            air: air::PlayerAir::default(),
            poisoning: poisoning::Poisoning::default(),
            burning: Burning::default(),
            bed: spawn::BedSpawn::default(),
            buried: None,
        }
    }
}

/// What a saved world puts the player back in ([`Vitals`]); without it the
/// player enters as a new player. It is used once, when the player enters.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct EnterWith(pub Vitals);

/// What a saved world puts into the player's inventory; without it the player
/// enters with an empty one. It is used once, when the player enters.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct EnterCarrying(pub Inventory);

/// Lets the player this game belongs to enter the world.
pub(crate) fn spawn_player<G: Ground>(
    mut commands: Commands,
    shown: Res<G>,
    mode: Res<WorldMode>,
    enter_at: Option<Res<EnterAt>>,
    enter_with: Option<Res<EnterWith>>,
    carrying: Option<Res<EnterCarrying>>,
) {
    let body = match enter_at {
        Some(at) => {
            commands.remove_resource::<EnterAt>();
            at.0
        }
        None => Body::at(shown.start_feet(), 0.0),
    };
    let vitals = match enter_with {
        Some(with) => {
            commands.remove_resource::<EnterWith>();
            with.0
        }
        None => Vitals::default(),
    };
    let inventory = match carrying {
        Some(carrying) => {
            commands.remove_resource::<EnterCarrying>();
            carrying.0.clone()
        }
        None => Inventory::default(),
    };
    add_player(&mut commands, body, vitals, mode.0).insert((LocalPlayer, inventory));
}

/// Puts a player with `body`, `vitals` and an empty inventory, who plays in
/// `mode`, into the world that is played, until it is left. Every player of a world enters it this way.
pub fn add_player<'a>(
    commands: &'a mut Commands,
    body: Body,
    vitals: Vitals,
    mode: GameMode,
) -> EntityCommands<'a> {
    let mut player = commands.spawn_empty();
    enter_world(&mut player, body, vitals, mode);
    player
}

/// Makes `player` a player of the world as [`add_player`] does.
pub fn enter_world(player: &mut EntityCommands, body: Body, vitals: Vitals, mode: GameMode) {
    player.insert((
        DespawnOnExit(AppState::InGame),
        body,
        mode,
        vitals.health,
        fall::Fall::at(body.feet.y),
        vitals.hunger,
        vitals.air,
        eyes::EyesUnder::default(),
        vitals.poisoning,
        vitals.burning,
        vitals.bed,
        KeyPresses::default(),
        PreviousFeet(body.feet),
        // Where the eyes are as they enter; where there is a camera, it moves on
        // with them.
        camera_transform(&body, body.feet, 0.0),
    ));
    if let Some(since_hit) = vitals.buried {
        player.insert(Buried::saved(&body, since_hit));
    }
}

/// Counts the presses that start running and flying as the frames report them,
/// so that a tick sees every press, even one let go again before the tick.
fn note_presses(mut players: Query<(&PlayerInput, &OpenScreen, &mut KeyPresses)>) {
    for (input, open, mut presses) in &mut players {
        if !open.acts() {
            continue;
        }
        let seen = |action| (input.just_pressed(action), input.pressed(action));
        let (forward_down, forward_held) = seen(Action::Forward);
        let (jump_down, jump_held) = seen(Action::Jump);
        presses.forward.see_frame(forward_down, forward_held);
        presses.jump.see_frame(jump_down, jump_held);
        presses.run |= input.just_pressed(Action::Run);
    }
}

/// Marks a player who always flies, as the player of the debug world does
/// (`specification/MENUS.md`, Debug world generation): space pressed twice
/// quickly does not stop the flight.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeepsFlying;

/// How a player wants to move in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moves {
    pub input: movement::MoveInput,
    /// Starts or stops flying, which only a player in creative mode does.
    pub fly: bool,
    pub yaw: f32,
    pub pitch: f32,
}

impl Moves {
    /// What a player with these `controls`, who looks where `body` does, wants in
    /// this tick.
    pub(crate) fn of(
        body: &Body,
        (own, open, mode, presses, keeps_flying): (
            &PlayerInput,
            &OpenScreen,
            GameMode,
            &mut KeyPresses,
            bool,
        ),
    ) -> Self {
        // While the player has a screen such as the inventory open, the body still
        // falls and slows down, but their input does not move it.
        let held = if open.acts() {
            move_input(|action| own.pressed(action), own.move_stick())
        } else {
            movement::MoveInput::default()
        };
        // Space, or the bottom face button, pressed twice quickly starts and
        // stops flying in creative mode (`specification/GAME-MODES.md`).
        let jump_twice = presses.jump.double_pressed(FLY_DOUBLE_PRESS_TICKS);
        let fly = jump_twice && mode.is_creative() && !keeps_flying;
        if fly {
            // A third press is the first of the next two.
            presses.jump.forget_last();
        }
        let run_pressed = std::mem::take(&mut presses.run);
        let start_running =
            presses.forward.double_pressed(DOUBLE_PRESS_TICKS) || run_pressed || held.start_running;
        Self {
            input: movement::MoveInput {
                start_running,
                ..held
            },
            fly,
            yaw: body.yaw,
            pitch: body.pitch,
        }
    }

    /// Moves `body`, of a player in `mode` with this `hunger`, by a tick in the
    /// world `shown`. Gives where it landed, as [`tick_in_fluids`] does.
    pub(crate) fn step<G: Ground>(
        &self,
        body: &mut Body,
        mode: GameMode,
        hunger: Option<&hunger::PlayerHunger>,
        shown: &G,
    ) -> Option<f32> {
        (body.yaw, body.pitch) = (self.yaw, self.pitch);
        body.flying ^= self.fly && mode.is_creative();
        let input = movement::MoveInput {
            too_hungry_to_run: hunger.is_some_and(|hunger| hunger.too_low_to_run(mode)),
            ..self.input
        };
        tick_in_fluids(
            body,
            input,
            |pos| shown.collision(pos),
            |pos| shown.water_level(pos),
            |eye| shown.eye_in_water(eye),
            |pos| shown.lava_level(pos),
        )
    }
}

/// How a player whose game is on another computer wants to move in the next tick.
/// Without it their body waits, as what they want may still be on its way.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct SentMoves(pub Option<Moves>);

/// Whether the player holds the key that keeps them from walking off an edge.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeepsFooting(pub bool);

/// What a tick of the body reads and changes on the player.
type MovingPlayer<'a> = (
    (&'a PlayerInput, &'a OpenScreen, Option<&'a mut SentMoves>),
    &'a mut KeepsFooting,
    &'a GameMode,
    &'a mut Body,
    &'a mut PreviousFeet,
    &'a mut KeyPresses,
    Option<&'a mut hunger::PlayerHunger>,
    &'a mut fall::Fall,
    &'a mut crate::combat::damage::Health,
    Has<KeepsFlying>,
);

#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(crate) fn move_player<G: Ground>(
    shown: Res<G>,
    mut players: Query<MovingPlayer, Without<death::Returning>>,
    mut trodden: MessageWriter<treading::Trodden>,
    mut hungry: NonSendMut<HungerScript>,
    mut falls: NonSendMut<FallsScript>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    for (
        (own, open, sent),
        mut keeps_footing,
        mode,
        mut body,
        mut previous,
        mut presses,
        mut hunger,
        mut fall,
        mut health,
        keeps_flying,
    ) in &mut players
    {
        previous.0 = body.feet;
        let moves = match sent {
            None => Moves::of(&body, (own, open, *mode, &mut presses, keeps_flying)),
            Some(mut sent) => match sent.0.take() {
                Some(moves) if open.acts() => moves,
                Some(Moves { yaw, pitch, .. }) => Moves {
                    yaw,
                    pitch,
                    ..default()
                },
                None => continue,
            },
        };
        keeps_footing.set_if_neq(KeepsFooting(moves.input.keep_footing));
        let landed = moves.step(&mut body, *mode, hunger.as_deref(), &*shown);
        if let Some(hunger) = hunger.as_deref_mut() {
            hunger.note_movement(&body, previous.0, |deed| {
                answer(hungry.work(deed), &mut messages).unwrap_or_default()
            });
        }
        let touching = burning::touching(&*shown, &body);
        let mut falls = fall::Falls {
            script: &mut falls,
            messages: &mut messages,
        };
        let fallen = fall::hurt_by_fall(
            &mut fall,
            &mut health,
            *mode,
            &body,
            landed,
            touching,
            &mut falls,
        );
        // Landing comes before the walk of the tick, so the player fell onto
        // what was under them before it.
        let landed_on = landed
            .filter(|_| fallen > 0.0)
            .map(|level| Vec3::new(previous.0.x, level, previous.0.z));
        // Running in shallow water is running as on land; in the swimming
        // pose the player swims.
        let ran_on = (body.running && !body.flying && !body.swimming_pose).then_some(body.feet);
        for feet in landed_on.into_iter().chain(ran_on) {
            if let Some(block) = treading::block_under(feet, |pos| shown.collision(pos)) {
                trodden.write(treading::Trodden(block));
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    mod controller;
    mod out_of_reach;
    mod treading;

    use bevy::app::Plugins;
    use bevy::input::InputPlugin;
    use bevy::input::mouse::{AccumulatedMouseMotion, MouseMotion};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
    use std::time::Duration;

    use super::cursor::hold_cursor_again;
    use super::view::{MouseCounts, PointerHeld, TurnSpeeds, look};
    use super::*;
    use crate::app_state::{InGameOverlay, PauseState};
    use crate::blocks::access::BlockAccess;
    use crate::blocks::kinds::chest::{self, ChestPlaces, Joined, UsedChest};
    use crate::blocks::place::is_replaceable;
    use crate::blocks::state::{BlockStates, ORIENTATION};
    use crate::fire::FIRE_ID;
    use crate::items::stack::ItemStack;
    use crate::light::place::PlaceLight;
    use crate::player::ground::Collision;
    use crate::player::testing::OwnPlayer;

    /// A test world: solid at level 64 and below, everywhere.
    #[derive(Resource, Default)]
    struct Floor;

    impl Ground for Floor {
        fn is_solid(&self, pos: IVec3) -> bool {
            pos.y <= 64
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    /// How much game time each update of a test app lets pass, so that no test
    /// depends on how long it takes to run.
    const UPDATE_STEP: Duration = Duration::from_millis(75);

    /// A test app in the world whose input state the test sets directly.
    fn app_in_the_world() -> App {
        app_in_the_world_with(PlayerPlugin)
    }

    fn app_in_the_world_with<M>(player: impl Plugins<M>) -> App {
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>();
        enter_the_world(app, player)
    }

    /// A test app in the world that, like the game, gets its input from the
    /// mouse and keyboard messages the window sends.
    fn app_in_the_world_with_input_messages() -> App {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        enter_the_world(app, PlayerPlugin)
    }

    fn enter_the_world<M>(mut app: App, player: impl Plugins<M>) -> App {
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_state::<AppState>()
            .init_resource::<Floor>()
            .add_plugins((
                player,
                local::LocalPlayerPlugin,
                GroundPlugin::<Floor>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    fn cursor(app: &mut App) -> CursorOptions {
        let mut cursors = app
            .world_mut()
            .query_filtered::<&CursorOptions, With<PrimaryWindow>>();
        let found: Vec<_> = cursors.iter(app.world()).cloned().collect();
        assert_eq!(found.len(), 1, "one primary window");
        found[0].clone()
    }

    #[test]
    fn the_player_enters_the_world_with_full_health() {
        // game-mechanics/PLAYER.md: maximum health 20 points.
        let mut app = app_in_the_world();
        let mut players = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Body>>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found, vec![crate::combat::damage::Health::of(20.0)]);
    }

    #[test]
    fn the_mouse_pointer_is_hidden_and_held_while_playing() {
        let mut app = app_in_the_world();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "held");
        assert!(!cursor.visible, "hidden");
    }

    fn player_camera(app: &mut App) -> Transform {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Transform, With<Camera3d>>();
        let found: Vec<_> = cameras.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player camera in the world");
        found[0]
    }

    #[test]
    fn moving_the_mouse_right_in_the_world_turns_the_camera_right() {
        let mut app = app_in_the_world_with_input_messages();
        let before = player_camera(&mut app);
        app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(50.0, 0.0),
        });
        app.update();
        let after = player_camera(&mut app);
        // The mouse looks around (specification/CONTROLS.md); that moving it
        // right turns the view right is the turning rule's documented
        // behaviour (`look`). The camera now faces partly towards where its
        // right side was.
        assert!(
            after.forward().dot(*before.right()) > 0.0,
            "the camera turned from {} to {}",
            before.forward(),
            after.forward()
        );
    }

    #[test]
    fn a_walking_players_camera_covers_the_walking_speed_in_the_game_time_that_passes() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        // Let the walk start, so every tick below walks at full speed.
        for _ in 0..5 {
            app.update();
        }
        let from = player_camera(&mut app).translation;
        let updates: u32 = 20;
        for _ in 0..updates {
            app.update();
        }
        let to = player_camera(&mut app).translation;
        // The camera is drawn between the last two ticks (AGENTS.md, Game tick
        // and movement), so over a stretch of game time it covers the walking
        // speed of 4.317 blocks per second (game-mechanics/PLAYER.md, Player:
        // movement) times that time. The time is what each update lets pass,
        // so a game time that follows the real clock covers almost nothing.
        let expected = 4.317 * UPDATE_STEP.as_secs_f32() * updates as f32;
        let covered = (to - from).length();
        assert!(
            (covered - expected).abs() < 0.01,
            "the camera covered {covered} blocks in {updates} updates, expected {expected}"
        );
    }

    fn player_body(app: &mut App) -> Body {
        let mut bodies = app.world_mut().query_filtered::<&Body, With<Camera3d>>();
        let found: Vec<_> = bodies.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player in the world");
        found[0]
    }

    fn move_the_mouse(app: &mut App, delta: Vec2) {
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = delta;
        app.update();
    }

    /// Puts another player into the world, a few blocks beside the one at this
    /// computer.
    fn another_player(app: &mut App) -> Entity {
        let world = app.world_mut();
        let body = Body::at(Vec3::new(4.5, 65.0, 0.5), 0.0);
        let id = add_player(&mut world.commands(), body, Vitals::default(), default()).id();
        world.flush();
        id
    }

    #[test]
    fn the_mouse_and_the_camera_belong_to_the_player_at_this_computer_alone() {
        // specification/MULTIPLAYER.md, Playing together.
        let mut app = app_in_the_world();
        let other = another_player(&mut app);
        let before = player_body(&mut app);
        move_the_mouse(&mut app, Vec2::new(40.0, -10.0));
        assert_ne!(player_body(&mut app).yaw, before.yaw, "their own view");
        let looks = app.world().get::<Body>(other).map(|it| (it.yaw, it.pitch));
        assert_eq!(looks, Some((0.0, 0.0)), "the other player's view");
        assert!(!app.world().entity(other).contains::<Camera3d>());
    }

    #[test]
    fn where_the_mouses_own_movement_is_read_apart_the_view_turns_by_it() {
        let mut app = app_in_the_world();
        let mut expected = player_body(&mut app);
        let counts = Vec2::new(40.0, -10.0);
        // As on macOS: the window reports the pointer, which the system's
        // acceleration moved further than the mouse's own counts.
        app.insert_resource(MouseCounts(Some(counts)));
        move_the_mouse(&mut app, counts * 3.0);
        // One movement turns the view equally far on every platform
        // (specification/PLATFORMS.md, issue #307): by the mouse's own counts,
        // through the turning rule (`look`).
        look(&mut expected, counts);
        let after = player_body(&mut app);
        assert_eq!(
            (after.yaw, after.pitch),
            (expected.yaw, expected.pitch),
            "the view turned by the mouse's own counts, not by the pointer's movement"
        );
    }

    /// How far the view turns, left and up, in an app whose mouse turns it
    /// `times` as far as at the start, for one mouse movement of `delta`.
    fn turn_with_sensitivity(times: f32, delta: Vec2) -> (f32, f32) {
        let mut app = app_in_the_world();
        app.insert_resource(TurnSpeeds {
            mouse: times,
            ..default()
        });
        let before = player_body(&mut app);
        move_the_mouse(&mut app, delta);
        let after = player_body(&mut app);
        (after.yaw - before.yaw, after.pitch - before.pitch)
    }

    #[test]
    fn the_mouse_sensitivity_sets_how_far_one_mouse_movement_turns_the_view() {
        // Issue #646: the same movement turns the view further at a higher
        // sensitivity, in proportion, sideways and up and down alike.
        let delta = Vec2::new(-20.0, -10.0);
        let (low, start, high) = (
            turn_with_sensitivity(0.1, delta),
            turn_with_sensitivity(1.0, delta),
            turn_with_sensitivity(3.0, delta),
        );
        assert!(
            low.0 > 0.0 && low.1 > 0.0,
            "the lowest still turns: {low:?}"
        );
        assert!(
            low.0 < start.0 && start.0 < high.0,
            "{low:?} {start:?} {high:?}"
        );
        assert!(
            low.1 < start.1 && start.1 < high.1,
            "{low:?} {start:?} {high:?}"
        );
        let ratio = 3.0;
        assert!(
            (high.0 / start.0 - ratio).abs() < 1e-3,
            "{start:?} {high:?}"
        );
        assert!(
            (high.1 / start.1 - ratio).abs() < 1e-3,
            "{start:?} {high:?}"
        );
        // At the starting sensitivity the view turns as the turning rule
        // (`look`) turns it, as before the setting existed.
        let mut expected = player_body(&mut app_in_the_world());
        let (yaw, pitch) = (expected.yaw, expected.pitch);
        look(&mut expected, delta);
        assert!((start.0 - (expected.yaw - yaw)).abs() < 1e-6, "{start:?}");
        assert!(
            (start.1 - (expected.pitch - pitch)).abs() < 1e-6,
            "{start:?}"
        );
    }

    #[test]
    fn once_the_pointer_is_held_again_the_view_turns_from_where_it_was() {
        let mut app = app_in_the_world();
        let let_go = player_body(&mut app);
        app.insert_resource(PointerHeld(false));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        // The frame in which the hold begins sums movement made before it,
        // with the free pointer: it does not turn the view.
        app.insert_resource(PointerHeld(true));
        move_the_mouse(&mut app, Vec2::new(20.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(30.0, 0.0));
        // Only the movement made while the pointer is held turns the view,
        // from the facing the player had when the pointer was let go.
        let mut expected = let_go;
        look(&mut expected, Vec2::new(30.0, 0.0));
        assert_eq!(
            player_camera(&mut app).rotation,
            camera_transform(&expected, expected.feet, 0.0).rotation
        );
    }

    /// Whether the window's cursor options were marked changed in the last
    /// update, which is what makes the window apply them again.
    #[derive(Resource, Default)]
    struct CursorMarked(bool);

    fn note_cursor_marked(
        cursors: Query<Ref<CursorOptions>, With<PrimaryWindow>>,
        mut marked: ResMut<CursorMarked>,
    ) {
        marked.0 = cursors.iter().any(|cursor| cursor.is_changed());
    }

    /// A test app in the world that, like the game, has the in-game menu's
    /// pause state; the menu itself is the menu area's.
    fn app_in_the_world_that_can_pause() -> App {
        app_in_the_world_with((PlayerPlugin, |app: &mut App| {
            app.add_sub_state::<PauseState>();
        }))
    }

    fn set_pause(app: &mut App, pause: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(pause);
        app.update();
    }

    #[test]
    fn time_in_the_world_makes_hunger_fall() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: time
        // adds exhaustion, also standing still.
        let mut app = app_in_the_world_that_can_pause();
        let before = units(&mut app);
        for _ in 0..20 {
            app.update();
        }
        assert!(units(&mut app) > before);
    }

    #[test]
    fn hunger_does_not_fall_while_the_in_game_menu_is_open() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: not while paused.
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let before = units(&mut app);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(units(&mut app), before);
    }

    /// The world on hard, with the player's bar empty.
    fn starve_on_hard(app: &mut App) {
        app.insert_resource(crate::difficulty::Difficulty::Hard);
        set_hunger(app, 0);
    }

    #[test]
    fn an_empty_hunger_bar_in_the_world_hurts_the_player() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: 1
        // point every 4 seconds on hard.
        let mut app = app_in_the_world_that_can_pause();
        starve_on_hard(&mut app);
        for _ in 0..200 {
            app.update();
        }
        assert!(player_health(&mut app) < 20.0);
    }

    #[test]
    fn poisoning_in_the_world_hurts_the_player_but_not_while_paused() {
        // specification/FOOD-AND-HUNGER.md, Food, Poisoning; the world is
        // paused while the in-game menu is open, poisoning with it.
        let mut app = app_in_the_world_that_can_pause();
        let mut players = app.world_mut().query::<&mut poisoning::Poisoning>();
        for mut poisoning in players.iter_mut(app.world_mut()) {
            poisoning.left = 60;
        }
        set_pause(&mut app, PauseState::Paused);
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(player_health(&mut app), 20.0, "paused");
        set_pause(&mut app, PauseState::Playing);
        for _ in 0..60 {
            app.update();
        }
        assert!(player_health(&mut app) < 20.0, "in play");
    }

    /// The world on hard, with the player at 10 health and a full bar.
    fn hurt_on_hard(app: &mut App) {
        app.insert_resource(crate::difficulty::Difficulty::Hard);
        let mut healths = app
            .world_mut()
            .query_filtered::<&mut crate::combat::damage::Health, With<Camera3d>>();
        for mut health in healths.iter_mut(app.world_mut()) {
            health.points = 10.0;
        }
    }

    #[test]
    fn a_fed_player_in_the_world_heals() {
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // 1 point every 4 seconds while the bar is at 18 or more; 200 updates of
        // 75 ms are 300 ticks, and the bar falls below 18 after the second point.
        let mut app = app_in_the_world_that_can_pause();
        hurt_on_hard(&mut app);
        for _ in 0..200 {
            app.update();
        }
        assert!(player_health(&mut app) > 10.0);
    }

    #[test]
    fn the_mouse_pointer_is_given_back_while_the_in_game_menu_is_open() {
        // The menu's buttons are pressed with the pointer
        // (`specification/MENUS.md`, The main menu, which submenus share).
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "not held");
        assert!(cursor.visible, "shown");
    }

    #[test]
    fn closing_the_in_game_menu_holds_the_mouse_pointer_again() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        set_pause(&mut app, PauseState::Playing);
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "held");
        assert!(!cursor.visible, "hidden");
    }

    #[test]
    fn leaving_the_world_from_the_in_game_menu_gives_the_mouse_pointer_back() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "not held");
        assert!(cursor.visible, "shown");
    }

    #[test]
    fn the_view_does_not_turn_while_the_in_game_menu_is_open() {
        let mut app = app_in_the_world_that_can_pause();
        set_pause(&mut app, PauseState::Paused);
        let before = player_camera(&mut app);
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        move_the_mouse(&mut app, Vec2::new(50.0, 0.0));
        let after = player_camera(&mut app);
        assert_eq!(after.rotation, before.rotation, "the view did not turn");
    }

    #[test]
    fn the_keys_do_not_walk_while_the_in_game_menu_is_open() {
        let mut app = app_in_the_world_that_can_pause();
        // Let the player settle on the floor first.
        for _ in 0..10 {
            app.update();
        }
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app).feet;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app).feet;
        assert_eq!(
            (after.x, after.z),
            (before.x, before.z),
            "W held behind the menu did not walk"
        );
    }

    fn keys(app: &mut App) -> Mut<'_, ButtonInput<KeyCode>> {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>()
    }

    /// One update with `key` newly pressed, as the input plugin of the game
    /// would report it for that frame.
    fn press_for_a_frame(app: &mut App, key: KeyCode) {
        keys(app).press(key);
        app.update();
        keys(app).clear();
    }

    /// Space pressed and let go, and pressed again `apart` ticks after the
    /// first press, then let go; each update of the app is one tick.
    fn press_space_twice(app: &mut App, apart: u32) {
        press_for_a_frame(app, KeyCode::Space);
        keys(app).release(KeyCode::Space);
        for _ in 1..apart {
            app.update();
        }
        press_for_a_frame(app, KeyCode::Space);
        keys(app).release(KeyCode::Space);
        // The tick after the frame of a press sees it.
        app.update();
    }

    /// Enough ticks that a press does not count with the presses before it.
    fn wait_a_second(app: &mut App) {
        for _ in 0..20 {
            app.update();
        }
    }

    #[test]
    fn in_creative_mode_space_pressed_twice_quickly_starts_and_stops_flying() {
        // specification/GAME-MODES.md, Creative.
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        press_space_twice(&mut app, 3);
        assert!(player_body(&mut app).flying, "it starts flying");
        let height = player_body(&mut app).feet.y;
        wait_a_second(&mut app);
        assert_eq!(player_body(&mut app).feet.y, height, "it stays in the air");
        press_space_twice(&mut app, 3);
        assert!(!player_body(&mut app).flying, "it stops flying");
        wait_a_second(&mut app);
        assert!(player_body(&mut app).feet.y < height, "it falls");
    }

    #[test]
    fn in_survival_mode_space_pressed_twice_quickly_does_not_fly() {
        // specification/GAME-MODES.md, Survival: the player cannot fly.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        press_space_twice(&mut app, 3);
        assert!(!player_body(&mut app).flying);
    }

    #[test]
    fn space_pressed_twice_flies_only_within_7_ticks() {
        // game-mechanics/CONTROLLER.md: 7 ticks.
        for (apart, flies) in [(7, true), (8, false)] {
            let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
            press_space_twice(&mut app, apart);
            assert_eq!(player_body(&mut app).flying, flies, "{apart} ticks apart");
        }
    }

    #[test]
    fn a_third_quick_press_of_space_does_not_stop_the_flight_it_follows() {
        // specification/CONTROLS.md, Movement: pressed twice quickly again
        // stops flying, so one more press does not.
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        press_space_twice(&mut app, 2);
        press_for_a_frame(&mut app, KeyCode::Space);
        app.update();
        assert!(player_body(&mut app).flying);
    }

    #[test]
    fn a_player_who_keeps_flying_is_not_stopped_by_two_presses_of_space() {
        // specification/MENUS.md, Debug world generation.
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        let mut players = app.world_mut().query::<(Entity, &mut Body)>();
        let mut player = None;
        for (entity, mut body) in players.iter_mut(app.world_mut()) {
            body.flying = true;
            player = Some(entity);
        }
        if let Some(player) = player {
            app.world_mut().entity_mut(player).insert(KeepsFlying);
        }
        press_space_twice(&mut app, 3);
        assert!(player_body(&mut app).flying);
    }

    /// W pressed, let go, and pressed again `updates` updates later, then
    /// held for a while; the distance the player covers per second of game
    /// time while W is held after that.
    fn speed_after_two_presses_of_w(app: &mut App, updates: u32) -> f32 {
        // Let the player settle on the floor first.
        for _ in 0..10 {
            app.update();
        }
        press_for_a_frame(app, KeyCode::KeyW);
        keys(app).release(KeyCode::KeyW);
        for _ in 0..updates {
            app.update();
        }
        press_for_a_frame(app, KeyCode::KeyW);
        for _ in 0..5 {
            app.update();
        }
        let from = player_body(app).feet;
        let measured: u32 = 20;
        for _ in 0..measured {
            app.update();
        }
        let to = player_body(app).feet;
        (to - from).length() / (UPDATE_STEP.as_secs_f32() * measured as f32)
    }

    fn set_hunger(app: &mut App, points: u32) {
        let mut hungers = app.world_mut().query::<&mut hunger::PlayerHunger>();
        let mut found = 0;
        for mut hunger in hungers.iter_mut(app.world_mut()) {
            hunger.points = points;
            found += 1;
        }
        assert_eq!(found, 1, "the player has a hunger bar");
    }

    /// Running speed (game-mechanics/PLAYER.md, Player: movement).
    const RUN_SPEC: f32 = 7.0;
    /// Walking speed (game-mechanics/PLAYER.md, Player: movement).
    const WALK_SPEC: f32 = 4.317;

    fn assert_speed(speed: f32, expected: f32, what: &str) {
        assert!(
            (speed - expected).abs() < 0.01,
            "{what}: {speed} blocks per second, expected {expected}"
        );
    }

    #[test]
    fn w_pressed_twice_quickly_makes_the_player_run() {
        // One update between the presses: 75 ms, within the window of 7
        // ticks (game-mechanics/CONTROLLER.md).
        let mut app = app_in_the_world();
        let speed = speed_after_two_presses_of_w(&mut app, 1);
        assert_speed(speed, RUN_SPEC, "pressed twice quickly");
    }

    #[test]
    fn with_the_hunger_bar_at_6_the_player_cannot_run() {
        // game-mechanics/FOOD.md: no running at 6 or below.
        let mut app = app_in_the_world();
        set_hunger(&mut app, 6);
        let speed = speed_after_two_presses_of_w(&mut app, 1);
        assert_speed(speed, WALK_SPEC, "too hungry to run");
    }

    /// Lifts the player `height` blocks into the air.
    fn lift_player(app: &mut App, height: f32) {
        let mut players = app
            .world_mut()
            .query_filtered::<(&mut Body, &mut PreviousFeet), With<Camera3d>>();
        for (mut body, mut previous) in players.iter_mut(app.world_mut()) {
            body.feet.y += height;
            previous.0 = body.feet;
        }
    }

    #[test]
    fn the_player_does_not_fall_while_the_in_game_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // paused while the menu is open, the player's body included.
        let mut app = app_in_the_world_that_can_pause();
        lift_player(&mut app, 5.0);
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app);
        assert_eq!(after.feet, before.feet, "the player hangs where they were");
    }

    #[test]
    fn the_player_falls_on_after_the_in_game_menu_closes() {
        let mut app = app_in_the_world_that_can_pause();
        lift_player(&mut app, 5.0);
        set_pause(&mut app, PauseState::Paused);
        let before = player_body(&mut app).feet;
        set_pause(&mut app, PauseState::Playing);
        for _ in 0..10 {
            app.update();
        }
        let after = player_body(&mut app).feet;
        assert!(after.y < before.y, "the player falls again");
    }

    #[test]
    fn entering_a_world_puts_the_player_on_the_land_and_lets_them_walk_fall_and_jump() {
        // Smoke test of entering a world. specification/PLAYER.md, Movement:
        // the player is stopped by solid blocks and falls when nothing is
        // below; the player walks and jumps, and must jump to get up a
        // one-block rise. specification/CONTROLS.md: W moves the player
        // forwards, space makes the player jump.
        let mut app = app_in_the_world();
        let land = Floor.start_feet();
        for _ in 0..10 {
            app.update();
        }
        let entered = player_body(&mut app);
        assert_eq!(entered.feet, land, "the player stands on the land");

        let forwards = *player_camera(&mut app).forward();
        keys(&mut app).press(KeyCode::KeyW);
        for _ in 0..10 {
            app.update();
        }
        keys(&mut app).release(KeyCode::KeyW);
        let walked = player_body(&mut app).feet;
        assert!(
            (walked - land).dot(forwards) > 1.0,
            "W walks forwards, from {land} to {walked}"
        );
        assert_eq!(walked.y, land.y, "walking stays on the land");

        lift_player(&mut app, 2.0);
        app.update();
        let falling = player_body(&mut app).feet.y;
        assert!(
            falling > land.y && falling < land.y + 2.0,
            "with nothing below the player falls, now at {falling}"
        );
        for _ in 0..20 {
            app.update();
        }
        let landed = player_body(&mut app).feet.y;
        assert_eq!(landed, land.y, "the land stops the fall");

        press_for_a_frame(&mut app, KeyCode::Space);
        keys(&mut app).release(KeyCode::Space);
        let mut highest = land.y;
        for _ in 0..20 {
            app.update();
            highest = highest.max(player_body(&mut app).feet.y);
        }
        assert!(
            highest > land.y + 1.0,
            "a jump gets higher than a one-block rise, reached {highest}"
        );
        let down = player_body(&mut app).feet.y;
        assert_eq!(down, land.y, "the player comes back down onto the land");
    }

    #[test]
    fn a_click_while_playing_asks_for_the_mouse_pointer_to_be_held_again() {
        let mut app = app_in_the_world();
        app.init_resource::<CursorMarked>()
            .add_systems(Update, note_cursor_marked.after(hold_cursor_again));
        app.update();
        app.update();
        assert!(
            !app.world().resource::<CursorMarked>().0,
            "nothing asks without a click"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(
            app.world().resource::<CursorMarked>().0,
            "the click marks the cursor options changed"
        );
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::Locked, "still held");
        assert!(!cursor.visible, "still hidden");
    }

    #[test]
    fn the_mouse_pointer_comes_back_after_leaving_the_world() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let cursor = cursor(&mut app);
        assert_eq!(cursor.grab_mode, CursorGrabMode::None, "free");
        assert!(cursor.visible, "shown");
    }

    /// Spawns a creature of one block in front of the player at the start of
    /// `Floor`, looking along -Z, its near face `distance` blocks from the
    /// eyes and its box level with them.
    fn creature_ahead(app: &mut App, distance: f32) -> Entity {
        let start = Floor.start_feet();
        let kind = crate::creatures::kinds::TEST_CUBE;
        let feet = Vec3::new(
            start.x,
            start.y + movement::EYE_HEIGHT - kind.grown.height / 2.0,
            start.z - distance - kind.grown.width / 2.0,
        );
        app.world_mut()
            .spawn(crate::creatures::creature(&kind, false, feet, 0.0))
            .id()
    }

    fn pointed(app: &App) -> pointing::Pointed<Entity> {
        app.own::<pointing::PointedAt>().0
    }

    fn health(app: &App, creature: Entity) -> Option<f32> {
        app.world()
            .get::<crate::combat::damage::Health>(creature)
            .map(|health| health.points)
    }

    /// One left click: pressed for one update, then let go.
    fn click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
        app.update();
    }

    /// Runs longer than a creature is protected after damage.
    fn wait_out_the_protection(app: &mut App) {
        let ticks = crate::combat::damage::protection_ticks();
        for _ in 0..=(crate::tick::TICK * ticks).div_duration_f32(UPDATE_STEP) as u32 {
            app.update();
        }
    }

    /// Gives `creature` `points` of health, more than any one hit takes.
    fn set_health(app: &mut App, creature: Entity, points: f32) {
        app.world_mut()
            .entity_mut(creature)
            .insert(crate::combat::damage::Health::of(points));
    }

    /// Puts the player `blocks` above the floor of the test world, where a
    /// fall starts, and lets them fall until they stand on it again.
    fn fall_onto_the_floor(app: &mut App, blocks: f32) {
        let mut bodies = app
            .world_mut()
            .query_filtered::<(&mut Body, &mut fall::Fall), With<Camera3d>>();
        for (mut body, mut fall) in bodies.iter_mut(app.world_mut()) {
            body.feet.y = 65.0 + blocks;
            body.vertical_speed = 0.0;
            *fall = fall::Fall::at(body.feet.y);
        }
        for _ in 0..100 {
            app.update();
            if player_body(app).feet.y == 65.0 {
                break;
            }
        }
        assert_eq!(player_body(app).feet.y, 65.0, "the player landed");
        app.update();
    }

    fn player_health(app: &mut App) -> f32 {
        let mut healths = app
            .world_mut()
            .query_filtered::<&crate::combat::damage::Health, With<Camera3d>>();
        let found: Vec<_> = healths.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player in the world");
        found[0]
    }

    #[test]
    fn a_fall_of_ten_blocks_onto_the_ground_takes_seven_points() {
        // Issue #55: a fall of 10 blocks gives 7 points; the player starts
        // with 20 (game-mechanics/PLAYER.md).
        let mut app = app_in_the_world();
        fall_onto_the_floor(&mut app, 10.0);
        assert_eq!(player_health(&mut app), 13.0);
    }

    #[test]
    fn a_click_by_hand_on_the_pointed_creature_takes_one_point() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures: the bare
        // hand deals 1 HP.
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0));
    }

    #[test]
    fn a_second_click_hurts_only_once_the_short_protection_is_over() {
        // specification/TOOLS-AND-WEAPONS.md, Short protection: clicking
        // faster than the moment allows adds no damage. A click is 3 ticks
        // here, the protection 10.
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 0.5);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0), "too fast");
        wait_out_the_protection(&mut app);
        click(&mut app);
        assert_eq!(health(&app, creature), Some(18.0), "after the protection");
    }

    #[test]
    fn a_hit_pushes_the_creature_one_block_away_from_the_player() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Short protection and push
        // back. The player looks along -Z.
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 1.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        let feet = |app: &App| {
            app.world()
                .get::<crate::creatures::body::CreatureBody>(creature)
                .map_or(Vec3::NAN, |body| body.feet)
        };
        let before = feet(&app);
        click(&mut app);
        let pushed = feet(&app) - before;
        assert!(
            (pushed - Vec3::NEG_Z).length() < 1.0e-4,
            "pushed by {pushed}"
        );
    }

    #[test]
    fn a_creature_gets_to_know_where_the_player_who_hit_it_stands() {
        // specification/MOBS.md, Sight: it turns towards where the hit came
        // from.
        use crate::creatures::hunting::HurtByPlayer;
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 1.0);
        app.update();
        click(&mut app);
        let hurts = app.world().resource::<Messages<HurtByPlayer>>();
        let told: Vec<HurtByPlayer> = hurts.get_cursor().read(hurts).copied().collect();
        let (by, from) = (app.own_entity(), Floor.start_feet());
        assert_eq!(told, [HurtByPlayer { creature, by, from }]);
    }

    #[test]
    fn a_click_with_an_iron_sword_in_hand_takes_six_points() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures, Sword
        // damage: iron 6.
        let mut app = app_in_the_world();
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:iron_sword", 1))],
            0,
        );
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(14.0));
    }

    #[test]
    fn a_sword_in_a_hotbar_slot_not_in_hand_leaves_the_hit_to_the_hand() {
        // specification/TOOLS-AND-WEAPONS.md: tools and weapons are used from
        // the hotbar slot in hand; the bare hand deals 1 HP.
        let mut app = app_in_the_world();
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:iron_sword", 1))],
            1,
        );
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0));
    }

    #[test]
    fn a_click_on_a_creature_beyond_the_reach_for_hitting_does_not_hurt_it() {
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 4.0);
        app.update();
        let before = health(&app, creature);
        click(&mut app);
        assert_eq!(health(&app, creature), before);
    }

    #[test]
    fn a_creature_hit_until_its_health_is_gone_is_removed() {
        let mut app = app_in_the_world_with((PlayerPlugin, crate::creatures::CreaturesPlugin));
        // Near enough that it is still in reach when hits have pushed it back.
        let creature = creature_ahead(&mut app, 0.5);
        app.update();
        // Hits by hand, 1 HP each (game-mechanics/TOOLS-AND-WEAPONS.md), each
        // after the short protection from the last one is over.
        let hits = crate::creatures::kinds::TEST_CUBE.health.ceil() as usize;
        for _ in 1..hits {
            click(&mut app);
            wait_out_the_protection(&mut app);
        }
        assert!(
            app.world().get_entity(creature).is_ok(),
            "one hit short of its health, the creature is still there"
        );
        click(&mut app);
        // It falls over and fades away first (game-mechanics/CREATURES.md,
        // Hurt and death: 2 seconds).
        for _ in 0..=Duration::from_millis(2100).div_duration_f32(UPDATE_STEP) as u32 {
            app.update();
        }
        assert!(
            app.world().get_entity(creature).is_err(),
            "the creature is removed"
        );
    }

    #[test]
    fn a_dying_creature_is_not_pointed_at() {
        // specification/TOOLS-AND-WEAPONS.md, Death: it is dead, so a click
        // hits it no more.
        let mut app = app_in_the_world();
        let creature = creature_ahead(&mut app, 1.0);
        let pointed_at = |app: &mut App| {
            app.update();
            let pointed = app.own::<pointing::PointedAt>().0;
            pointed == pointing::Pointed::Creature(creature)
        };
        assert!(pointed_at(&mut app), "while it lives");
        app.world_mut()
            .entity_mut(creature)
            .insert(crate::creatures::health::Dying::default());
        assert!(!pointed_at(&mut app));
    }

    /// A test world the player can change: dirt at level 64 and below,
    /// everywhere, with the changed places in `changed` (`None` is air) and
    /// the states of their blocks in `states`.
    #[derive(Resource, Default)]
    pub(crate) struct Yard {
        changed: std::collections::HashMap<IVec3, Option<String>>,
        states: std::collections::HashMap<IVec3, BlockStates>,
        /// The items dropped so far, with the place each was dropped at.
        dropped: Vec<(IVec3, ItemStack)>,
        /// The light everywhere; in the open where it is not set.
        light: Option<PlaceLight>,
    }

    impl Yard {
        fn at(&self, pos: IVec3) -> Option<&str> {
            match self.changed.get(&pos) {
                Some(block) => block.as_deref(),
                None => (pos.y <= 64).then_some("wanderlands:block:dirt"),
            }
        }

        fn set(&mut self, pos: IVec3, id: Option<&str>) {
            self.changed.insert(pos, id.map(str::to_owned));
        }
    }

    impl Ground for Yard {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.at(pos)
                .is_some_and(|id| id != crate::blocks::breaking::WATER_ID)
        }

        fn collision(&self, pos: IVec3) -> Collision {
            self.at(pos).map_or(Collision::Passable, |id| {
                crate::world::block_kinds::collision_in(id, &self.block_states(pos))
            })
        }

        fn is_water(&self, pos: IVec3) -> bool {
            self.at(pos) == Some(crate::blocks::breaking::WATER_ID)
        }

        fn eye_in_water(&self, eye: Vec3) -> bool {
            self.is_water(eye.floor().as_ivec3())
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }

        fn shape(&self, pos: IVec3) -> crate::blocks::shape::Shape {
            crate::blocks::shape::shape_at(self, pos)
        }
    }

    impl BlockAccess for Yard {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.at(pos)
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.states.get(&pos).cloned().unwrap_or_default()
        }

        fn holds(&self, _pos: IVec3) -> bool {
            true
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            let had = self.at(pos).is_some();
            self.set(pos, None);
            // A removed block takes its states with it, as in the made world.
            self.states.remove(&pos);
            had
        }

        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            if !self.at(pos).is_none_or(is_replaceable) {
                return false;
            }
            self.set(pos, Some(id));
            true
        }

        /// The yard keeps the items dropped in `dropped`; the broken blocks'
        /// drops are also seen through `BlockBroken`.
        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.dropped.push((pos, stack));
        }
    }

    impl BlockEditor for Yard {
        fn put_block_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
            if !self.put_block(pos, id) {
                return false;
            }
            if !states.is_empty() {
                self.states.insert(pos, states.clone());
            }
            true
        }

        fn set_block_states(&mut self, pos: IVec3, states: &BlockStates) -> bool {
            if self.at(pos).is_none() {
                return false;
            }
            self.states.insert(pos, states.clone());
            true
        }

        fn light(&self, _pos: IVec3) -> PlaceLight {
            self.light.unwrap_or(PlaceLight::OPEN)
        }
    }

    /// The block under the player's feet at the start of `Yard`.
    const UNDER_FEET: IVec3 = IVec3::new(0, 64, 0);

    /// The ticks run so far, and every block broken so far.
    #[derive(Resource, Default)]
    struct Seen {
        ticks: u32,
        broken: Vec<breaking::BlockBroken>,
        doors_used: Vec<placing::DoorUsed>,
    }

    fn see(
        mut seen: ResMut<Seen>,
        mut broken: MessageReader<breaking::BlockBroken>,
        mut doors: MessageReader<placing::DoorUsed>,
    ) {
        seen.ticks += 1;
        seen.broken.extend(broken.read().cloned());
        seen.doors_used.extend(doors.read().copied());
    }

    /// A test app with the player in `Yard`, in `mode`; each update runs one
    /// tick.
    fn app_in_the_yard(mode: GameMode, yard: Yard) -> App {
        app_in_the_yard_with(mode, yard, ())
    }

    /// [`app_in_the_yard`] with the further plugins `extra`, added before
    /// the player enters the world.
    pub(crate) fn app_in_the_yard_with<M>(
        mode: GameMode,
        yard: Yard,
        extra: impl Plugins<M>,
    ) -> App {
        let mut app = App::new();
        app.init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(crate::tick::TICK))
            .init_state::<AppState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(yard)
            .play_in(mode)
            .init_resource::<Seen>()
            .add_plugins((
                PlayerPlugin,
                local::LocalPlayerPlugin,
                GroundPlugin::<Yard>::default(),
                BlockEditingPlugin::<Yard>::default(),
            ))
            .add_plugins(extra)
            .add_systems(FixedUpdate, see.after(breaking::break_pointed::<Yard>));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// Turns the player to `yaw` and `pitch` and lets pointing follow.
    fn face(app: &mut App, yaw: f32, pitch: f32) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.yaw = yaw;
            body.pitch = pitch;
        }
        app.update();
    }

    fn look_down(app: &mut App) {
        face(app, 0.0, -std::f32::consts::FRAC_PI_2);
    }

    /// Looks east (+X), level: yaw -90 degrees turns from -Z to +X.
    pub(crate) fn look_east(app: &mut App) {
        face(app, -std::f32::consts::FRAC_PI_2, 0.0);
    }

    /// Holds the left mouse button for `ticks` more ticks.
    fn hold_left(app: &mut App, ticks: u32) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        let until = app.world().resource::<Seen>().ticks + ticks;
        while app.world().resource::<Seen>().ticks < until {
            app.update();
        }
    }

    fn release_left(app: &mut App) {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
    }

    fn block(app: &App, pos: IVec3) -> Option<String> {
        app.world().resource::<Yard>().at(pos).map(str::to_owned)
    }

    fn broken(app: &App) -> Vec<breaking::BlockBroken> {
        app.world().resource::<Seen>().broken.clone()
    }

    /// The ticks a breaking time of `millis` milliseconds lasts, one tick
    /// being 0.05 s (`game-mechanics/BREAKING-TIMES.md`, Time).
    fn ticks_of(millis: u32) -> u32 {
        millis / 50
    }

    pub(crate) fn yard_with(pos: IVec3, id: &str) -> Yard {
        let mut yard = Yard::default();
        yard.set(pos, Some(id));
        yard
    }

    /// Holds the left button on the block under the feet for one tick less
    /// than `millis`, checks it is still there, then one more tick and checks
    /// it is gone: a block whose breaking time is T ticks breaks on the T-th
    /// tick the button is held (`game-mechanics/BREAKING-TIMES.md`, Break
    /// progress: Break tick).
    fn breaks_after(app: &mut App, millis: u32) {
        look_down(app);
        let before = block(app, UNDER_FEET);
        assert!(before.is_some(), "a block is under the feet");
        hold_left(app, ticks_of(millis) - 1);
        assert_eq!(block(app, UNDER_FEET), before, "not yet broken");
        hold_left(app, 1);
        assert_eq!(block(app, UNDER_FEET), None, "broken after {millis} ms");
    }

    /// The exhaustion the player has taken on and not yet spent, in units.
    fn units(app: &mut App) -> u32 {
        let mut hungers = app.world_mut().query::<&hunger::PlayerHunger>();
        let found: Vec<_> = hungers.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player");
        found[0].exhaustion + found[0].work
    }

    /// The exhaustion taken on since `before` (a [`units`] and the ticks run
    /// then), time's steady 10 units a tick left out. Only for spans in which
    /// no saturation point is used up and the bar stays full.
    fn work_since(app: &mut App, before: (u32, u32)) -> u32 {
        let ticks = app.world().resource::<Seen>().ticks - before.1;
        units(app) - before.0 - 10 * ticks
    }

    fn now(app: &mut App) -> (u32, u32) {
        (units(app), app.world().resource::<Seen>().ticks)
    }

    #[test]
    fn breaking_a_block_by_hand_adds_0_005_exhaustion() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: break
        // a block 0.005, which is 15 units of 1/3000.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        look_down(&mut app);
        let before = now(&mut app);
        hold_left(&mut app, ticks_of(750));
        release_left(&mut app);
        assert_eq!(block(&app, UNDER_FEET), None, "the block broke");
        assert_eq!(work_since(&mut app, before), 15);
    }

    #[test]
    fn a_click_on_a_creature_adds_0_1_exhaustion() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: hit
        // 0.1, which is 300 units.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        let creature = creature_ahead(&mut app, 2.0);
        set_health(&mut app, creature, 20.0);
        app.update();
        let before = now(&mut app);
        click(&mut app);
        assert_eq!(health(&app, creature), Some(19.0), "the hit landed");
        assert_eq!(work_since(&mut app, before), 300);
    }

    #[test]
    fn running_adds_0_1_exhaustion_per_block_run() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger:
        // running 0.1 per block, which is 300 units.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        look_east(&mut app);
        press_for_a_frame(&mut app, KeyCode::KeyW);
        keys(&mut app).release(KeyCode::KeyW);
        app.update();
        press_for_a_frame(&mut app, KeyCode::KeyW);
        // Running now; the run is measured from here.
        for _ in 0..3 {
            app.update();
        }
        let ticks = 10;
        let from = player_body(&mut app).feet;
        let before = now(&mut app);
        for _ in 0..ticks {
            app.update();
        }
        let body = player_body(&mut app);
        assert!(body.running, "the player runs");
        let blocks = Vec2::new(body.feet.x - from.x, body.feet.z - from.z).length();
        let work = work_since(&mut app, before) as f32;
        // Each tick's run is rounded to a whole unit.
        assert!(
            (work - blocks * 300.0).abs() <= ticks as f32 / 2.0 + 1.0,
            "{work} units for {blocks} blocks"
        );
    }

    #[test]
    fn holding_left_click_on_dirt_by_hand_breaks_it_after_0_75_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand", Hand: 0.75.
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        breaks_after(&mut app, 750);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(
            broken[0].drops,
            vec![ItemStack::new("wanderlands:item:dirt", 1)]
        );
    }

    #[test]
    fn a_broken_log_gives_the_item_of_its_tree_type() {
        // specification/ITEMS.md, Wood and planks: a birch log gives birch
        // wood, one item kind with a tree-type state; the orientation is a
        // state of the placed block only.
        let log = crate::blocks::kinds::wood::WoodKind::Log.id();
        let item = crate::blocks::state::tree_states("birch");
        let placed = item.clone().with(ORIENTATION, "x");
        assert!(placed.is_ok(), "x is a valid orientation");
        let placed = placed.unwrap_or_default();
        let mut yard = yard_with(UNDER_FEET, log);
        yard.states.insert(UNDER_FEET, placed);
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        look_down(&mut app);
        hold_left(&mut app, 1);
        let wood = ItemStack::of_block(log, 1).with_states(item);
        assert_eq!(broken(&app)[0].drops, vec![wood]);
    }

    /// A place where the drop roll of `breaking` gives a sapling to leaves
    /// broken with the scissors before any play time has passed.
    const SAPLING_PLACE: IVec3 = IVec3::new(1, 66, -2);

    /// Turns the player to look at the middle of the block at `pos`, of its
    /// own shape where it does not fill its square, from
    /// the eyes of the player standing at the start of `Yard`.
    fn look_at(app: &mut App, pos: IVec3) {
        let eyes = Vec3::new(0.5, 66.62, 0.5);
        let middle = match app.world().resource::<Yard>().shape(pos) {
            // A door's panel and a bed reach into the next square.
            crate::blocks::shape::Shape::Boxes(boxes) => {
                let in_square = |at: Vec3| at.clamp(Vec3::ZERO, Vec3::ONE);
                in_square(boxes[0].0).midpoint(in_square(boxes[0].1))
            }
            _ => Vec3::splat(0.5),
        };
        let to = pos.as_vec3() + middle - eyes;
        face(app, (-to.x).atan2(-to.z), to.y.atan2(to.x.hypot(to.z)));
    }

    /// What breaking birch leaves at `SAPLING_PLACE` in the player's hand
    /// gives, with `stacks` in the hotbar and the first slot in hand.
    fn leaves_broken_holding(stacks: &[(usize, ItemStack)]) -> Vec<ItemStack> {
        let mut yard = yard_with(SAPLING_PLACE, crate::blocks::kinds::leaves::ID);
        yard.states
            .insert(SAPLING_PLACE, crate::blocks::state::tree_states("birch"));
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        holding(&mut app, stacks, 0);
        look_at(&mut app, SAPLING_PLACE);
        hold_left(&mut app, 1);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "the leaves are broken");
        broken[0].drops.clone()
    }

    #[test]
    fn leaves_broken_with_the_scissors_in_hand_give_their_drop() {
        // Issue #608. specification/BLOCKS.md, Breaking rules: leaves give
        // their drop to the scissors; game-mechanics/MISC.md, Trees: leaves
        // and saplings. At this place the roll gives a sapling.
        let birch = crate::blocks::state::tree_states("birch");
        let drops = leaves_broken_holding(&[(0, ItemStack::new("wanderlands:item:scissors", 1))]);
        assert_eq!(
            drops,
            vec![ItemStack::new("wanderlands:item:sapling", 1).with_states(birch)]
        );
    }

    #[test]
    fn leaves_broken_by_hand_give_nothing() {
        // specification/BLOCKS.md, Breaking rules: the hand gets no drop
        // from leaves, at the place where the scissors get a sapling.
        assert_eq!(leaves_broken_holding(&[]), vec![]);
    }

    #[test]
    fn holding_left_click_on_stone_with_a_wooden_pickaxe_breaks_it_after_1_15_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Wood: 1.15.
        let yard = yard_with(UNDER_FEET, "wanderlands:block:stone");
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:wood_pickaxe", 1))],
            0,
        );
        breaks_after(&mut app, 1150);
        assert_eq!(
            broken(&app)[0].drops,
            vec![ItemStack::new("wanderlands:item:cobblestone", 1)],
            "a pickaxe collects stone"
        );
    }

    #[test]
    fn a_pickaxe_in_a_hotbar_slot_not_in_hand_leaves_stone_to_the_hand() {
        // specification/ITEMS.md, Tools: the tool in hand breaks faster;
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Hand: 7.5, no drop.
        let yard = yard_with(UNDER_FEET, "wanderlands:block:stone");
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:wood_pickaxe", 1))],
            1,
        );
        breaks_after(&mut app, 7500);
        assert_eq!(broken(&app)[0].drops, vec![], "stone by hand gives nothing");
    }

    #[test]
    fn in_creative_a_breakable_block_breaks_at_once() {
        // specification/GAME-MODES.md, Creative: one tick of holding.
        let yard = yard_with(UNDER_FEET, "wanderlands:block:stone");
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        look_down(&mut app);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, UNDER_FEET), None);
    }

    /// The ticks a player holds the button to dig through three blocks of dirt ahead.
    fn ticks_through_three_blocks(mode: GameMode) -> u32 {
        let mut yard = Yard::default();
        let wall = [1, 2, 3].map(|x| IVec3::new(x, 66, 0));
        for block in wall {
            yard.set(block, Some("wanderlands:block:dirt"));
        }
        let mut app = app_in_the_yard(mode, yard);
        look_east(&mut app);
        let ticks = (1..200).find(|_| {
            hold_left(&mut app, 1);
            wall.iter().all(|&at| block(&app, at).is_none())
        });
        ticks.unwrap_or_default()
    }

    // game-mechanics/BREAKING-TIMES.md, Pause and slowdown: 6 ticks before the next block
    // begins to break, and none in creative mode. Dirt takes 15 ticks by hand.
    #[test]
    fn a_player_who_digs_on_pauses_after_each_block_but_not_in_creative_mode() {
        assert_eq!(
            ticks_through_three_blocks(GameMode::Survival),
            3 * 15 + 2 * 6
        );
        assert_eq!(ticks_through_three_blocks(GameMode::Creative), 3);
    }

    // game-mechanics/BREAKING-TIMES.md, Pause and slowdown: 5 times 0.75 s.
    #[test]
    fn a_player_with_the_head_under_water_breaks_dirt_in_five_times_the_time() {
        let yard = yard_with(IVec3::new(0, 66, 0), crate::blocks::breaking::WATER_ID);
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        breaks_after(&mut app, 5 * 750);
    }

    #[test]
    fn bedrock_never_breaks_in_survival_or_creative() {
        for mode in [GameMode::Survival, GameMode::Creative] {
            let yard = yard_with(UNDER_FEET, "wanderlands:block:bedrock");
            let mut app = app_in_the_yard(mode, yard);
            look_down(&mut app);
            // 20 s: longer than any breaking time but obsidian's.
            hold_left(&mut app, ticks_of(20_000));
            assert_eq!(
                block(&app, UNDER_FEET).as_deref(),
                Some("wanderlands:block:bedrock"),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_block_beyond_the_reach_for_blocks_is_not_broken() {
        // Its near face is 5.5 blocks from the eyes, beyond the survival
        // reach of 4.5 (game-mechanics/PLAYER.md, Reach).
        let far = IVec3::new(6, 66, 0);
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(far, "wanderlands:block:dirt"));
        look_east(&mut app);
        hold_left(&mut app, ticks_of(750) * 2);
        assert_eq!(block(&app, far).as_deref(), Some("wanderlands:block:dirt"));
    }

    /// A block east of the player at eye level, three places away.
    pub(crate) const AHEAD: IVec3 = IVec3::new(3, 66, 0);
    /// The place on its west side, which the player looks at.
    const BEFORE_AHEAD: IVec3 = IVec3::new(2, 66, 0);

    fn right_click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Right);
        mouse.clear();
        app.update();
    }

    const COBBLESTONE: &str = "wanderlands:block:cobblestone";

    /// Gives the player an inventory with `stacks` in the hotbar slots of
    /// their numbers and the hotbar slot `selected` in hand.
    fn holding(app: &mut App, stacks: &[(usize, ItemStack)], selected: usize) {
        let mut hotbar: [Option<ItemStack>; crate::inventory::HOTBAR_SLOTS] = Default::default();
        for (slot, stack) in stacks {
            hotbar[*slot] = Some(stack.clone());
        }
        app.give(crate::inventory::Inventory::from_slots(
            hotbar,
            Default::default(),
            selected,
        ));
    }

    fn hotbar_slot(app: &App, slot: usize) -> Option<ItemStack> {
        app.own::<crate::inventory::Inventory>().hotbar()[slot].clone()
    }

    #[test]
    fn a_right_click_places_the_block_in_hand_against_the_side_looked_at() {
        // specification/PLAYER.md, Breaking and placing blocks: the block in
        // hand goes against the side of the block looked at.
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
    }

    #[test]
    fn a_block_placed_at_a_replaceable_block_goes_in_its_place() {
        // specification/BLOCKS.md, Replaceable: the block placed takes the
        // place of the replaceable one, such as a fire or high grass.
        for gives_way in [FIRE_ID, "wanderlands:block:high_grass"] {
            let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, gives_way));
            holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(block(&app, AHEAD).as_deref(), Some(COBBLESTONE));
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{gives_way}");
        }
    }

    #[test]
    fn hitting_a_fire_puts_it_out_at_once_and_it_drops_nothing() {
        // specification/FIRE.md, How fire goes out.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, FIRE_ID));
        look_east(&mut app);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, AHEAD), None);
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![]);
    }

    #[test]
    fn in_survival_placing_a_block_uses_up_one_item() {
        // specification/GAME-MODES.md, Survival: placing a block uses up one
        // item of it.
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::of_block(COBBLESTONE, 2))
        );
    }

    #[test]
    fn in_survival_placing_the_last_item_empties_the_slot() {
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 1))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
        assert_eq!(hotbar_slot(&app, 0), None);
    }

    #[test]
    fn in_creative_placing_a_block_uses_up_no_item() {
        // specification/GAME-MODES.md, Creative: placing a block does not
        // use up the item.
        let mut app = app_in_the_yard(
            GameMode::Creative,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(COBBLESTONE));
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::of_block(COBBLESTONE, 3))
        );
    }

    #[test]
    fn the_block_placed_is_the_one_in_the_selected_hotbar_slot() {
        // specification/ITEMS.md: the item in the chosen hotbar slot is the
        // item in hand. Planks keep their tree type when placed.
        let birch = crate::blocks::state::tree_states("birch");
        let planks = ItemStack::new("wanderlands:item:planks", 4).with_states(birch.clone());
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(
            &mut app,
            &[(0, ItemStack::of_block(COBBLESTONE, 3)), (4, planks)],
            4,
        );
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(
            block(&app, BEFORE_AHEAD).as_deref(),
            Some("wanderlands:block:planks")
        );
        let yard = app.world().resource::<Yard>();
        assert_eq!(yard.block_states(BEFORE_AHEAD), birch, "birch planks");
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::of_block(COBBLESTONE, 3))
        );
    }

    #[test]
    fn a_placed_log_lies_along_the_direction_away_from_the_player() {
        // specification/BLOCKS.md, Log orientation: a log placed east of the
        // player, out of their column, lies along x.
        let log = crate::blocks::kinds::wood::WoodKind::Log.id();
        let item =
            ItemStack::of_block(log, 1).with_states(crate::blocks::state::tree_states("oak"));
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, item)], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(log));
        let states = app.world().resource::<Yard>().block_states(BEFORE_AHEAD);
        assert_eq!(states.get(crate::blocks::state::TREE_TYPE), Some("oak"));
        assert_eq!(states.get(ORIENTATION), Some("x"));
    }

    const TILLED_DIRT: &str = "wanderlands:block:tilled_dirt";

    fn iron_hoe() -> ItemStack {
        ItemStack::new("wanderlands:item:iron_hoe", 1)
    }

    #[test]
    fn a_hoe_turns_dirt_into_tilled_dirt_and_is_kept() {
        // specification/ITEMS.md, Hoe; issue #712.
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(TILLED_DIRT));
        assert_eq!(block(&app, BEFORE_AHEAD), None, "nothing is placed");
        // specification/TOOLS-AND-WEAPONS.md, Wear: one use for each block.
        assert_eq!(hotbar_slot(&app, 0), Some(iron_hoe().with_wear(1)));
    }

    /// Breaks the block under the feet, which breaks at once, in `mode` with
    /// `item` in hand, with a torch on the block's west side.
    fn break_with(mode: GameMode, item: ItemStack) -> App {
        let torch = UNDER_FEET - IVec3::X;
        let mut yard = yard_with(UNDER_FEET, crate::blocks::kinds::snow::SNOW_ID);
        let whole = crate::blocks::kinds::snow::layer_states(8);
        yard.states.insert(UNDER_FEET, whole);
        yard.set(torch, Some(crate::blocks::kinds::torch::ID));
        if let Ok(states) = BlockStates::new().with(crate::blocks::state::FACING, "west") {
            yard.states.insert(torch, states);
        }
        let mut app = app_in_the_yard(mode, yard);
        holding(&mut app, &[(0, item)], 0);
        look_at(&mut app, UNDER_FEET);
        hold_left(&mut app, 1);
        release_left(&mut app);
        assert_eq!(broken(&app).len(), 2, "the block and the torch on it");
        app
    }

    #[test]
    fn a_broken_block_wears_a_tool_or_sword_by_one_use_but_not_in_creative() {
        // specification/TOOLS-AND-WEAPONS.md, Wear. That a torch coming down
        // with its block costs no use is our reading: no spec says it.
        for id in [
            "wanderlands:item:wood_shovel",
            "wanderlands:item:wood_sword",
        ] {
            for (mode, wear) in [(GameMode::Survival, 1), (GameMode::Creative, 0)] {
                let new = ItemStack::new(id, 1);
                let app = break_with(mode, new.clone());
                let expected = Some(new.with_wear(wear));
                assert_eq!(hotbar_slot(&app, 0), expected, "{id} in {mode:?}");
            }
        }
    }

    #[test]
    fn a_tool_that_breaks_is_gone_and_is_heard() {
        // specification/TOOLS-AND-WEAPONS.md, Wear; the wood shovel lasts 59
        // uses (game-mechanics/TOOLS-AND-WEAPONS.md, Wear).
        let shovel = ItemStack::new("wanderlands:item:wood_shovel", 1).with_wear(58);
        let app = break_with(GameMode::Survival, shovel);
        assert_eq!(hotbar_slot(&app, 0), None);
        let sounds = app
            .world()
            .resource::<Messages<crate::player::events::PlayerDid>>();
        let heard = sounds.iter_current_update_messages();
        let heard: Vec<_> = heard.map(|did| did.event).collect();
        assert_eq!(heard, [crate::player::events::PlayerEvent::ToolBreaks]);
    }

    const LOG: &str = "wanderlands:block:log";

    /// The lowest log of the trunk of [`yard_with_a_tree`] that the player
    /// sees: the trunk stands ahead of them on the ground.
    const TRUNK_FOOT: IVec3 = IVec3::new(2, 65, 0);

    /// A yard with an oak trunk two by two logs wide and `height` high,
    /// grown as part of a tree.
    fn yard_with_a_tree(height: i32) -> Yard {
        let mut yard = Yard::default();
        for y in 0..height {
            for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                put_log(&mut yard, TRUNK_FOOT + IVec3::new(x, y, z), true);
            }
        }
        yard
    }

    /// Puts an upright oak log at `pos`, one that `grew` as part of a tree or
    /// one without the grown state, as a placed one and one of an old save.
    fn put_log(yard: &mut Yard, pos: IVec3, grew: bool) {
        use crate::blocks::tree_type::TreeType;
        use crate::worldgen::features::trees::grown_states;

        let states = if grew {
            grown_states(LOG, TreeType::Oak).unwrap_or_default()
        } else {
            crate::blocks::state::tree_states("oak")
        };
        assert!(yard.put_block_with_states(pos, LOG, &states));
    }

    /// Holds the break button on the log at `pos` of `yard` for `ticks`
    /// ticks, with `item` in hand, ducking if `ducks`.
    fn chop(
        mode: GameMode,
        yard: Yard,
        pos: IVec3,
        item: ItemStack,
        ducks: bool,
        ticks: u32,
    ) -> App {
        let mut app = app_in_the_yard(mode, yard);
        holding(&mut app, &[(0, item)], 0);
        if ducks {
            keys(&mut app).press(KeyCode::ControlLeft);
            app.update();
        }
        look_at(&mut app, pos);
        hold_left(&mut app, ticks);
        release_left(&mut app);
        app
    }

    fn tool(id: &str) -> ItemStack {
        ItemStack::new(id, 1)
    }

    /// The ticks an iron axe needs for `logs` logs: 0.5 s for one
    /// (`game-mechanics/BREAKING-TIMES.md`, Breaking times), and half of that
    /// more for each further one (Felling a tree).
    fn iron_ticks(logs: u32) -> u32 {
        5 * (logs + 1)
    }

    #[test]
    fn an_axe_fells_every_log_that_is_not_lower_and_each_drops_where_it_was() {
        // specification/BLOCKS.md, Trees, Felling a tree.
        let axe = tool("wanderlands:item:iron_axe");
        let struck = TRUNK_FOOT + IVec3::Y;
        let yard = yard_with_a_tree(4);
        let app = chop(GameMode::Survival, yard, struck, axe, false, iron_ticks(12));
        let mut dropped = Vec::new();
        for (pos, stack) in &app.world().resource::<Yard>().dropped {
            assert_eq!(
                (stack.id.as_str(), stack.count),
                ("wanderlands:item:log", 1)
            );
            dropped.push(pos.to_array());
        }
        dropped.sort_unstable();
        let mut above = Vec::new();
        for (x, z) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let foot = TRUNK_FOOT + IVec3::new(x, 0, z);
            assert_eq!(block(&app, foot).as_deref(), Some(LOG), "lower: {foot}");
            for y in 1..4 {
                let pos = foot + IVec3::Y * y;
                assert_eq!(block(&app, pos), None, "{pos}");
                above.push(pos.to_array());
            }
        }
        above.sort_unstable();
        assert_eq!(dropped, above);
    }

    #[test]
    fn a_felled_tree_leaves_placed_logs_and_the_grown_logs_behind_them() {
        // specification/BLOCKS.md, Trees, Felling a tree: only through other
        // grown logs.
        let placed = TRUNK_FOOT + IVec3::new(0, 1, -1);
        let behind = placed - IVec3::Z;
        let mut yard = yard_with_a_tree(2);
        put_log(&mut yard, placed, false);
        put_log(&mut yard, behind, true);
        let axe = tool("wanderlands:item:iron_axe");
        let ticks = iron_ticks(8);
        let app = chop(GameMode::Survival, yard, TRUNK_FOOT, axe, false, ticks);
        assert_eq!(broken(&app).len(), 8, "the trunk is felled");
        for pos in [placed, behind] {
            assert_eq!(block(&app, pos).as_deref(), Some(LOG), "{pos}");
        }
    }

    #[test]
    fn a_placed_log_breaks_alone_with_an_axe() {
        // specification/BLOCKS.md, Trees, Felling a tree: a placed log, or
        // one whose history is not known, is no grown log.
        let mut yard = Yard::default();
        put_log(&mut yard, TRUNK_FOOT, false);
        put_log(&mut yard, TRUNK_FOOT + IVec3::Y, true);
        let axe = tool("wanderlands:item:iron_axe");
        let ticks = iron_ticks(1);
        let app = chop(GameMode::Survival, yard, TRUNK_FOOT, axe, false, ticks);
        let places: Vec<IVec3> = broken(&app).iter().map(|b| b.pos).collect();
        assert_eq!(places, [TRUNK_FOOT]);
    }

    #[test]
    fn felling_takes_half_the_time_of_a_log_more_for_each_further_log() {
        // game-mechanics/BREAKING-TIMES.md, Felling a tree. The gold axe
        // takes 0.25 s for one log, so 0.375 s for two, rounded up to 8 ticks
        // (Time), and 0.5 s for three.
        for (logs, ticks) in [(1, 5), (2, 8), (3, 10)] {
            for (held, down) in [(ticks - 1, 0), (ticks, logs)] {
                let mut yard = Yard::default();
                for y in 0..logs {
                    put_log(&mut yard, TRUNK_FOOT + IVec3::Y * y, true);
                }
                let axe = tool("wanderlands:item:gold_axe");
                let app = chop(GameMode::Survival, yard, TRUNK_FOOT, axe, false, held);
                let broken = broken(&app).len();
                assert_eq!(broken, down as usize, "{logs} logs, {held} ticks");
            }
        }
    }

    #[test]
    fn each_felled_log_wears_the_axe_by_one_use() {
        // game-mechanics/BREAKING-TIMES.md, Felling a tree.
        let axe = tool("wanderlands:item:iron_axe");
        let (yard, ticks) = (yard_with_a_tree(2), iron_ticks(8));
        let app = chop(
            GameMode::Survival,
            yard,
            TRUNK_FOOT,
            axe.clone(),
            false,
            ticks,
        );
        assert_eq!(hotbar_slot(&app, 0), Some(axe.with_wear(8)));
    }

    #[test]
    fn the_whole_tree_comes_down_when_the_axe_breaks_partway() {
        // specification/BLOCKS.md, Trees, Felling a tree. The iron axe lasts
        // 250 uses (game-mechanics/TOOLS-AND-WEAPONS.md, Wear).
        let axe = tool("wanderlands:item:iron_axe").with_wear(247);
        let (yard, ticks) = (yard_with_a_tree(2), iron_ticks(8));
        let app = chop(GameMode::Survival, yard, TRUNK_FOOT, axe, false, ticks);
        assert_eq!(hotbar_slot(&app, 0), None, "the axe broke");
        assert_eq!(broken(&app).len(), 8);
    }

    #[test]
    fn a_ducking_player_and_one_without_an_axe_break_one_log_in_its_own_time() {
        // specification/BLOCKS.md, Trees, Felling a tree; the times of a log
        // with the iron axe and by hand: game-mechanics/BREAKING-TIMES.md.
        for (item, ducks, ticks) in [
            ("wanderlands:item:iron_axe", true, 10),
            ("wanderlands:item:iron_shovel", false, 60),
        ] {
            let yard = yard_with_a_tree(2);
            let item = tool(item);
            let app = chop(GameMode::Survival, yard, TRUNK_FOOT, item, ducks, ticks);
            let places: Vec<IVec3> = broken(&app).iter().map(|b| b.pos).collect();
            assert_eq!(places, [TRUNK_FOOT], "ducking: {ducks}");
        }
    }

    #[test]
    fn in_creative_an_axe_fells_a_tree_at_once_unless_the_player_ducks() {
        // specification/BLOCKS.md, Trees, Felling a tree.
        for (ducks, down) in [(false, 8), (true, 1)] {
            let axe = tool("wanderlands:item:iron_axe");
            let yard = yard_with_a_tree(2);
            let app = chop(GameMode::Creative, yard, TRUNK_FOOT, axe, ducks, 1);
            assert_eq!(broken(&app).len(), down, "ducking: {ducks}");
        }
    }

    #[test]
    fn a_hit_wears_the_item_in_hand_unless_the_short_protection_ignores_it() {
        // specification/TOOLS-AND-WEAPONS.md, Wear and Short protection.
        // Creative mode wears nothing.
        for id in ["wanderlands:item:wood_sword", "wanderlands:item:wood_axe"] {
            for (mode, wear) in [
                (GameMode::Survival, [1, 1, 2]),
                (GameMode::Creative, [0; 3]),
            ] {
                let mut app = app_in_the_world();
                app.play_in(mode);
                holding(&mut app, &[(0, ItemStack::new(id, 1))], 0);
                let creature = creature_ahead(&mut app, 0.5);
                set_health(&mut app, creature, 100.0);
                app.update();
                let mut worn = || {
                    click(&mut app);
                    let worn = hotbar_slot(&app, 0).map(|item| item.wear);
                    (worn, health(&app, creature))
                };
                let (first, hurt) = worn();
                let (ignored, still) = worn();
                assert_eq!(hurt, still, "the second hit is ignored");
                wait_out_the_protection(&mut app);
                click(&mut app);
                let last = hotbar_slot(&app, 0).map(|item| item.wear);
                assert_eq!([first, ignored, last], wear.map(Some), "{id} in {mode:?}");
            }
        }
    }

    #[test]
    fn a_hoe_turns_a_grass_block_into_tilled_dirt_and_leaves_stone() {
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:grass_block"),
        );
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(TILLED_DIRT));
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, COBBLESTONE));
        holding(&mut app, &[(0, iron_hoe())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD).as_deref(), Some(COBBLESTONE));
    }

    #[test]
    fn a_hoe_does_nothing_to_ground_with_anything_above_it() {
        // specification/BLOCKS.md, Tilled dirt: a plant or anything else in
        // the place above stops the hoe.
        for ground in ["wanderlands:block:dirt", "wanderlands:block:grass_block"] {
            for above in ["wanderlands:block:high_grass", COBBLESTONE] {
                let mut yard = yard_with(AHEAD, ground);
                yard.set(AHEAD + IVec3::Y, Some(above));
                let mut app = app_in_the_yard(GameMode::Survival, yard);
                holding(&mut app, &[(0, iron_hoe())], 0);
                look_east(&mut app);
                right_click(&mut app);
                assert_eq!(block(&app, AHEAD).as_deref(), Some(ground), "{above}");
                assert_eq!(block(&app, AHEAD + IVec3::Y).as_deref(), Some(above));
                assert_eq!(hotbar_slot(&app, 0), Some(iron_hoe()));
            }
        }
    }

    /// The block of the ground that `look_at` points at from above, and the
    /// place on it.
    const PLANTING_GROUND: IVec3 = IVec3::new(2, 64, 0);
    const PLANTING_PLACE: IVec3 = IVec3::new(2, 65, 0);

    fn birch_saplings(count: u32) -> ItemStack {
        ItemStack::new("wanderlands:item:sapling", count)
            .with_states(crate::blocks::state::tree_states("birch"))
    }

    /// The player with 3 birch saplings, after a right click on the top of
    /// `ground`.
    fn sapling_used_on(mode: GameMode, ground: &str) -> App {
        let mut app = app_in_the_yard(mode, yard_with(PLANTING_GROUND, ground));
        holding(&mut app, &[(0, birch_saplings(3))], 0);
        look_at(&mut app, PLANTING_GROUND);
        right_click(&mut app);
        app
    }

    #[test]
    fn a_sapling_is_planted_on_a_grass_block_or_dirt_and_keeps_its_tree_type() {
        // specification/BLOCKS.md, Sapling: placed on a grass block or dirt;
        // creative uses nothing up (specification/GAME-MODES.md).
        for ground in ["wanderlands:block:grass_block", "wanderlands:block:dirt"] {
            for (mode, left) in [(GameMode::Survival, 2), (GameMode::Creative, 3)] {
                let app = sapling_used_on(mode, ground);
                assert_eq!(
                    block(&app, PLANTING_PLACE).as_deref(),
                    Some("wanderlands:block:sapling"),
                    "{ground} in {mode:?}"
                );
                let states = app.world().resource::<Yard>().block_states(PLANTING_PLACE);
                assert_eq!(states.get(crate::blocks::state::TREE_TYPE), Some("birch"));
                assert_eq!(hotbar_slot(&app, 0), Some(birch_saplings(left)));
            }
        }
    }

    #[test]
    fn a_sapling_is_not_planted_on_other_ground_and_none_is_used_up() {
        // specification/BLOCKS.md, Sapling: on a grass block or dirt.
        for ground in [
            "wanderlands:block:stone",
            "wanderlands:block:sand",
            TILLED_DIRT,
        ] {
            let app = sapling_used_on(GameMode::Survival, ground);
            assert_eq!(block(&app, PLANTING_PLACE), None, "{ground}");
            assert_eq!(hotbar_slot(&app, 0), Some(birch_saplings(3)), "{ground}");
        }
    }

    #[test]
    fn a_planted_sapling_breaks_at_once_by_hand_and_gives_its_own_sapling() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch".
        let mut app = sapling_used_on(GameMode::Survival, "wanderlands:block:dirt");
        look_at(&mut app, PLANTING_PLACE);
        hold_left(&mut app, 1);
        assert_eq!(
            block(&app, PLANTING_PLACE),
            None,
            "broken on the first tick"
        );
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![birch_saplings(1)]);
    }

    #[test]
    fn a_sapling_breaks_with_the_block_under_it_and_gives_its_own_sapling() {
        // game-mechanics/BLOCKS.md, Blocks: plants: a plant needs the block
        // under it.
        let mut yard = yard_with(AHEAD, "wanderlands:block:dirt");
        let above = AHEAD + IVec3::Y;
        yard.set(above, Some("wanderlands:block:sapling"));
        yard.states
            .insert(above, crate::blocks::state::tree_states("birch"));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        look_east(&mut app);
        hold_left(&mut app, ticks_of(750));
        assert_eq!(block(&app, AHEAD), None);
        assert_eq!(block(&app, above), None);
        let broken = broken(&app);
        assert!(
            broken.iter().any(|one| one.drops == [birch_saplings(1)]),
            "{broken:?}"
        );
    }

    #[test]
    fn wheat_seeds_used_on_tilled_dirt_grow_into_a_planted_wheat_crop() {
        // specification/BLOCKS.md, Crops: wheat is planted from wheat seeds
        // on tilled dirt; planting uses up one seeds in survival.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TILLED_DIRT));
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:wheat_seeds", 3))],
            0,
        );
        look_east(&mut app);
        right_click(&mut app);
        let above = AHEAD + IVec3::Y;
        assert_eq!(
            block(&app, above).as_deref(),
            Some("wanderlands:block:wheat_crop")
        );
        let states = app.world().resource::<Yard>().block_states(above);
        assert_eq!(states.get(crate::blocks::state::GROWTH_STAGE), Some("0"));
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:item:wheat_seeds", 2))
        );
    }

    #[test]
    fn a_crop_is_planted_only_at_light_level_8_or_more() {
        // game-mechanics/CROPS.md, Crops; the light level is the higher of
        // the light from the sky at this time and the light from blocks.
        let (noon, midnight) = (6_000, 18_000);
        for (item, crop) in [
            ("wheat_seeds", CROPS[0]),
            ("potato", CROPS[1]),
            ("carrot", CROPS[2]),
        ] {
            for (time, sky_by_day, blocks, planted) in [
                (noon, 15, 0, true),
                (noon, 8, 0, true),
                (noon, 7, 0, false),
                (midnight, 15, 0, false),
                (midnight, 15, 7, false),
                (midnight, 15, 8, true),
            ] {
                let mut yard = yard_with(AHEAD, TILLED_DIRT);
                yard.light = Some(PlaceLight { sky_by_day, blocks });
                let mut app = app_in_the_yard(GameMode::Survival, yard);
                app.insert_resource(crate::day_night::PlayTime {
                    start: time,
                    ticks: 0,
                    ..default()
                });
                let item = format!("wanderlands:item:{item}");
                holding(&mut app, &[(0, ItemStack::new(&item, 3))], 0);
                look_east(&mut app);
                right_click(&mut app);
                let case = format!("{item} at {time}, sky {sky_by_day}, blocks {blocks}");
                assert_eq!(
                    block(&app, AHEAD + IVec3::Y).as_deref(),
                    planted.then_some(crop),
                    "{case}"
                );
                let left = if planted { 2 } else { 3 };
                assert_eq!(
                    hotbar_slot(&app, 0),
                    Some(ItemStack::new(&item, left)),
                    "{case}"
                );
            }
        }
    }

    #[test]
    fn a_potato_is_not_planted_on_plain_dirt() {
        // specification/BLOCKS.md, Crops: only on tilled dirt.
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:potato", 3))],
            0,
        );
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, AHEAD + IVec3::Y), None);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:item:potato", 3))
        );
    }

    const CROPS: [&str; 3] = [
        "wanderlands:block:wheat_crop",
        "wanderlands:block:potato_crop",
        "wanderlands:block:carrot_crop",
    ];

    /// A yard with the crop `crop` at `stage` ahead of the player, on dry
    /// tilled dirt.
    fn crop_yard(crop: &str, stage: u8) -> Yard {
        let mut yard = yard_with(AHEAD, crop);
        yard.set(AHEAD - IVec3::Y, Some(TILLED_DIRT));
        yard.states
            .insert(AHEAD, crate::blocks::kinds::crops::stage_states(stage));
        yard
    }

    fn stage_ahead(app: &App) -> u8 {
        crate::blocks::kinds::crops::stage(&app.world().resource::<Yard>().block_states(AHEAD))
    }

    fn bonemeal(count: u32) -> ItemStack {
        ItemStack::new("wanderlands:item:bonemeal", count)
    }

    #[test]
    fn bonemeal_moves_a_crop_some_stages_on_and_one_is_used_up() {
        // specification/ITEMS.md, Bonemeal; game-mechanics/CROPS.md, Crops:
        // 2 to 5 stages. It works on dry tilled dirt too (issue #167).
        for crop in CROPS {
            let mut app = app_in_the_yard(GameMode::Survival, crop_yard(crop, 0));
            holding(&mut app, &[(0, bonemeal(3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(block(&app, AHEAD).as_deref(), Some(crop));
            let stage = stage_ahead(&app);
            assert!((2..=5).contains(&stage), "{crop} is at stage {stage}");
            assert_eq!(block(&app, BEFORE_AHEAD), None, "nothing is placed");
            assert_eq!(hotbar_slot(&app, 0), Some(bonemeal(2)), "{crop}");
        }
    }

    #[test]
    fn bonemeal_on_a_grown_crop_or_another_block_is_not_used_up() {
        // specification/ITEMS.md, Bonemeal: on a grown crop and on any other
        // block it does nothing.
        for crop in CROPS {
            let mut app = app_in_the_yard(GameMode::Survival, crop_yard(crop, 7));
            holding(&mut app, &[(0, bonemeal(3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(stage_ahead(&app), 7, "{crop}");
            assert_eq!(hotbar_slot(&app, 0), Some(bonemeal(3)), "{crop}");
        }
        for id in ["wanderlands:block:grass_block", TILLED_DIRT] {
            let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, id));
            holding(&mut app, &[(0, bonemeal(3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(block(&app, AHEAD).as_deref(), Some(id));
            assert_eq!(block(&app, AHEAD + IVec3::Y), None, "{id}");
            assert_eq!(hotbar_slot(&app, 0), Some(bonemeal(3)), "{id}");
        }
    }

    #[test]
    fn in_creative_bonemeal_works_and_is_not_used_up() {
        // specification/GAME-MODES.md, Creative.
        let mut app = app_in_the_yard(GameMode::Creative, crop_yard(CROPS[0], 0));
        holding(&mut app, &[(0, bonemeal(3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert!(stage_ahead(&app) >= 2);
        assert_eq!(hotbar_slot(&app, 0), Some(bonemeal(3)));
    }

    #[test]
    fn bonemeal_used_at_other_times_moves_a_crop_on_by_other_numbers_of_stages() {
        // game-mechanics/CROPS.md, Crops: the jump is random.
        let mut app = app_in_the_yard(GameMode::Creative, crop_yard(CROPS[0], 0));
        holding(&mut app, &[(0, bonemeal(1))], 0);
        look_east(&mut app);
        let mut stages = std::collections::BTreeSet::new();
        for ticks in 0..32 {
            app.insert_resource(crate::day_night::PlayTime {
                start: 0,
                ticks,
                ..default()
            });
            app.world_mut()
                .resource_mut::<Yard>()
                .states
                .insert(AHEAD, crate::blocks::kinds::crops::stage_states(0));
            right_click(&mut app);
            stages.insert(stage_ahead(&app));
        }
        assert!(stages.len() > 1, "always {stages:?}");
    }

    #[test]
    fn gravel_broken_at_other_times_gives_other_drops() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: a flint now and then,
        // at random.
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        look_east(&mut app);
        for ticks in 0..64 {
            app.insert_resource(crate::day_night::PlayTime {
                start: 0,
                ticks,
                ..default()
            });
            app.world_mut()
                .resource_mut::<Yard>()
                .set(AHEAD, Some("wanderlands:block:gravel"));
            app.update();
            hold_left(&mut app, 1);
            release_left(&mut app);
            app.update();
        }
        let dropped = &app.world().resource::<Yard>().dropped;
        assert_eq!(dropped.len(), 64, "each gravel is broken");
        let kinds: std::collections::BTreeSet<&str> =
            dropped.iter().map(|(_, stack)| stack.id.as_str()).collect();
        assert_eq!(kinds.len(), 2, "always {kinds:?}");
    }

    #[test]
    fn bonemeal_on_a_sapling_grows_a_tree_at_once_and_one_is_used_up() {
        // specification/ITEMS.md, Bonemeal; issue #167.
        let mut yard = yard_with(AHEAD, "wanderlands:block:sapling");
        yard.states
            .insert(AHEAD, crate::blocks::state::tree_states("birch"));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, bonemeal(3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        for up in 0..3 {
            let pos = AHEAD + IVec3::Y * up;
            assert_eq!(
                block(&app, pos).as_deref(),
                Some("wanderlands:block:log"),
                "{up} above the sapling's place"
            );
            let states = app.world().resource::<Yard>().block_states(pos);
            assert_eq!(states.get(crate::blocks::state::TREE_TYPE), Some("birch"));
        }
        assert_eq!(hotbar_slot(&app, 0), Some(bonemeal(2)));
    }

    /// Holds the right mouse button down over `updates` updates after the
    /// update of the press.
    fn hold_right(app: &mut App, updates: u32) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        for _ in 0..updates {
            app.update();
        }
    }

    fn hunger_points(app: &mut App) -> u32 {
        let mut hungers = app.world_mut().query::<&hunger::PlayerHunger>();
        let found: Vec<u32> = hungers.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    fn is_eating(app: &mut App) -> bool {
        let mut eating = app.world_mut().query::<&eating::Eating>();
        eating.iter(app.world()).next().is_some()
    }

    fn air_units(app: &mut App) -> u32 {
        let mut airs = app.world_mut().query::<&air::PlayerAir>();
        let found: Vec<u32> = airs.iter(app.world()).map(|air| air.units).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    #[test]
    fn a_player_with_the_eyes_under_water_in_a_world_runs_out_of_air() {
        // specification/FLUIDS.md, Air under water: air lasts 15 seconds, 300
        // ticks, with the eyes under water; the player's air runs in the
        // ticks of the world the player stands in.
        let mut yard = Yard::default();
        for level in 65..=67 {
            yard.set(
                IVec3::new(0, level, 0),
                Some(crate::blocks::breaking::WATER_ID),
            );
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        for _ in 0..300 {
            app.update();
        }
        assert_eq!(air_units(&mut app), 0);
    }

    #[test]
    fn a_player_in_the_water_of_a_world_swims_at_the_swimming_speed() {
        // specification/FLUIDS.md, The player and water: in water the player
        // moves more slowly than on land; game-mechanics/PLAYER.md, Player:
        // swimming: 2.20 blocks per second with the eyes out of the water.
        // One block of water on the ground ahead keeps the eyes out.
        let mut yard = Yard::default();
        for z in -30..=1 {
            for x in -1..=1 {
                yard.set(
                    IVec3::new(x, 65, z),
                    Some(crate::blocks::breaking::WATER_ID),
                );
            }
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        keys(&mut app).press(KeyCode::KeyW);
        for _ in 0..5 {
            app.update();
        }
        let from = player_body(&mut app).feet;
        // Each update of this app is one tick: 20 make a second.
        for _ in 0..20 {
            app.update();
        }
        let covered = (player_body(&mut app).feet - from).length();
        assert!(
            (covered - 2.20).abs() < 0.01,
            "swam {covered} blocks in a second, expected 2.20"
        );
    }

    #[test]
    fn a_potato_on_tilled_dirt_is_planted_and_not_eaten() {
        // specification/CONTROLS.md and FOOD-AND-HUNGER.md, Eating: pointing
        // at tilled dirt where it can be planted, a potato is planted and
        // nothing is eaten, also when the hunger bar is not full.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TILLED_DIRT));
        set_hunger(&mut app, 10);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:potato", 3))],
            0,
        );
        look_east(&mut app);
        hold_right(&mut app, 4 * eating::EATING_TICKS);
        assert_eq!(
            block(&app, AHEAD + IVec3::Y).as_deref(),
            Some("wanderlands:block:potato_crop"),
            "planted"
        );
        assert_eq!(
            hotbar_slot(&app, 0),
            Some(ItemStack::new("wanderlands:item:potato", 2)),
            "one potato planted, none eaten"
        );
        assert_eq!(hunger_points(&mut app), 10, "the bar did not fill");
    }

    #[test]
    fn a_potato_pointing_at_plain_dirt_starts_eating() {
        // specification/CONTROLS.md: pointing at anything else, a potato is
        // food like any other (FOOD-AND-HUNGER.md, Eating).
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        set_hunger(&mut app, 10);
        holding(
            &mut app,
            &[(0, ItemStack::new("wanderlands:item:potato", 3))],
            0,
        );
        look_east(&mut app);
        hold_right(&mut app, 0);
        assert!(is_eating(&mut app));
    }

    #[test]
    fn bread_at_a_workbench_opens_it_and_starts_no_eating() {
        // specification/CONTROLS.md, the right mouse button: pointing at a
        // usable block, it uses that block and eats nothing with food in
        // hand (specification/FOOD-AND-HUNGER.md, Eating).
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, WORKBENCH));
        set_hunger(&mut app, 10);
        holding(
            &mut app,
            &[(0, ItemStack::new(crate::food::BREAD_ID, 3))],
            0,
        );
        look_east(&mut app);
        hold_right(&mut app, 0);
        assert!(
            !is_eating(&mut app),
            "the click that opens it starts no eating"
        );
        app.update();
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Workbench);
    }

    const SNOW: &str = "wanderlands:block:snow";

    fn layers_at(app: &App, pos: IVec3) -> Option<&'static str> {
        let states = app.world().resource::<Yard>().block_states(pos);
        ["1", "2", "3", "4", "5", "6", "7", "8"]
            .into_iter()
            .find(|n| states.get(crate::blocks::state::LAYERS) == Some(*n))
    }

    #[test]
    fn snow_placed_on_a_block_lies_there_as_one_layer() {
        // specification/BLOCKS.md, Snow.
        let mut yard = yard_with(AHEAD, "wanderlands:block:dirt");
        let placed = BEFORE_AHEAD;
        yard.changed
            .insert(placed - IVec3::Y, Some("wanderlands:block:dirt".to_owned()));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::of_block(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, placed).as_deref(), Some(SNOW));
        assert_eq!(layers_at(&app, placed), Some("1"));
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(SNOW, 3)));
    }

    #[test]
    fn snow_is_not_placed_over_air() {
        // specification/BLOCKS.md, Snow: it lies on a solid block.
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(SNOW, 4)));
    }

    #[test]
    fn snow_used_on_snow_adds_a_layer_and_eight_is_the_most() {
        // game-mechanics/BLOCKS.md, Blocks: snow: up to 8 layers.
        let mut yard = yard_with(AHEAD, SNOW);
        yard.states
            .insert(AHEAD, crate::blocks::kinds::snow::layer_states(7));
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::of_block(SNOW, 4))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(layers_at(&app, AHEAD), Some("8"));
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(SNOW, 3)));
        right_click(&mut app);
        assert_eq!(layers_at(&app, AHEAD), Some("8"), "no ninth layer");
        assert_eq!(
            block(&app, BEFORE_AHEAD),
            None,
            "nothing in the air beside it"
        );
    }

    #[test]
    fn with_an_empty_hand_a_right_click_places_nothing() {
        for mode in [GameMode::Survival, GameMode::Creative] {
            let mut app = app_in_the_yard(mode, yard_with(AHEAD, "wanderlands:block:dirt"));
            holding(&mut app, &[(1, ItemStack::of_block(COBBLESTONE, 3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{mode:?}");
        }
    }

    #[test]
    fn an_item_that_is_not_a_block_is_not_placed() {
        let stick = ItemStack::new(crate::crafting::recipes::STICK_ID, 4);
        let mut app = app_in_the_yard(
            GameMode::Survival,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, stick.clone())], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
        assert_eq!(hotbar_slot(&app, 0), Some(stick), "nothing used up");
    }

    #[test]
    fn a_right_click_places_nothing_where_the_player_stands() {
        let mut app = app_in_the_yard(GameMode::Creative, Yard::default());
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        look_down(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, UNDER_FEET + IVec3::Y), None);
        assert_eq!(
            app.world().resource::<Yard>().changed.len(),
            0,
            "nothing placed"
        );
    }

    #[test]
    fn a_right_click_places_nothing_where_a_creature_stands() {
        let mut app = app_in_the_yard(
            GameMode::Creative,
            yard_with(AHEAD, "wanderlands:block:dirt"),
        );
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        // A cube that fills part of the place before the block, beside the
        // line of view so the block stays pointed at.
        app.world_mut().spawn(crate::creatures::creature(
            &crate::creatures::kinds::TEST_CUBE,
            false,
            Vec3::new(2.5, 65.7, -0.45),
            0.0,
        ));
        look_east(&mut app);
        assert_eq!(pointed(&app), pointing::Pointed::Block(AHEAD));
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
    }

    pub(crate) const WORKBENCH: &str = crate::blocks::kinds::workbench::WORKBENCH_ID;

    #[test]
    fn a_right_click_on_a_workbench_opens_the_workbench_screen() {
        // specification/BLOCKS.md, Workbench: using it opens the larger
        // crafting grid; the player uses a block with the right button.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, WORKBENCH));
        look_east(&mut app);
        right_click(&mut app);
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Workbench);
    }

    #[test]
    fn a_right_click_on_a_furnace_opens_the_screen_of_that_furnace() {
        // specification/BLOCKS.md, Furnace: using it opens its screen; the
        // player uses a block with the right button. The screen shows the
        // slots of the furnace used.
        let furnace = crate::blocks::kinds::furnace::FURNACE_ID;
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, furnace));
        look_east(&mut app);
        right_click(&mut app);
        let overlay = app.world().resource::<State<InGameOverlay>>();
        assert_eq!(*overlay.get(), InGameOverlay::Furnace);
        assert_eq!(
            app.own_if_any::<crate::app_state::UsedBlock>(),
            Some(&crate::app_state::UsedBlock(AHEAD))
        );
    }

    const CHEST: &str = chest::CHEST_ID;

    /// The four ways a player looks: the yaw, the block they look toward and
    /// the block to their right.
    const VIEWS: [(f32, IVec3, IVec3); 4] = {
        use std::f32::consts::{FRAC_PI_2, PI};
        [
            (0.0, IVec3::NEG_Z, IVec3::X),
            (-FRAC_PI_2, IVec3::X, IVec3::Z),
            (PI, IVec3::Z, IVec3::NEG_X),
            (FRAC_PI_2, IVec3::NEG_X, IVec3::NEG_Z),
        ]
    };

    /// Places a chest on the ground two blocks ahead of a player who looks at
    /// `yaw`, ducking if `ducks`, in a yard with the chests `there`, each with
    /// the yaw of who placed it.
    fn chest_placed_beside(yaw: f32, ducks: bool, there: &[(IVec3, f32)]) -> App {
        let mut yard = Yard::default();
        for &(pos, yaw) in there {
            assert!(yard.put_block_with_states(pos, CHEST, &chest::placed_states(yaw)));
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::of_block(CHEST, 3))], 0);
        if ducks {
            keys(&mut app).press(KeyCode::ControlLeft);
            for _ in 0..10 {
                app.update();
            }
        }
        // The eyes are 1.62 above the ground, ducking a little lower.
        face(&mut app, yaw, -(1.62_f32 / 2.3).atan());
        right_click(&mut app);
        app
    }

    /// Which half of a large chest the chest at `pos` is, and where the other
    /// one is.
    fn joined_at(app: &App, pos: IVec3) -> (Joined, Option<IVec3>) {
        let yard = app.world().resource::<Yard>();
        assert_eq!(yard.block_id(pos), Some(CHEST), "a chest at {pos}");
        (
            Joined::from_states(&yard.block_states(pos)),
            chest::other_half(yard, pos),
        )
    }

    /// Where [`chest_placed_beside`] places the chest.
    fn two_ahead(toward: IVec3) -> IVec3 {
        UNDER_FEET + IVec3::Y + toward * 2
    }

    #[test]
    fn a_chest_placed_beside_one_that_faces_the_same_way_joins_it() {
        // specification/BLOCKS.md, Chest. The player who places it looks at its
        // front, so left and right are as they see them.
        for (yaw, toward, right) in VIEWS {
            let at = two_ahead(toward);
            for (beside, placed, other) in [
                (at + right, Joined::Left, Joined::Right),
                (at - right, Joined::Right, Joined::Left),
            ] {
                let app = chest_placed_beside(yaw, false, &[(beside, yaw)]);
                assert_eq!(joined_at(&app, at), (placed, Some(beside)), "{toward}");
                assert_eq!(joined_at(&app, beside), (other, Some(at)), "{toward}");
            }
        }
    }

    #[test]
    fn a_chest_placed_while_ducking_stays_single() {
        // specification/BLOCKS.md, Chest.
        let (yaw, toward, right) = VIEWS[1];
        let at = two_ahead(toward);
        let app = chest_placed_beside(yaw, true, &[(at + right, yaw)]);
        assert_eq!(joined_at(&app, at), (Joined::None, None));
        assert_eq!(joined_at(&app, at + right), (Joined::None, None));
    }

    #[test]
    fn a_chest_does_not_join_one_that_faces_another_way_or_stands_behind_it() {
        // specification/BLOCKS.md, Chest: directly beside, facing the same way.
        let (yaw, toward, right) = VIEWS[1];
        let at = two_ahead(toward);
        let turned = VIEWS.map(|view| view.0).into_iter();
        let cases = turned
            .filter(|&other| other != yaw)
            .map(|other| (at + right, other))
            .chain([(at + toward, yaw), (at + right + toward, yaw)]);
        for (there, other_yaw) in cases {
            let app = chest_placed_beside(yaw, false, &[(there, other_yaw)]);
            assert_eq!(joined_at(&app, at), (Joined::None, None), "{there}");
            assert_eq!(joined_at(&app, there), (Joined::None, None), "{there}");
        }
    }

    #[test]
    fn a_third_chest_beside_a_large_chest_stays_single() {
        // specification/BLOCKS.md, Chest: a chest joins only one neighbour.
        let (yaw, toward, right) = VIEWS[1];
        let at = two_ahead(toward);
        for side in [right, -right] {
            let (near, far) = (at + side, at + side * 2);
            let mut app = chest_placed_beside(yaw, false, &[(near, yaw), (far, yaw)]);
            // The two that were there become one large chest first.
            let mut yard = app.world_mut().resource_mut::<Yard>();
            assert!(yard.remove_block(at));
            assert!(yard.remove_block(near));
            assert!(yard.put_block_with_states(near, CHEST, &chest::placed_states(yaw)));
            chest::join_placed(&mut *yard, near);
            right_click(&mut app);
            assert_eq!(joined_at(&app, at), (Joined::None, None), "{side}");
            assert_eq!(joined_at(&app, near).1, Some(far), "{side}");
            assert_eq!(joined_at(&app, far).1, Some(near), "{side}");
        }
    }

    #[test]
    fn a_chest_placed_between_two_single_ones_joins_the_left_one() {
        // specification/BLOCKS.md, Large chest: a chest joins only one
        // neighbour, the one on its left as seen from the front.
        for (yaw, toward, right) in VIEWS {
            let at = two_ahead(toward);
            let (left, right) = (at - right, at + right);
            let app = chest_placed_beside(yaw, false, &[(left, yaw), (right, yaw)]);
            assert_eq!(joined_at(&app, at), (Joined::Right, Some(left)), "{yaw}");
            assert_eq!(joined_at(&app, left), (Joined::Left, Some(at)), "{yaw}");
            assert_eq!(joined_at(&app, right), (Joined::None, None), "{yaw}");
        }
    }

    /// A yard with a large chest that faces a player who looks east, its half
    /// `joined` at [`AHEAD`], and the place of the other half.
    fn large_chest_ahead(joined: Joined) -> (Yard, IVec3) {
        let other = match joined {
            Joined::Left => AHEAD + IVec3::Z,
            Joined::Right | Joined::None => AHEAD - IVec3::Z,
        };
        let mut yard = Yard::default();
        let states = chest::placed_states(VIEWS[1].0);
        for pos in [other, AHEAD] {
            assert!(yard.put_block_with_states(pos, CHEST, &states));
        }
        chest::join_placed(&mut yard, AHEAD);
        assert_eq!(Joined::from_states(&yard.block_states(AHEAD)), joined);
        (yard, other)
    }

    #[test]
    fn using_either_half_opens_the_large_chest_unless_a_block_is_on_one_of_them() {
        // specification/BLOCKS.md, Chest: using either half opens the one large
        // chest, its upper rows the half on the left as seen from the front; a
        // solid full block above either half keeps it shut.
        for joined in [Joined::Left, Joined::Right] {
            let (_, other) = large_chest_ahead(joined);
            let (upper, lower) = match joined {
                Joined::Left => (AHEAD, other),
                Joined::Right | Joined::None => (other, AHEAD),
            };
            for on in [None, Some(AHEAD), Some(other)] {
                let (mut yard, _) = large_chest_ahead(joined);
                if let Some(half) = on {
                    yard.set(half + IVec3::Y, Some(COBBLESTONE));
                }
                let mut app = app_in_the_yard(GameMode::Survival, yard);
                look_east(&mut app);
                right_click(&mut app);
                let overlay = app.world().resource::<State<InGameOverlay>>();
                let used = app.own_if_any::<UsedChest>().map(|used| used.0);
                let wanted = match on {
                    None => (
                        InGameOverlay::Chest,
                        Some(ChestPlaces {
                            upper,
                            lower: Some(lower),
                        }),
                    ),
                    Some(_) => (InGameOverlay::None, None),
                };
                assert_eq!((*overlay.get(), used), wanted, "{joined:?}, {on:?}");
            }
        }
    }

    #[test]
    fn breaking_one_half_of_a_large_chest_leaves_the_other_as_a_single_chest() {
        // specification/BLOCKS.md, Chest: breaking one half drops that half;
        // the other half stays as a single chest.
        for joined in [Joined::Left, Joined::Right] {
            let (yard, other) = large_chest_ahead(joined);
            let mut app = app_in_the_yard(GameMode::Survival, yard);
            look_east(&mut app);
            hold_left(&mut app, 200);
            assert_eq!(block(&app, AHEAD), None, "{joined:?}: broken");
            assert_eq!(joined_at(&app, other), (Joined::None, None), "{joined:?}");
            let broken = broken(&app);
            assert_eq!(broken.len(), 1, "one half");
            assert_eq!(broken[0].drops, vec![ItemStack::of_block(CHEST, 1)]);
        }
    }

    #[test]
    fn a_right_click_on_a_chest_opens_its_screen_unless_a_solid_full_block_is_on_it() {
        // specification/BLOCKS.md, Chest: using it opens its screen; with a
        // solid full block directly above it stays shut. Nothing is placed
        // either way.
        for (above, opens) in [
            (None, true),
            (Some(COBBLESTONE), false),
            (Some("wanderlands:block:glass"), false),
            (Some(CHEST), true),
            (Some("wanderlands:block:wooden_stairs"), true),
            (Some("wanderlands:block:fence"), true),
            (Some("wanderlands:block:bed"), true),
            (Some("wanderlands:block:torch"), true),
        ] {
            let mut yard = yard_with(AHEAD, CHEST);
            yard.set(AHEAD + IVec3::Y, above);
            let mut app = app_in_the_yard(GameMode::Survival, yard);
            holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
            look_east(&mut app);
            right_click(&mut app);
            let overlay = app.world().resource::<State<InGameOverlay>>();
            let used = app.own_if_any::<UsedChest>();
            let wanted = if opens {
                (InGameOverlay::Chest, Some(ChestPlaces::single(AHEAD)))
            } else {
                (InGameOverlay::None, None)
            };
            assert_eq!(
                (*overlay.get(), used.map(|used| used.0)),
                wanted,
                "{above:?}"
            );
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{above:?}: nothing placed");
        }
    }

    #[test]
    fn in_creative_a_right_click_on_a_workbench_places_nothing() {
        // specification/CONTROLS.md: pointing at a usable block, the right
        // button uses it and places nothing, whatever is in hand.
        let mut app = app_in_the_yard(GameMode::Creative, yard_with(AHEAD, WORKBENCH));
        holding(&mut app, &[(0, ItemStack::of_block(COBBLESTONE, 3))], 0);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD), None);
    }

    const TORCH: &str = crate::blocks::kinds::torch::ID;

    /// The torch states of the block at `pos` read back: its `facing`.
    fn facing_at(app: &App, pos: IVec3) -> Option<String> {
        let yard = app.world().resource::<Yard>();
        yard.block_states(pos)
            .get(crate::blocks::state::FACING)
            .map(str::to_owned)
    }

    /// An app in survival with a torch in hand and the player looking at
    /// `pos`, which `yard` makes of dirt.
    fn torch_in_hand_looking_at(yard: Yard, pos: IVec3) -> App {
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        holding(&mut app, &[(0, ItemStack::of_block(TORCH, 3))], 0);
        look_at(&mut app, pos);
        app
    }

    #[test]
    fn a_torch_is_placed_on_the_top_of_a_block() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: the side the torch
        // is set on is a state; specification/BLOCKS.md, Torch: it can be placed on
        // the top of a solid block.
        let below = IVec3::new(1, 64, 0);
        let mut app = torch_in_hand_looking_at(Yard::default(), below);
        right_click(&mut app);
        assert_eq!(block(&app, below + IVec3::Y).as_deref(), Some(TORCH));
        assert_eq!(facing_at(&app, below + IVec3::Y).as_deref(), Some("up"));
    }

    #[test]
    fn a_torch_is_placed_on_a_side_of_a_block_facing_away_from_it() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states: the side the torch
        // is set on is a state. The torch east of nothing: it stands west of the
        // block it is set on, so its state names west.
        let mut app = torch_in_hand_looking_at(yard_with(AHEAD, "wanderlands:block:dirt"), AHEAD);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(block(&app, BEFORE_AHEAD).as_deref(), Some(TORCH));
        assert_eq!(facing_at(&app, BEFORE_AHEAD).as_deref(), Some("west"));
    }

    #[test]
    fn a_torch_is_not_placed_under_a_block() {
        // specification/BLOCKS.md, Torch: set on the top or a side of a
        // block, never under one.
        let above = IVec3::new(1, 68, 0);
        let mut app = torch_in_hand_looking_at(yard_with(above, "wanderlands:block:dirt"), above);
        assert_eq!(pointed(&app), pointing::Pointed::Block(above));
        right_click(&mut app);
        assert_eq!(block(&app, above - IVec3::Y), None, "no torch under it");
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(TORCH, 3)));
    }

    #[test]
    fn a_torch_is_not_set_against_a_block_that_can_be_walked_through() {
        // specification/BLOCKS.md, Torch: set on a solid block;
        // game-mechanics/BLOCKS.md, Blocks: properties: a sapling and a torch
        // are passable.
        for passable in ["wanderlands:block:sapling", TORCH] {
            let mut app = torch_in_hand_looking_at(yard_with(AHEAD, passable), AHEAD);
            look_east(&mut app);
            assert_eq!(pointed(&app), pointing::Pointed::Block(AHEAD), "{passable}");
            right_click(&mut app);
            assert_eq!(block(&app, BEFORE_AHEAD), None, "{passable}");
            assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(TORCH, 3)));
        }
    }

    #[test]
    fn a_torch_put_into_water_is_destroyed_into_a_torch_item() {
        // specification/BLOCKS.md, Torch: a torch placed in water is destroyed
        // and the water drops it as an item. No block is put there.
        let mut yard = yard_with(AHEAD, "wanderlands:block:dirt");
        yard.set(BEFORE_AHEAD, Some(crate::blocks::breaking::WATER_ID));
        let mut app = torch_in_hand_looking_at(yard, AHEAD);
        look_east(&mut app);
        right_click(&mut app);
        assert_eq!(
            block(&app, BEFORE_AHEAD).as_deref(),
            Some(crate::blocks::breaking::WATER_ID),
            "the water stays and no torch is there"
        );
        let dropped = app.world().resource::<Yard>().dropped.clone();
        assert_eq!(dropped, vec![(BEFORE_AHEAD, ItemStack::of_block(TORCH, 1))]);
        assert_eq!(hotbar_slot(&app, 0), Some(ItemStack::of_block(TORCH, 2)));
    }

    #[test]
    fn a_torch_breaks_at_once_by_hand_in_survival_and_drops_one_torch() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass, sapling, torch": at
        // once; game-mechanics/BLOCKS.md, Blocks: drops and tools: a torch
        // drops itself.
        let mut app = app_in_the_yard(GameMode::Survival, yard_with(AHEAD, TORCH));
        look_east(&mut app);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, AHEAD), None, "broken on the first tick");
        let broken = broken(&app);
        assert_eq!(broken.len(), 1, "one block broken");
        assert_eq!(broken[0].drops, vec![ItemStack::of_block(TORCH, 1)]);
    }

    /// The place a door goes in the door tests: west of `AHEAD`, on a dirt
    /// block, with room above it.
    const DOOR: IVec3 = BEFORE_AHEAD;

    fn door_at(app: &App, pos: IVec3) -> Option<crate::blocks::kinds::door::Door> {
        crate::blocks::kinds::door::door_at(app.world().resource::<Yard>(), pos)
    }

    /// A yard with a dirt block at `AHEAD` and one under `DOOR`, and, with
    /// `door`, a closed door already standing at `DOOR`.
    fn door_yard(door: bool) -> Yard {
        use crate::blocks::kinds::door::{self, Door, Half, Hinge};
        use crate::blocks::kinds::stairs::Facing;
        let mut yard = yard_with(AHEAD, "wanderlands:block:dirt");
        yard.set(DOOR - IVec3::Y, Some("wanderlands:block:dirt"));
        if door {
            let lower = Door {
                facing: Facing::West,
                half: Half::Lower,
                open: false,
                hinge: Hinge::Left,
            };
            let upper = Door {
                half: Half::Upper,
                ..lower
            };
            for (pos, half) in [(DOOR, lower), (DOOR + IVec3::Y, upper)] {
                yard.set(pos, Some(door::ID));
                yard.states.insert(pos, half.states());
            }
        }
        yard
    }

    /// The wooden doors dropped in the yard so far.
    fn doors_dropped(app: &App) -> u32 {
        app.world()
            .resource::<Yard>()
            .dropped
            .iter()
            .filter(|(_, stack)| stack.id == crate::blocks::kinds::door::ITEM_ID)
            .map(|(_, stack)| stack.count)
            .sum()
    }

    #[test]
    fn a_placed_door_fills_two_blocks_and_faces_the_player() {
        // specification/BLOCKS.md, Wooden door: placed on a solid block, it
        // is two blocks high and faces the player who placed it. The player
        // looks east, so the door faces west.
        use crate::blocks::kinds::door::{Half, ITEM_ID};
        let mut app = app_in_the_yard(GameMode::Survival, door_yard(false));
        holding(&mut app, &[(0, ItemStack::new(ITEM_ID, 1))], 0);
        look_at(&mut app, AHEAD);
        right_click(&mut app);
        let (lower, upper) = (door_at(&app, DOOR), door_at(&app, DOOR + IVec3::Y));
        assert_eq!(lower.map(|door| door.half), Some(Half::Lower));
        assert_eq!(upper.map(|door| door.half), Some(Half::Upper));
        for door in [lower, upper].into_iter().flatten() {
            assert_eq!(door.facing.normal(), IVec3::NEG_X, "faces the player");
            assert!(!door.open, "a placed door is closed");
        }
        assert_eq!(hotbar_slot(&app, 0), None, "one door used up");
    }

    #[test]
    fn a_door_placed_alone_has_its_hinge_on_the_half_of_the_face_aimed_at() {
        // specification/BLOCKS.md, Wooden door: the left half of the aimed
        // face gives a left hinge and the right half a right hinge, as the
        // player sees it. The player looks east at the west face of `AHEAD`,
        // so the player's right is south (+Z).
        use crate::blocks::kinds::door::{Hinge, ITEM_ID};
        let eyes = Vec3::new(0.5, 66.62, 0.5);
        for (z, hinge) in [(0.25, Hinge::Left), (0.75, Hinge::Right)] {
            let mut app = app_in_the_yard(GameMode::Survival, door_yard(false));
            holding(&mut app, &[(0, ItemStack::new(ITEM_ID, 1))], 0);
            let to = Vec3::new(AHEAD.x as f32, 66.5, z) - eyes;
            face(&mut app, (-to.x).atan2(-to.z), to.y.atan2(to.x.hypot(to.z)));
            right_click(&mut app);
            assert_eq!(
                door_at(&app, DOOR).map(|door| door.hinge),
                Some(hinge),
                "aimed at z {z} of the face"
            );
        }
    }

    #[test]
    fn a_right_click_opens_and_closes_both_halves_of_a_door() {
        // specification/BLOCKS.md, Wooden door: both halves open and close
        // together. What an open and a closed door block is checked in
        // `movement` (a_closed_door_stops_the_player_only_at_its_thin_panel,
        // an_open_door_lets_the_player_through_and_its_panel_still_blocks).
        let mut app = app_in_the_yard(GameMode::Survival, door_yard(true));
        look_at(&mut app, DOOR);
        right_click(&mut app);
        for pos in [DOOR, DOOR + IVec3::Y] {
            assert!(
                door_at(&app, pos).is_some_and(|door| door.open),
                "{pos} open"
            );
        }
        look_at(&mut app, DOOR);
        right_click(&mut app);
        for pos in [DOOR, DOOR + IVec3::Y] {
            assert!(
                door_at(&app, pos).is_some_and(|door| !door.open),
                "{pos} closed"
            );
        }
        // specification/BLOCKS.md, Wooden door: it makes a sound when it
        // opens and when it closes; the sounds hear of each use.
        let used: Vec<bool> = app
            .world()
            .resource::<Seen>()
            .doors_used
            .iter()
            .map(|used| used.opened)
            .collect();
        assert_eq!(used, vec![true, false], "one opening, then one closing");
    }

    #[test]
    fn breaking_the_upper_half_of_a_door_removes_both_and_drops_one_door() {
        // specification/BLOCKS.md, Wooden door: breaking either half removes
        // both halves and drops one door.
        let mut app = app_in_the_yard(GameMode::Creative, door_yard(true));
        look_at(&mut app, DOOR + IVec3::Y);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, DOOR + IVec3::Y), None, "the upper half is gone");
        assert_eq!(block(&app, DOOR), None, "the lower half is gone");
        assert_eq!(doors_dropped(&app), 1);
    }

    #[test]
    fn the_break_of_a_door_goes_on_from_one_half_to_the_other() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: Wooden door. By
        // hand a door takes 4.5 seconds (Breaking times), however often the
        // player turns from one half to the other.
        let time = ticks_of(4_500);
        let upper = DOOR + IVec3::Y;
        let mut app = app_in_the_yard(GameMode::Survival, door_yard(true));
        look_at(&mut app, DOOR);
        let ticks = |app: &App| app.world().resource::<Seen>().ticks;
        let start = ticks(&app);
        hold_left(&mut app, 1);
        for (half, held) in [(DOOR, 30), (upper, 60), (DOOR, time - 1)] {
            look_at(&mut app, half);
            let left = start + held - ticks(&app);
            hold_left(&mut app, left);
            let digging = app.own::<breaking::BreakProgress>().digging();
            assert_eq!(digging, Some((half, held - 1)), "held for {held} ticks");
        }
        look_at(&mut app, upper);
        let left = start + time - ticks(&app);
        hold_left(&mut app, left);
        assert_eq!(block(&app, DOOR), None, "the lower half is gone");
        assert_eq!(block(&app, upper), None, "the upper half is gone");
        assert_eq!(doors_dropped(&app), 1);
    }

    #[test]
    fn the_break_of_a_door_starts_again_on_a_door_standing_on_it() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: only the other half
        // of the same door is not another block (Wooden door, Stopping).
        let mut yard = door_yard(true);
        let next = DOOR + IVec3::Y * 2;
        for (from, to) in [(DOOR, next), (DOOR + IVec3::Y, next + IVec3::Y)] {
            yard.set(to, Some(crate::blocks::kinds::door::ID));
            let states = yard.block_states(from);
            yard.states.insert(to, states);
        }
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        look_at(&mut app, DOOR + IVec3::Y);
        hold_left(&mut app, 30);
        look_at(&mut app, next);
        hold_left(&mut app, 5);
        let digging = app.own::<breaking::BreakProgress>().digging();
        assert!(
            digging.is_some_and(|(block, tick)| block == next && tick < 10),
            "{digging:?}"
        );
    }

    #[test]
    fn breaking_the_block_under_a_door_breaks_the_door_off_and_drops_it() {
        // specification/BLOCKS.md, Wooden door: it breaks off, dropping
        // itself, when the block under it goes away.
        let mut app = app_in_the_yard(GameMode::Creative, door_yard(true));
        look_at(&mut app, DOOR - IVec3::Y);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, DOOR - IVec3::Y), None, "the dirt is broken");
        assert_eq!(block(&app, DOOR), None);
        assert_eq!(block(&app, DOOR + IVec3::Y), None);
        assert_eq!(doors_dropped(&app), 1);
    }

    const BED_ITEM: &str = "wanderlands:item:bed";

    /// The square before the player in the bed tests; the player looks at it
    /// from the west.
    const BED_NEAR: IVec3 = BEFORE_AHEAD;
    /// The other square of the bed standing in [`bed_yard`], north of it.
    const BED_FAR: IVec3 = IVec3::new(2, 66, -1);

    /// A yard with a bed that lies north on two dirt blocks.
    fn bed_yard() -> Yard {
        use crate::blocks::kinds::bed::{BED, Bed, Half};
        let facing = crate::blocks::kinds::stairs::Facing::North;
        let mut yard = Yard::default();
        for (pos, half) in [(BED_NEAR, Half::Near), (BED_FAR, Half::Far)] {
            yard.set(pos - IVec3::Y, Some("wanderlands:block:dirt"));
            yard.set(pos, Some(BED.id));
            yard.states.insert(pos, Bed { facing, half }.states());
        }
        yard
    }

    fn is_bed(app: &App, pos: IVec3) -> bool {
        block(app, pos).as_deref() == Some(crate::blocks::kinds::bed::BED.id)
    }

    #[test]
    fn a_placed_bed_goes_away_from_the_player_and_uses_up_one() {
        // specification/BLOCKS.md, Bed: from the square the player points at
        // to the next one further away. The player looks east at the ground.
        let (near, far) = (IVec3::new(2, 65, 0), IVec3::new(3, 65, 0));
        let mut app = app_in_the_yard(GameMode::Survival, Yard::default());
        holding(&mut app, &[(0, ItemStack::new(BED_ITEM, 1))], 0);
        look_at(&mut app, near - IVec3::Y);
        right_click(&mut app);
        let yard = app.world().resource::<Yard>();
        let states = [near, far].map(|pos| {
            let bed = crate::blocks::kinds::bed::bed_at(yard, pos);
            bed.map(|bed| (bed.facing.normal(), bed.half.state_value()))
        });
        assert_eq!(
            states,
            [Some((IVec3::X, "near")), Some((IVec3::X, "far"))],
            "it lies east"
        );
        assert_eq!(hotbar_slot(&app, 0), None, "one bed used up");
    }

    #[test]
    fn a_bed_without_room_or_ground_for_its_far_square_stays_in_the_hand() {
        // specification/BLOCKS.md, Bed: both squares are free, also of
        // creatures (specification/PLAYER.md, Breaking and placing), and both
        // stand on a solid block.
        let (near, far) = (IVec3::new(2, 65, 0), IVec3::new(3, 65, 0));
        let taken = yard_with(far, "wanderlands:block:dirt");
        let mut hole = Yard::default();
        hole.set(far - IVec3::Y, None);
        for (why, yard) in [
            ("taken", taken),
            ("hole", hole),
            ("creature", Yard::default()),
        ] {
            let mut app = app_in_the_yard(GameMode::Survival, yard);
            if why == "creature" {
                let kind = crate::creatures::kinds::TEST_CUBE;
                let feet = far.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
                app.world_mut()
                    .spawn(crate::creatures::creature(&kind, false, feet, 0.0));
            }
            holding(&mut app, &[(0, ItemStack::new(BED_ITEM, 1))], 0);
            look_at(&mut app, near - IVec3::Y);
            right_click(&mut app);
            assert!(!is_bed(&app, near) && !is_bed(&app, far), "{why}");
            let held = Some(ItemStack::new(BED_ITEM, 1));
            assert_eq!(hotbar_slot(&app, 0), held, "{why}");
        }
    }

    #[test]
    fn a_bed_is_not_placed_where_a_block_over_it_stops_the_player() {
        // specification/BLOCKS.md, Space over a bed: over both squares, 2
        // blocks high (game-mechanics/BLOCKS.md, Blocks: shapes); a gate
        // counts open too, a torch and water do not count.
        use crate::blocks::kinds::fence::FENCE_GATE_ID;
        let (near, far) = (IVec3::new(2, 65, 0), IVec3::new(3, 65, 0));
        let dirt = "wanderlands:block:dirt";
        let water = crate::blocks::breaking::WATER_ID;
        for (over, id, placed) in [
            (near + IVec3::Y * 2, dirt, false),
            (far + IVec3::Y, dirt, false),
            (far + IVec3::Y * 2, dirt, false),
            (far + IVec3::Y, FENCE_GATE_ID, false),
            (far + IVec3::Y * 3, dirt, true),
            (far + IVec3::Y, crate::blocks::kinds::torch::ID, true),
            (far + IVec3::Y, water, true),
        ] {
            let mut yard = yard_with(over, id);
            if id == FENCE_GATE_ID {
                use crate::blocks::state::{OPEN, YES};
                let open = BlockStates::new().with(OPEN, YES).unwrap_or_default();
                yard.states.insert(over, open);
            }
            let mut app = app_in_the_yard(GameMode::Survival, yard);
            holding(&mut app, &[(0, ItemStack::new(BED_ITEM, 1))], 0);
            look_at(&mut app, near - IVec3::Y);
            right_click(&mut app);
            assert_eq!(is_bed(&app, near), placed, "{id} at {over}");
            assert_eq!(hotbar_slot(&app, 0).is_none(), placed, "{id} at {over}");
        }
    }

    #[test]
    fn only_what_lets_the_player_pass_is_placed_in_the_space_over_a_bed() {
        // specification/BLOCKS.md, Space over a bed. The block goes against
        // the side of a block beside that space.
        let over_near = |up: i32| BED_NEAR + IVec3::Y * up;
        for (item, up, placed) in [
            ("wanderlands:block:dirt", 1, false),
            ("wanderlands:block:dirt", 2, false),
            ("wanderlands:block:dirt", 3, true),
            ("wanderlands:block:fence", 1, false),
            ("wanderlands:block:fence_gate", 1, false),
            (crate::blocks::kinds::door::ID, 1, false),
            (crate::blocks::kinds::torch::ID, 1, true),
        ] {
            let target = over_near(up);
            let mut yard = bed_yard();
            yard.set(target + IVec3::X, Some("wanderlands:block:dirt"));
            let mut app = app_in_the_yard(GameMode::Survival, yard);
            let held = ItemStack::of_block(item, 1);
            holding(&mut app, &[(0, held.clone())], 0);
            look_at(&mut app, target + IVec3::X);
            right_click(&mut app);
            assert_eq!(block(&app, target).is_some(), placed, "{item} {up} up");
            let left = (!placed).then_some(held);
            assert_eq!(hotbar_slot(&app, 0), left, "{item} {up} up");
        }
    }

    #[test]
    fn a_right_click_on_a_bed_places_nothing() {
        // specification/CONTROLS.md: a right click on a usable block uses it;
        // game-mechanics/BLOCKS.md, Blocks: properties: the bed is usable.
        let mut app = app_in_the_yard(GameMode::Survival, bed_yard());
        let dirt = ItemStack::of_block("wanderlands:block:dirt", 1);
        holding(&mut app, &[(0, dirt.clone())], 0);
        look_at(&mut app, BED_NEAR);
        right_click(&mut app);
        assert_eq!(hotbar_slot(&app, 0), Some(dirt));
        assert_eq!(block(&app, BED_NEAR - IVec3::X), None);
    }

    #[test]
    fn bread_at_a_bed_is_not_eaten() {
        // specification/CONTROLS.md, the right mouse button: pointing at a
        // usable block, it eats nothing with food in hand.
        let mut app = app_in_the_yard(GameMode::Survival, bed_yard());
        set_hunger(&mut app, 10);
        let bread = ItemStack::new(crate::food::BREAD_ID, 3);
        holding(&mut app, &[(0, bread)], 0);
        look_at(&mut app, BED_NEAR);
        hold_right(&mut app, 0);
        assert!(!is_eating(&mut app));
    }

    #[test]
    fn a_button_held_on_from_a_bed_places_nothing_beside_it() {
        // specification/CONTROLS.md: the press uses the bed, so holding on
        // while looking away does nothing more, as at a door.
        let mut app = app_in_the_yard(GameMode::Survival, bed_yard());
        let dirt = ItemStack::of_block("wanderlands:block:dirt", 1);
        holding(&mut app, &[(0, dirt.clone())], 0);
        look_at(&mut app, BED_NEAR);
        hold_right(&mut app, 0);
        look_at(&mut app, IVec3::new(2, 64, 2));
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(hotbar_slot(&app, 0), Some(dirt));
    }

    #[test]
    fn breaking_either_square_of_a_bed_removes_it_whole_and_drops_one_bed() {
        // specification/BLOCKS.md, Bed.
        for pointed in [BED_NEAR, BED_FAR] {
            let mut app = app_in_the_yard(GameMode::Creative, bed_yard());
            look_at(&mut app, pointed);
            hold_left(&mut app, 1);
            assert_eq!(block(&app, BED_NEAR), None, "{pointed}");
            assert_eq!(block(&app, BED_FAR), None, "{pointed}");
            let dropped = app.world().resource::<Yard>().dropped.clone();
            assert_eq!(dropped, [(pointed, ItemStack::new(BED_ITEM, 1))]);
        }
    }

    #[test]
    fn the_break_of_a_bed_goes_on_from_one_square_to_the_other() {
        // specification/BLOCKS.md, Bed: it is broken as one block.
        // game-mechanics/BREAKING-TIMES.md: a bed takes 0.3 seconds by hand.
        let mut app = app_in_the_yard(GameMode::Survival, bed_yard());
        look_at(&mut app, BED_NEAR);
        let start = app.world().resource::<Seen>().ticks;
        hold_left(&mut app, ticks_of(300) / 2);
        look_at(&mut app, BED_FAR);
        let left = start + ticks_of(300) - 1 - app.world().resource::<Seen>().ticks;
        hold_left(&mut app, left);
        assert!(is_bed(&app, BED_FAR), "one tick is left");
        hold_left(&mut app, 1);
        assert_eq!(block(&app, BED_FAR), None);
        assert_eq!(block(&app, BED_NEAR), None);
    }

    #[test]
    fn a_torch_on_the_other_square_of_a_broken_bed_breaks_too() {
        // specification/BLOCKS.md, Torch: none is left hanging in the air.
        let mut yard = bed_yard();
        let torch = BED_FAR - IVec3::Z;
        yard.set(torch, Some(TORCH));
        let north = BlockStates::new().with(crate::blocks::state::FACING, "north");
        yard.states.insert(torch, north.unwrap_or_default());
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        look_at(&mut app, BED_NEAR);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, torch), None);
        let dropped = &app.world().resource::<Yard>().dropped;
        assert!(dropped.contains(&(torch, ItemStack::of_block(TORCH, 1))));
    }

    #[test]
    fn a_bed_stays_when_the_block_under_it_is_broken() {
        // specification/BLOCKS.md, Bed: it stays where it is, as a workbench
        // does.
        let mut app = app_in_the_yard(GameMode::Creative, bed_yard());
        look_at(&mut app, BED_NEAR - IVec3::Y);
        hold_left(&mut app, 1);
        assert_eq!(block(&app, BED_NEAR - IVec3::Y), None, "the dirt is broken");
        assert!(is_bed(&app, BED_NEAR) && is_bed(&app, BED_FAR));
    }
}

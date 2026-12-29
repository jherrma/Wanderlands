//! Creatures: their kinds, their bodies and their health
//! (`specification/MOBS.md`). Other areas find a creature by its components:
//! the player points at its hit box and hits it, the highlight outlines that
//! box and drawing gives it a look. How creatures appear is in [`appearing`],
//! and how hostile ones vanish in [`vanishing`]. How they
//! are hurt, heal and die is in [`health`], and what they leave in [`drops`].
//! All of them are saved with the world ([`saved`]). The arrows they shoot are in
//! [`arrows`], and the cackler's blast in [`blast`].
//!
//! A creature walks where its [`Steering`] says, which follows the way to its
//! [`ways::Goal`], a murkling's up walls too; a hostile creature gets one when
//! it is after a player ([`hunting`]) and when it wanders ([`wandering`]), and a
//! friendly one when it wanders and when it flees ([`fleeing`]); all others stand
//! still. Scripts decide that ([`minds`]).
//!
//! Creatures and the player push each other aside where they meet ([`apart`]).
//! Hostile ones strike the player up close ([`strikes`]), the murkling after a
//! leap ([`leaping`]), the archer shoots
//! ([`shooting`]), and the cackler laughs and blows itself up ([`cackling`]).
//! Wolves strike the player who hurt them or, once tamed, what their player
//! fights ([`wolves`]). What a wolf bites strikes back ([`fighting_back`]).
//!
//! Birds live in the trees as a script of their own says ([`birds`]). When creatures call
//! is in [`calling`]; that and all else they are heard by is told in
//! [`events::CreatureDid`].
//!
//! Not here yet: no creature breeds, and nothing tames a wolf. A creature of the
//! land in water sinks instead of swimming (issue #239), so one in deep water
//! drowns.

mod apart;
pub mod appearing;
pub mod arrows;
pub mod birds;
pub mod blast;
pub mod body;
pub mod cackling;
mod calling;
pub mod draws;
pub mod drops;
pub mod events;
mod fighting_back;
pub mod fleeing;
pub mod gait;
pub mod ground;
pub mod health;
pub mod hunting;
pub mod idle;
pub mod kinds;
mod leaping;
pub mod minds;
pub mod places;
pub mod saved;
mod search;
pub mod shooting;
mod sight;
mod steps;
pub mod strikes;
pub mod summon;
pub mod told;
pub mod vanishing;
pub mod wandering;
pub mod ways;
pub mod wolves;

use std::marker::PhantomData;

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use crate::app_state::{AppState, moves_on, playing, rules_run_here};
use crate::combat::burning::{Burning, Burns, Touching};
use crate::combat::damage::{Health, Target};
use crate::inventory::drops::tick_items;
use crate::messages::MessageLog;
use crate::player::death::Returned;
use crate::player::events::PlayerDid;
use crate::player::fall::{Fall, Falls};
use crate::player::{PlayerMoves, PlayerSuffers, move_player};
use crate::scripting::air::AirScript;
use crate::scripting::appearing::AppearingScript;
use crate::scripting::attacks::{BlastScript, ShootingScript, StrikingScript};
use crate::scripting::birds::BirdScript;
use crate::scripting::burning::BurningScript;
use crate::scripting::creature_behaviours::Behaviours;
use crate::scripting::creature_life::CreatureLifeScript;
use crate::scripting::creatures::MurklingScript;
use crate::scripting::each_world::ScriptsOfEachWorld;
use crate::scripting::falls::FallsScript;
use crate::worldgen::WorldSeed;
use appearing::Appearing;
use body::{CreatureBody, Steering, squares_in};
use draws::CreatureDraws;
use drops::leave_drops;
use events::CreatureDid;
use gait::Stride;
use ground::CreatureWorld;
use health::{Dying, Living, Vitals, breathe, live, remove_dead};
use idle::Poise;
use kinds::{CreatureKind, Nature, kind};
use wandering::Home;

/// The number of a creature, its own for as long as it is in the world: it
/// gets the next one when it comes into it, those of a save in the order they
/// were saved in. Where creatures act on the same thing in a tick, they do so
/// in the order of their numbers, not in that in which the engine keeps them,
/// which changes with whatever they do.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[component(on_add = take_number)]
pub struct Number(u64);

impl Number {
    pub fn value(self) -> u64 {
        self.0
    }

    /// The one with this value, whether a creature has it or not.
    pub(crate) fn of(number: u64) -> Self {
        Self(number)
    }
}

/// The number the next creature gets.
#[derive(Resource, Debug, Default)]
pub(crate) struct NextNumber(u64);

fn take_number(mut world: DeferredWorld, context: HookContext) {
    let Some(mut next) = world.get_resource_mut::<NextNumber>() else {
        return;
    };
    let number = Number(next.0);
    next.0 += 1;
    if let Some(mut its) = world.get_mut::<Number>(context.entity) {
        *its = number;
    }
}

/// A creature, of the kind with this full id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Number)]
pub struct Creature {
    pub kind: &'static str,
    /// Whether it is young.
    pub young: bool,
}

/// Whether `creature` is of a hostile kind.
pub(crate) fn is_hostile(creature: &Creature) -> bool {
    kind(creature.kind).is_some_and(|kind| kind.nature == Nature::Hostile)
}

/// Marks a creature in a part of the world that is not loaded: it stands
/// still and is not shown until its chunk is loaded again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asleep;

/// What a creature is made of. It ends with the player's stay in the world.
pub type CreatureBundle = (
    Creature,
    CreatureBody,
    Steering,
    Stride,
    Health,
    Fall,
    Vitals,
    Burning,
    Home,
    Poise,
    DespawnOnExit<AppState>,
);

/// A creature of `kind`, `young` or grown, standing with its feet at `feet`
/// and facing `yaw`, with the full health of its kind. There is its home.
pub fn creature(kind: &CreatureKind, young: bool, feet: Vec3, yaw: f32) -> CreatureBundle {
    (
        Creature {
            kind: kind.id,
            young,
        },
        CreatureBody::at(kind.form(young), feet, yaw),
        Steering::default(),
        Stride::of(kind, young),
        Health::of(kind.health),
        Fall::at(feet.y),
        Vitals::of(kind),
        Burning::default(),
        Home(feet.xz()),
        Poise::of(kind),
        DespawnOnExit(AppState::InGame),
    )
}

/// The creatures of the world of another game show what they do ([`told`]).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ToldCreatures;

/// Creatures show that they are hurt, heal, and die when their health is gone,
/// during play: while the in-game menu is open the world is paused.
pub struct CreaturesPlugin;

impl Plugin for CreaturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NextNumber>()
            .init_script::<CreatureLifeScript>()
            .add_message::<CreatureDid>()
            .add_systems(FixedUpdate, (live, remove_dead).chain().run_if(playing))
            .add_systems(
                FixedUpdate,
                (told::show_on, idle::hold_heads)
                    .in_set(ToldCreatures)
                    .run_if(moves_on)
                    .run_if(not(rules_run_here)),
            );
    }
}

/// The creatures in the world `W`: they appear in it or are summoned into it,
/// walk and fall on its blocks, and the hostile ones vanish. The world area adds it for the world it shows.
pub struct CreatureLifePlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CreatureLifePlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CreatureWorld> Plugin for CreatureLifePlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_script::<MurklingScript>()
            .init_script::<StrikingScript>()
            .init_script::<ShootingScript>()
            .init_script::<BlastScript>()
            .init_script::<BurningScript>()
            .init_script::<AirScript>()
            .init_script::<AppearingScript>()
            .init_script::<BirdScript>()
            .init_script::<FallsScript>()
            .init_script::<CreatureLifeScript>()
            .init_resource::<Behaviours>()
            .add_message::<summon::SummonCreature>()
            .add_message::<hunting::HurtByPlayer>()
            .add_message::<fleeing::HurtBy>()
            .add_message::<wolves::AttacksPlayer>()
            .add_message::<strikes::Bite>()
            .add_message::<blast::Blast>()
            .add_message::<PlayerDid>()
            .add_message::<Returned>()
            .add_systems(
                FixedUpdate,
                // After the players have moved: creatures decide by where they
                // are now.
                (
                    (draws::next_tick, wake_and_sleep::<W>).chain(),
                    vanishing::vanish::<W>,
                    minds::hunters_decide::<W>,
                    cackling::cackle,
                    shooting::shoot,
                    minds::others_decide::<W>,
                    birds::live_as_birds::<W>,
                    idle::hold_heads,
                    ways::rest,
                    // After whom it hunts or fights is known, and before those on
                    // foot find their way.
                    leaping::leap::<W>,
                    ways::find_ways::<W>,
                    move_bodies::<W>,
                    burn::<W>,
                    hunting::turn,
                    wolves::turn,
                    // Those that appear, in a group of their own: a chain has
                    // no more than 20 parts.
                    (
                        appearing::groups_appear::<W>,
                        appearing::hostile_appear::<W>,
                        birds::day_birds_appear::<W>,
                        birds::owls_appear::<W>,
                    )
                        .chain(),
                    summon::summon::<W>,
                )
                    .chain()
                    .after(PlayerMoves)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            .add_systems(
                FixedUpdate,
                apart::keep_apart::<W>
                    .after(move_bodies::<W>)
                    .after(PlayerMoves)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            .add_systems(
                FixedUpdate,
                calling::calls
                    .after(move_bodies::<W>)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            // Once everybody stands where the tick leaves them, and before the
            // creatures killed in it die. What hurts the player besides comes
            // first, here and with arrows and blasts.
            .add_systems(
                FixedUpdate,
                (strikes::strike::<W>, strikes::bite_creatures::<W>)
                    .chain()
                    .after(apart::keep_apart::<W>)
                    // Whom a creature reaches depends on how it is turned.
                    .after(hunting::turn)
                    .after(wolves::turn)
                    .after(PlayerSuffers)
                    .before(live)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            // Drowning comes after lava, as it does for the player, so that in
            // a tick in which both are due it does not hold off the lava's
            // greater hit.
            .add_systems(
                FixedUpdate,
                (
                    breathe::<W>.after(burn::<W>).before(live),
                    leave_drops::<W>.after(live).before(remove_dead),
                )
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            // After the player has moved and picked up what lies on the ground.
            .add_systems(
                FixedUpdate,
                (arrows::move_arrows::<W>, arrows::pick_up_arrows)
                    .chain()
                    .after(move_player::<W>)
                    .after(PlayerSuffers)
                    .after(tick_items::<W>)
                    .after(strikes::bite_creatures::<W>)
                    .before(live)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            )
            .init_resource::<Appearing>()
            .add_systems(OnEnter(AppState::InGame), (start_draws, saved::bring_back))
            .add_systems(OnExit(AppState::InGame), forget_draws)
            .add_systems(
                Update,
                vanishing::vanish_on_difficulty
                    .run_if(in_state(AppState::InGame))
                    .run_if(rules_run_here),
            )
            // In the frame in which the player arrives, and once nothing in it
            // changes a creature any more, as one that is gone cannot be.
            .add_systems(
                Last,
                vanishing::vanish_on_return
                    .run_if(in_state(AppState::InGame))
                    .run_if(rules_run_here),
            );
    }
}

/// Takes the seed of this stay's creatures ([`draws`]), unless one was chosen
/// before.
fn start_draws(mut commands: Commands, chosen: Option<Res<CreatureDraws>>) {
    if chosen.is_some() {
        return;
    }
    match WorldSeed::random() {
        Ok(seed) => commands.insert_resource(CreatureDraws::of(seed)),
        Err(error) => error!("no creature appears in this world: {error}"),
    }
}

/// Forgets the seed, the numbers given, what creatures remember and which land
/// had its creatures: they end with the player's stay in the world.
fn forget_draws(
    mut commands: Commands,
    mut appearing: ResMut<Appearing>,
    mut numbers: ResMut<NextNumber>,
    mut behaviours: ResMut<Behaviours>,
) {
    commands.remove_resource::<CreatureDraws>();
    *numbers = NextNumber::default();
    *behaviours = Behaviours::default();
    *appearing = Appearing::default();
}

/// Puts the creatures whose surroundings are no longer loaded to sleep, and
/// wakes those whose surroundings are loaded again.
fn wake_and_sleep<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    creatures: Query<(Entity, &CreatureBody, Has<Asleep>)>,
) {
    for (creature, body, asleep) in &creatures {
        let area = body.creature_box();
        let (low, high) = (area.min.floor().as_ivec3(), area.max.floor().as_ivec3());
        let loaded = [low, high, low.with_x(high.x), low.with_z(high.z)]
            .into_iter()
            .all(|corner| world.is_loaded(corner));
        match (loaded, asleep) {
            (true, true) => {
                commands.entity(creature).remove::<Asleep>();
            }
            (false, false) => {
                commands.entity(creature).insert(Asleep);
            }
            _ => {}
        }
    }
}

/// What a tick of a creature's body reads and moves.
type Moving = (
    &'static Creature,
    &'static Steering,
    &'static mut CreatureBody,
    &'static mut Stride,
    &'static mut Fall,
    &'static mut Health,
    Has<Dying>,
);

/// One tick of every creature's body: it walks where it is steered, stands on
/// the blocks under it or falls, and a long fall hurts it by the player's rule
/// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Moving). A
/// dying creature walks nowhere. Birds move by rules of their own ([`birds`])
/// until they die.
pub(crate) fn move_bodies<W: CreatureWorld>(
    world: Res<W>,
    mut script: NonSendMut<FallsScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut creatures: Query<Moving, Without<Asleep>>,
) {
    let mut falls = Falls {
        script: &mut script,
        messages: &mut messages,
    };
    for (creature, steering, mut body, mut stride, mut fall, mut health, dying) in &mut creatures {
        let kind = kind(creature.kind);
        if !dying && kind.is_some_and(|kind| kind.flies.is_some()) {
            continue;
        }
        let still = Steering::default();
        let steering = if dying { &still } else { steering };
        let swims = kind.is_some_and(|kind| kind.swims);
        let wet = squares_in(body.creature_box()).any(|pos| world.is_water(pos));
        let landed = body.tick(*steering, swims, wet, |pos| world.collision(pos));
        let moved = body.feet - body.before;
        stride.tick(if body.climbing {
            moved.length()
        } else if landed || wet {
            moved.with_y(0.0).length()
        } else {
            0.0
        });
        // One that climbs is held by the wall: it does not fall.
        let fallen = fall.follow(body.feet.y, landed, wet || body.climbing);
        falls.hurt(fallen, Target::Creature, &mut health);
    }
}

/// One tick of fire, lava and burning for every creature
/// ([`crate::combat::burning`]), where its body ended its move of the tick.
/// Nothing hurts one that is dying.
fn burn<W: CreatureWorld>(
    world: Res<W>,
    mut burns: Burns,
    mut creatures: Query<(&CreatureBody, &mut Burning, &mut Health), Living>,
) {
    for (body, mut burning, mut health) in &mut creatures {
        let squares = || squares_in(body.creature_box());
        let touching = Touching {
            fire: squares().any(|pos| world.is_fire(pos)),
            lava: squares().any(|pos| world.is_lava(pos)),
            water: squares().any(|pos| world.is_water(pos)),
        };
        burns.tick(&mut burning, &mut health, Target::Creature, touching);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app_state::PauseState;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::fence::FENCE;
    use crate::blocks::state::BlockStates;
    use crate::creatures::hunting::HurtByPlayer;
    use crate::day_night::PlayTime;
    use crate::difficulty::Difficulty;
    use crate::inventory::drops::{ItemWorld, LyingItem};
    use crate::items::stack::ItemStack;
    use crate::light::place::PlaceLight;
    use crate::player::ground::Collision;
    use crate::player::movement::Body;
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use crate::world::block_kinds::collision_in;
    use crate::worldgen::Tuning;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::collections::HashMap;

    /// Tells `creature` that a player in the world, if there is one, hit it from `from`.
    pub(crate) fn tell_of_a_hit(app: &mut App, creature: Entity, from: Vec3) {
        let world = app.world_mut();
        let mut players = world.query_filtered::<Entity, With<Body>>();
        let by = players.iter(world).next().unwrap_or(Entity::PLACEHOLDER);
        world.write_message(HurtByPlayer { creature, by, from });
    }

    /// A world of grass blocks up to level 64, loaded within `loaded` blocks
    /// of its middle, with the blocks put into it and the same light
    /// everywhere.
    #[derive(Resource)]
    pub(crate) struct Meadow {
        pub loaded: i32,
        pub light: PlaceLight,
        put: HashMap<IVec3, Option<&'static str>>,
        states: HashMap<IVec3, BlockStates>,
        items: Vec<LyingItem>,
    }

    impl Default for Meadow {
        fn default() -> Self {
            Self {
                loaded: 64,
                light: PlaceLight::OPEN,
                put: HashMap::new(),
                states: HashMap::new(),
                items: Vec::new(),
            }
        }
    }

    impl Meadow {
        /// The meadow in the same light `light` everywhere.
        pub fn lit(light: PlaceLight) -> Self {
            Self {
                light,
                ..Self::default()
            }
        }

        pub fn put(&mut self, pos: IVec3, id: &'static str) {
            self.put.insert(pos, Some(id));
        }

        pub fn put_in_states(&mut self, pos: IVec3, id: &'static str, states: BlockStates) {
            self.put(pos, id);
            self.states.insert(pos, states);
        }

        pub fn take(&mut self, pos: IVec3) {
            self.put.insert(pos, None);
        }
    }

    impl BlockAccess for Meadow {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let ground = (pos.y <= 64).then_some(crate::blocks::def::GRASS_BLOCK_ID);
            let here = self.put.get(&pos).copied().unwrap_or(ground);
            here.filter(|_| self.is_loaded(pos))
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.states.get(&pos).cloned().unwrap_or_default()
        }

        fn holds(&self, pos: IVec3) -> bool {
            self.is_loaded(pos)
        }

        fn remove_block(&mut self, _pos: IVec3) -> bool {
            false
        }

        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }

        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    impl crate::player::ground::Ground for Meadow {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn collision(&self, pos: IVec3) -> Collision {
            self.block_id(pos).map_or(Collision::Passable, |id| {
                collision_in(id, &self.block_states(pos))
            })
        }

        fn is_water(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(crate::blocks::breaking::WATER_ID)
        }

        fn eye_in_water(&self, eye: Vec3) -> bool {
            self.is_water(eye.floor().as_ivec3())
        }

        fn lava_level(&self, pos: IVec3) -> Option<u8> {
            (self.block_id(pos) == Some(crate::blocks::breaking::LAVA_ID))
                .then_some(crate::fluids::water::STILL)
        }

        fn is_fire(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(crate::fire::FIRE_ID)
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    impl ItemWorld for Meadow {
        fn lying_items(&self) -> &[LyingItem] {
            &self.items
        }

        fn lying_items_mut(&mut self) -> &mut Vec<LyingItem> {
            &mut self.items
        }

        fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool) {
            self.items.push(LyingItem {
                key: self.items.len() as u64,
                chunk: IVec2::ZERO,
                stack,
                position,
                velocity: Vec3::ZERO,
                ticks_lying: 0,
                can_pick_up,
            });
        }

        fn holds(&self, pos: IVec3) -> bool {
            self.is_loaded(pos)
        }
    }

    impl CreatureWorld for Meadow {
        fn is_loaded(&self, pos: IVec3) -> bool {
            pos.x.abs().max(pos.z.abs()) < self.loaded
        }

        fn settled_chunks(&self) -> Vec<IVec2> {
            let reach = self.loaded / 16 - 1;
            (-reach..reach)
                .flat_map(|z| (-reach..reach).map(move |x| IVec2::new(x, z)))
                .collect()
        }

        fn lowest(&self) -> i32 {
            60
        }

        fn highest_in(&self, _column: IVec2) -> i32 {
            90
        }

        fn light_at(&self, _pos: IVec3) -> PlaceLight {
            self.light
        }

        fn land(&self) -> (WorldSeed, Tuning) {
            (WorldSeed::chosen(1), Tuning::default())
        }
    }

    /// A test app in play in a meadow on peaceful, one tick for each update,
    /// in which no creature appears by itself, and those that are after nobody
    /// stand.
    pub(crate) fn app_in_the_meadow() -> App {
        let unloaded = Meadow {
            loaded: 0,
            ..Meadow::default()
        };
        let mut app = app_in(unloaded, Difficulty::Peaceful);
        app.world_mut().remove_resource::<CreatureDraws>();
        app.insert_resource(Behaviours::of_fights());
        app.insert_resource(Meadow::default());
        app
    }

    /// A test app in play in `meadow` on `difficulty`, at noon, one tick for
    /// each update.
    pub(super) fn app_in(meadow: Meadow, difficulty: Difficulty) -> App {
        app_with(meadow, difficulty, |app| {
            app.add_plugins(crate::combat::damage::DamagePlugin);
        })
    }

    /// [`app_in`] with what `more` adds before play starts, which the short
    /// protection after damage has to be part of.
    pub(super) fn app_with(
        meadow: Meadow,
        difficulty: Difficulty,
        more: impl FnOnce(&mut App),
    ) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .insert_resource(meadow)
            .insert_resource(CreatureDraws::of(WorldSeed::chosen(7)))
            .insert_resource(PlayTime {
                start: 6_000,
                ticks: 0,
                ..default()
            })
            .insert_resource(difficulty)
            .add_plugins((CreaturesPlugin, CreatureLifePlugin::<Meadow>::default()));
        more(&mut app);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    pub(super) fn set_pause(app: &mut App, pause: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(pause);
        app.update();
    }

    pub(crate) fn put(app: &mut App, kind: &CreatureKind, feet: Vec3) -> Entity {
        app.world_mut().spawn(creature(kind, false, feet, 0.0)).id()
    }

    pub(super) fn creatures(app: &mut App) -> usize {
        let mut creatures = app.world_mut().query::<&Creature>();
        creatures.iter(app.world()).count()
    }

    fn feet_of(app: &App, creature: Entity) -> Option<Vec3> {
        app.world()
            .get::<CreatureBody>(creature)
            .map(|body| body.feet)
    }

    fn put_dying(app: &mut App) {
        let dying = put(app, &kinds::TEST_CUBE, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut().entity_mut(dying).insert(Health::of(0.0));
    }

    #[test]
    fn a_creature_with_no_health_stays_while_the_in_game_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // exactly as it was while the menu is open.
        let mut app = app_in_the_meadow();
        set_pause(&mut app, PauseState::Paused);
        put_dying(&mut app);
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(creatures(&mut app), 1, "nothing is removed behind the menu");
    }

    #[test]
    fn a_creature_with_no_health_is_removed_after_the_in_game_menu_closes() {
        let mut app = app_in_the_meadow();
        set_pause(&mut app, PauseState::Paused);
        put_dying(&mut app);
        app.update();
        set_pause(&mut app, PauseState::Playing);
        // It falls over and fades away first (game-mechanics/CREATURES.md,
        // Hurt and death: 40 ticks).
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(creatures(&mut app), 0);
    }

    #[test]
    fn a_long_fall_hurts_a_creature_as_it_hurts_the_player() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving;
        // game-mechanics/PLAYER.md: 1 point for each block beyond 3.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 70.0, 0.5));
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(Vec3::new(0.5, 65.0, 0.5)));
        let left = app.world().get::<Health>(cow).map(|health| health.points);
        assert_eq!(left, Some(kinds::COW.health - 2.0));
    }

    /// Fills every place a creature at 0.5, 65, 0.5 stands in with `block`,
    /// or empties them.
    fn fill(app: &mut App, block: Option<&'static str>) {
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, z) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            let pos = IVec3::new(x, 65, z);
            match block {
                Some(id) => meadow.put(pos, id),
                None => meadow.take(pos),
            }
        }
    }

    /// Runs `ticks` ticks. Returns the ticks, counted from 1, in which
    /// `creature` lost health, and how much.
    fn losses(app: &mut App, creature: Entity, ticks: u32) -> Vec<(u32, f32)> {
        let health = |app: &App| app.world().get::<Health>(creature).map(|h| h.points);
        let mut losses = Vec::new();
        for tick in 1..=ticks {
            let before = health(app);
            app.update();
            let lost = before.zip(health(app)).map(|(before, now)| before - now);
            assert!(lost.is_some(), "the creature is there in tick {tick}");
            losses.extend(lost.filter(|&lost| lost != 0.0).map(|lost| (tick, lost)));
        }
        losses
    }

    #[test]
    fn a_creature_is_hurt_in_lava_and_burns_on_after_it() {
        // specification/FLUIDS.md, Lava: creatures take the same damage in
        // the same way; game-mechanics/FLUIDS.md, Lava: 4 points every 10
        // ticks, then 1 point every second for 300 ticks.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut().entity_mut(cow).insert(Health::of(100.0));
        assert_eq!(losses(&mut app, cow, 30), [], "unhurt on dry land");
        fill(&mut app, Some(crate::blocks::breaking::LAVA_ID));
        let in_lava = losses(&mut app, cow, 25);
        assert_eq!(in_lava, [(1, 4.0), (11, 4.0), (21, 4.0)]);
        fill(&mut app, None);
        let after: Vec<_> = (1..=15).map(|second| (second * 20, 1.0)).collect();
        assert_eq!(losses(&mut app, cow, 400), after);
    }

    #[test]
    fn every_kind_of_creature_is_hurt_in_fire_and_burns_on_after_it() {
        // specification/FIRE.md, Fire, the player and creatures; game-
        // mechanics/FIRE.md, Fire: damage: 1 point every 10 ticks, and from
        // 20 ticks in it on burning, 1 point every second.
        let everywhere: Vec<_> = (-9..=9)
            .flat_map(|x| (-9..=9).map(move |z| (x, z)))
            .flat_map(|(x, z)| (65..=75).map(move |y| IVec3::new(x, y, z)))
            .collect();
        for &kind in kinds::all() {
            for young in [false, true] {
                let unloaded = Meadow {
                    loaded: 0,
                    ..Meadow::default()
                };
                let mut app = app_in(unloaded, Difficulty::Medium);
                app.world_mut().remove_resource::<CreatureDraws>();
                app.insert_resource(Meadow::default());
                let feet = Vec3::new(0.5, 65.0, 0.5);
                let it = app.world_mut().spawn(creature(kind, young, feet, 0.0)).id();
                app.world_mut().entity_mut(it).insert(Health::of(100.0));
                let about = format!("{}, young: {young}", kind.id);
                let mut meadow = app.world_mut().resource_mut::<Meadow>();
                for &pos in &everywhere {
                    meadow.put(pos, crate::fire::FIRE_ID);
                }
                let in_fire = losses(&mut app, it, 25);
                assert_eq!(in_fire, [(1, 1.0), (11, 1.0), (21, 1.0)], "{about}");
                let mut meadow = app.world_mut().resource_mut::<Meadow>();
                for &pos in &everywhere {
                    meadow.take(pos);
                }
                let after = losses(&mut app, it, 45);
                assert_eq!(after, [(20, 1.0), (40, 1.0)], "{about}");
            }
        }
    }

    #[test]
    fn a_creature_whose_health_lava_takes_dies() {
        // specification/MOBS.md, Health and death. A cow has 10 points.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 65.0, 0.5));
        fill(&mut app, Some(crate::blocks::breaking::LAVA_ID));
        let is_dying = |app: &App| app.world().get::<Dying>(cow).is_some();
        assert_eq!(losses(&mut app, cow, 20), [(1, 4.0), (11, 4.0)]);
        assert!(!is_dying(&app));
        assert_eq!(losses(&mut app, cow, 1), [(1, 2.0)]);
        assert!(is_dying(&app), "in the tick its health is gone");
    }

    #[test]
    fn a_drowning_hit_due_in_the_same_tick_does_not_hold_off_the_lava() {
        // game-mechanics/FLUIDS.md, Lava: 4 points every 10 ticks; game-
        // mechanics/CREATURES.md, Health and air: 2 points in tick 300 and
        // every 20 ticks. No source of truth for which comes first: the
        // choice made here is the player's, that lava always hurts at once.
        let water = crate::blocks::breaking::WATER_ID;
        let lava = crate::blocks::breaking::LAVA_ID;
        let drowning: &[(u32, f32)] = &[(1, 2.0), (21, 2.0)];
        let both: &[(u32, f32)] = &[(1, 4.0), (11, 4.0), (21, 4.0)];
        for (at_the_feet, hits) in [(water, drowning), (lava, both)] {
            let mut app = app_in_the_meadow();
            let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 65.0, 0.5));
            app.world_mut().entity_mut(cow).insert(Health::of(100.0));
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            meadow.put(IVec3::new(0, 66, 0), water);
            assert_eq!(losses(&mut app, cow, 299), []);
            fill(&mut app, Some(at_the_feet));
            assert_eq!(losses(&mut app, cow, 25), hits);
        }
    }

    #[test]
    fn water_puts_a_burning_creature_out() {
        // specification/FLUIDS.md, Water and fire.
        let mut app = app_in_the_meadow();
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut().entity_mut(cow).insert(Burning::saved(250));
        fill(&mut app, Some(crate::blocks::breaking::WATER_ID));
        assert_eq!(losses(&mut app, cow, 1), []);
        fill(&mut app, None);
        assert_eq!(losses(&mut app, cow, 300), []);
    }

    /// Steers `creature` to +X at 1 block a second for `ticks` ticks.
    fn walk_east(app: &mut App, creature: Entity, ticks: u32) -> Option<Vec3> {
        app.world_mut()
            .entity_mut(creature)
            .insert(Steering::walk(Vec2::X, 1.0));
        for _ in 0..ticks {
            app.update();
        }
        feet_of(app, creature)
    }

    #[test]
    fn a_creature_climbs_onto_and_over_a_bed_and_is_stopped_by_a_fence() {
        // specification/MOBS.md, How creatures move: a bed is a one-block step
        // like any other, and a fence is too high for any creature.
        for (block, passes) in [
            (crate::blocks::def::GRASS_BLOCK_ID, true),
            (BED.id, true),
            (FENCE.id, false),
        ] {
            let mut app = app_in_the_meadow();
            for z in -2..=2 {
                app.world_mut()
                    .resource_mut::<Meadow>()
                    .put(IVec3::new(3, 65, z), block);
            }
            let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 65.0, 0.5));
            let mut highest: f32 = 0.0;
            for _ in 0..140 {
                let feet = walk_east(&mut app, cow, 1);
                if feet.is_some_and(|feet| feet.x > 3.0 && feet.x < 4.0) {
                    highest = highest.max(feet.map_or(0.0, |feet| feet.y));
                }
            }
            let feet = feet_of(&app, cow);
            assert_eq!(
                feet.map(|feet| feet.x) > Some(4.5),
                passes,
                "{block}: at {feet:?}"
            );
            if passes {
                assert!(highest >= 66.0, "{block}: over it, not through it");
                assert_eq!(feet.map(|feet| feet.y), Some(65.0), "{block}: down again");
            }
        }
    }

    #[test]
    fn a_creature_that_falls_onto_a_bed_lies_on_it_and_can_leave_it() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: its collision is 1 block
        // high.
        let mut app = app_in_the_meadow();
        app.world_mut()
            .resource_mut::<Meadow>()
            .put(IVec3::new(0, 65, 0), BED.id);
        let cow = put(&mut app, &kinds::COW, Vec3::new(0.5, 67.0, 0.5));
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(Vec3::new(0.5, 66.0, 0.5)));
        let feet = walk_east(&mut app, cow, 60);
        assert_eq!(feet.map(|feet| feet.y), Some(65.0), "at {feet:?}");
    }

    #[test]
    fn a_creature_where_the_world_is_not_loaded_waits_there() {
        // specification/MOBS.md: friendly creatures stay in the world. The
        // ground of a part that is not loaded is not there to hold them.
        let mut app = app_in_the_meadow();
        let feet = Vec3::new(40.5, 65.0, 0.5);
        let cow = put(&mut app, &kinds::COW, feet);
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(feet));
        assert!(app.world().get::<Asleep>(cow).is_some());
        app.world_mut().resource_mut::<Meadow>().loaded = 64;
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(feet_of(&app, cow), Some(feet), "its ground is back");
        assert!(app.world().get::<Asleep>(cow).is_none());
    }

    #[test]
    fn a_summoned_creature_is_in_the_world_until_the_player_leaves_it() {
        let mut app = app_in_the_meadow();
        app.world_mut().write_message(summon::SummonCreature {
            kind: kinds::HORSE.id.to_owned(),
            young: true,
            feet: Vec3::new(2.5, 65.0, 2.5),
            yaw: 1.0,
        });
        app.update();
        app.update();
        assert_eq!(creatures(&mut app), 1);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(creatures(&mut app), 0, "it does not outlast the world");
    }
}

//! A falling block that lands on the player hurts the player
//! (`specification/FALLING-BLOCKS.md`, The player and falling blocks): a hit
//! when it lands, and then a little more every few ticks while the player
//! stays inside it. The block and the player overlap; the player is not
//! pushed out. A player who returns inside blocks, at a blocked bed or at the
//! world's original spawn point, is hurt in the same way
//! ([`Buried::around`]). How much it hurts, and how often, is in the script
//! `data/scripts/core/falls.lua` ([`FallsScript`]). The player is hurt by the damage rule
//! ([`crate::combat::damage`]), so in creative mode not at all.

use bevy::prelude::*;

use super::{Ending, FallEnded, FallingWorld};
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::movement::{Body, WIDTH, covered};
use crate::scripting::falls::FallsScript;
use crate::scripting::stopped::answer;

/// Whether the player's body and the block at `place` overlap. Touching
/// faces, such as standing on the block, is not overlapping.
pub fn inside(body: &Body, place: IVec3) -> bool {
    let half = WIDTH / 2.0;
    let low = body.feet - Vec3::new(half, 0.0, half);
    let high = body.feet + Vec3::new(half, body.height(), half);
    let block_low = place.as_vec3();
    let block_high = block_low + Vec3::ONE;
    low.cmplt(block_high).all() && high.cmpgt(block_low).all()
}

/// The landed blocks the player is inside, or the squares a player returned
/// into, and the ticks since they were last hurt there or got inside.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Buried {
    places: Vec<IVec3>,
    since_hit: u32,
}

impl Buried {
    /// Every square `body` reaches into, for a player put where blocks may
    /// be (`specification/PLAYER.md`, Spawn point). Those that hold nothing
    /// the body overlaps are forgotten in the next tick, or, on land that is
    /// not made yet, in the first tick after it is made.
    pub fn around(body: &Body) -> Self {
        Self {
            places: covered(body.feet, body.height()).collect(),
            since_hit: 0,
        }
    }

    /// The same for a player whom a saved world puts back inside blocks,
    /// last hurt there `since_hit` ticks ago ([`Self::since_hit`]).
    pub fn saved(body: &Body, since_hit: u32) -> Self {
        Self {
            since_hit,
            ..Self::around(body)
        }
    }

    /// How many ticks ago the player was last hurt inside these blocks, or
    /// got inside them; `None` when they are inside none.
    pub fn since_hit(&self) -> Option<u32> {
        (!self.is_out()).then_some(self.since_hit)
    }

    /// Adds the block that landed at `place` on the player.
    pub fn add(&mut self, place: IVec3) {
        if !self.places.contains(&place) {
            self.places.push(place);
        }
    }

    /// Whether the player is inside none of these blocks.
    pub fn is_out(&self) -> bool {
        self.places.is_empty()
    }

    /// One tick of staying inside: forgets each block the player has moved
    /// out of, or that `held` says is gone, and returns the damage this tick
    /// takes. `hurts` gives it for the ticks since the last hurt, with those
    /// ticks after it, if anything says it.
    pub fn tick(
        &mut self,
        body: &Body,
        held: impl Fn(IVec3) -> bool,
        hurts: impl FnOnce(u32) -> Option<(f32, u32)>,
    ) -> f32 {
        self.places
            .retain(|&place| held(place) && inside(body, place));
        if self.places.is_empty() {
            self.since_hit = 0;
            return 0.0;
        }
        let Some((damage, since_hit)) = hurts(self.since_hit) else {
            return 0.0;
        };
        self.since_hit = since_hit;
        damage
    }
}

/// A landed block's damage of `amount` health points.
fn landed_block(amount: f32) -> Damage {
    Damage {
        source: Source::LandedBlock,
        amount,
    }
}

/// Hurts the player for every block that landed on them in this tick, and
/// for staying inside landed blocks.
pub(super) fn hurt_player<W: FallingWorld + Resource>(
    mut commands: Commands,
    world: Res<W>,
    mode: Option<Res<GameMode>>,
    mut ended: MessageReader<FallEnded>,
    mut script: NonSendMut<FallsScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut players: Query<(Entity, &Body, &mut Health, Option<&mut Buried>)>,
) {
    let mode = mode.as_deref().copied().unwrap_or_default();
    let landings: Vec<(IVec3, u32)> = ended
        .read()
        .filter_map(|FallEnded(ending)| match ending {
            Ending::Landed { place, fallen, .. } => Some((*place, *fallen)),
            Ending::Broke { .. } => None,
        })
        .collect();
    for (player, body, mut health, mut buried) in &mut players {
        if let Some(buried) = buried.as_deref_mut() {
            let damage = buried.tick(
                body,
                |place| world.overlaps(place, body),
                |since| answer(script.buried(since), &mut messages),
            );
            health.take(Target::Player(mode), landed_block(damage));
        }
        let hits: Vec<(IVec3, u32)> = landings
            .iter()
            .copied()
            .filter(|&(place, _)| inside(body, place))
            .collect();
        if hits.is_empty() {
            continue;
        }
        let mut added = Buried::default();
        let buried = match buried.as_deref_mut() {
            Some(buried) => buried,
            None => &mut added,
        };
        for (place, fallen) in hits {
            if let Some(damage) = answer(script.block_lands(fallen), &mut messages) {
                health.take(Target::Player(mode), landed_block(damage));
            }
            buried.add(place);
        }
        if added != Buried::default() {
            commands.entity(player).insert(added);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::AppState;
    use crate::blocks::access::BlockAccess;
    use crate::falling::FallingPlugin;
    use crate::falling::tests::{TestWorld, ground};
    use crate::player::health::MAX_HEALTH;
    use crate::tick::TICKS_PER_SECOND;

    const SAND: &str = "wanderlands:block:sand";

    #[test]
    fn the_landing_hit_is_one_heart_for_each_place_fallen_and_at_most_20_hearts() {
        // game-mechanics/FALLING-BLOCKS.md, Landing damage: 2 HP for each
        // block fallen, at most 40 HP.
        let mut script = FallsScript::default();
        for (fallen, damage) in [
            (0, 0.0),
            (1, 2.0),
            (6, 12.0),
            (20, 40.0),
            (21, 40.0),
            (u32::MAX, 40.0),
        ] {
            let hit = script.block_lands(fallen);
            assert_eq!(hit, Ok(Some(damage)), "{fallen} blocks");
        }
    }

    #[test]
    fn a_block_where_the_player_stands_is_inside_and_one_beside_or_below_is_not() {
        let body = Body::at(Vec3::new(0.5, 4.0, 0.5), 0.0);
        assert!(inside(&body, IVec3::new(0, 4, 0)), "at the feet");
        assert!(inside(&body, IVec3::new(0, 5, 0)), "at the head");
        assert!(!inside(&body, IVec3::new(0, 3, 0)), "stood on");
        assert!(!inside(&body, IVec3::new(1, 4, 0)), "beside");
        assert!(!inside(&body, IVec3::new(0, 6, 0)), "above the head");
        let edge = Body::at(Vec3::new(0.9, 4.0, 0.5), 0.0);
        assert!(
            inside(&edge, IVec3::new(1, 4, 0)),
            "the body reaches into it"
        );
    }

    /// The damage of each of `ticks` ticks of `body` in `buried`, whose blocks
    /// are still `there` or gone.
    fn ticks_inside(buried: &mut Buried, body: &Body, ticks: u32, there: bool) -> Vec<f32> {
        let mut script = FallsScript::default();
        (0..ticks)
            .map(|_| buried.tick(body, |_| there, |since| script.buried(since).ok().flatten()))
            .collect()
    }

    #[test]
    fn inside_a_landed_block_the_player_loses_1_hp_every_10_ticks() {
        // game-mechanics/FALLING-BLOCKS.md, Landing damage.
        let body = Body::at(Vec3::new(0.5, 4.0, 0.5), 0.0);
        let mut buried = Buried::default();
        buried.add(IVec3::new(0, 4, 0));
        let damage = ticks_inside(&mut buried, &body, 30, true);
        let hurt_at: Vec<usize> = (0..30).filter(|&n| damage[n] > 0.0).collect();
        assert_eq!(hurt_at, vec![9, 19, 29], "every tenth tick");
        assert_eq!(damage.iter().sum::<f32>(), 3.0, "1 HP each time");
    }

    #[test]
    fn once_the_block_is_gone_the_damage_stops() {
        let mut buried = Buried::default();
        buried.add(IVec3::new(0, 4, 0));
        let body = Body::at(Vec3::new(0.5, 4.0, 0.5), 0.0);
        let damage = ticks_inside(&mut buried, &body, 30, false);
        assert_eq!(damage, vec![0.0; 30]);
        assert!(buried.is_out());
    }

    // AGENTS.md rule 28: a damaged save can hold any number of ticks.
    #[test]
    fn a_player_back_inside_blocks_is_hurt_within_10_ticks_whatever_the_save_says() {
        let body = Body::at(Vec3::new(0.5, 4.0, 0.5), 0.0);
        for since_hit in [0, 9, 10, u32::MAX] {
            let mut buried = Buried::saved(&body, since_hit);
            let damage = ticks_inside(&mut buried, &body, 10, true);
            assert_eq!(
                damage.iter().sum::<f32>(),
                1.0,
                "last hurt {since_hit} ticks ago"
            );
        }
    }

    /// A test app in game in `mode`: falling in a world of stone up to
    /// level 3, and the player standing on it at column (0, 0).
    fn app_with_player(mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick per update, at the game's tick rate.
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .init_state::<AppState>()
            .insert_resource(mode)
            .insert_resource(TestWorld::made(&ground(3)))
            .add_plugins((
                FallingPlugin::<TestWorld>::default(),
                crate::combat::damage::DamagePlugin,
            ));
        app.world_mut().spawn((
            Body::at(Vec3::new(0.5, 4.0, 0.5), 0.0),
            crate::player::health::full_health(),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn health(app: &mut App) -> f32 {
        let mut players = app.world_mut().query::<&Health>();
        players
            .single(app.world())
            .map_or(0.0, |health| health.points)
    }

    /// Places sand at `place` and runs until it has landed.
    fn drop_sand(app: &mut App, place: IVec3, lands: IVec3) {
        assert!(
            app.world_mut()
                .resource_mut::<TestWorld>()
                .put_block(place, SAND)
        );
        for _ in 0..100 {
            app.update();
            if app.world().resource::<TestWorld>().at(lands) == Some(SAND) {
                break;
            }
        }
        assert_eq!(
            app.world().resource::<TestWorld>().at(lands),
            Some(SAND),
            "the sand landed"
        );
    }

    #[test]
    fn sand_landing_on_the_player_hurts_them_one_heart_per_place_fallen() {
        // specification/FALLING-BLOCKS.md, The player and falling blocks;
        // game-mechanics/FALLING-BLOCKS.md: 2 HP for each of the 6 places
        // from level 10 to level 4.
        let mut app = app_with_player(GameMode::Survival);
        drop_sand(&mut app, IVec3::new(0, 10, 0), IVec3::new(0, 4, 0));
        assert_eq!(health(&mut app), MAX_HEALTH - 12.0);
    }

    #[test]
    fn the_player_keeps_losing_health_inside_the_block_until_they_move_out() {
        let mut app = app_with_player(GameMode::Survival);
        drop_sand(&mut app, IVec3::new(0, 10, 0), IVec3::new(0, 4, 0));
        let landed = health(&mut app);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(health(&mut app), landed - 2.0, "1 HP every 10 ticks");
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet.y = 5.0;
        }
        let out = health(&mut app);
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(health(&mut app), out, "on top of the block, out of it");
    }

    #[test]
    fn sand_landing_beside_the_player_does_not_hurt_them() {
        let mut app = app_with_player(GameMode::Survival);
        drop_sand(&mut app, IVec3::new(1, 10, 0), IVec3::new(1, 4, 0));
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(health(&mut app), MAX_HEALTH);
    }

    #[test]
    fn in_creative_mode_a_landing_block_does_not_hurt_the_player() {
        // specification/GAME-MODES.md, Creative: the player cannot be hurt.
        let mut app = app_with_player(GameMode::Creative);
        drop_sand(&mut app, IVec3::new(0, 10, 0), IVec3::new(0, 4, 0));
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(health(&mut app), MAX_HEALTH);
    }
}

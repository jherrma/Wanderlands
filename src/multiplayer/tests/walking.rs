//! A guest moves in the world of the host as in their own.

use std::f32::consts::FRAC_PI_2;

use super::land::{content, land, world_state};
use super::*;
use crate::controls::Action;
use crate::difficulty::Difficulty;
use crate::multiplayer::land::content_digest;
use crate::player::hunger::PlayerHunger;
use crate::player::input::PlayerInput;
use crate::player::testing::OwnPlayer;
use crate::protocol::{BodyState, Chunk, ChunkPlace, Finite, OwnBody, Point};

const WATER: &str = "wanderlands:fluid:water";

impl Party {
    /// A world with the rules of the game, which Anna visits. Both stand on a floor
    /// with a step and a pool in it.
    pub(super) fn walking() -> (Self, Entity) {
        let mut party = Self::start_with(RulesPlugins::<ChunkStore>::default());
        party.app.insert_resource(Difficulty::Peaceful);
        let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
        let start = world.start_feet().floor().as_ivec3();
        for x in -8..=8 {
            let step = start + IVec3::new(x, 0, -6);
            assert_eq!(world.set_block(step, STONE_ID), Ok(()));
            for z in -16..-8 {
                for y in 0..4 {
                    let id = if x.abs() == 8 || z == -16 {
                        STONE_ID
                    } else {
                        WATER
                    };
                    let place = start + IVec3::new(x, y - 4, z);
                    assert_eq!(world.set_block(place, id), Ok(()));
                }
            }
        }
        party.visit("Anna");
        let anna = party.players()[0].1;
        (party, anna)
    }

    /// `actions` are held at the keyboard of the visitor.
    fn hold(&mut self, actions: &[Action]) {
        let mut input = PlayerInput::default();
        actions.iter().for_each(|action| input.hold(*action));
        *self.visitor.own_mut::<PlayerInput>() = input;
    }

    fn own_body(&self) -> Body {
        *self.visitor.own::<Body>()
    }

    /// Where the host has `player`.
    fn body_of(&self, player: Entity) -> Body {
        let body = self.app.world().get::<Body>(player);
        *body.unwrap_or_else(|| unreachable!("they are in the world"))
    }
}

/// Where the guest is after each tick of a walk over the step into the pool and a
/// swim in it, on a connection that brings what was sent only every `every` ticks
/// and loses one datagram in `loses` of theirs. Then where the host has them.
fn walk(every: usize, loses: usize) -> (Vec<Body>, Body) {
    use Action::{Forward, Jump, Left, Run};
    let (mut party, anna) = Party::walking();
    let mut bodies = Vec::new();
    let script: [(&[Action], usize); 5] = [
        (&[Forward], 10),
        (&[Forward, Run, Jump], 40),
        (&[Forward, Left], 40),
        (&[Jump, Left], 30),
        (&[], 30),
    ];
    for (actions, ticks) in script {
        party.hold(actions);
        for _ in 0..ticks {
            let at = bodies.len();
            party.visitor.update();
            if at % loses == 0
                && let Some(Wire(_, Some(guest))) = party.wires.last_mut()
                && let Ok(lost) = guest.outgoing.motion.try_recv()
            {
                guest.unsent.sent(&lost);
            }
            if at % every == 0 {
                party.wires.iter_mut().for_each(Wire::carry);
            }
            party.app.update();
            bodies.push(party.own_body());
        }
    }
    (0..20).for_each(|_| party.frame());
    assert_eq!(party.visit_state(), Some(State::Playing));
    (bodies, party.body_of(anna))
}

// Issue #1235: a guest can walk, run, jump and swim as smoothly as when playing
// alone. What they see of it does not depend on the connection.
#[test]
fn a_guest_moves_the_same_on_a_slow_connection_that_loses_messages() {
    let (near, there) = walk(1, usize::MAX);
    assert!(near.iter().any(|body| body.running), "runs");
    assert!(near.iter().any(|body| body.jumped), "jumps");
    assert!(near.iter().any(|body| body.swimming), "swims");
    let last = near.last().copied();
    assert_eq!(last, Some(there), "the host has them at the same place");
    let (far, there) = walk(4, 3);
    assert!(near == far, "the same way, tick by tick");
    assert_eq!(last, Some(there), "the host has them at the same place");
}

// specification/MULTIPLAYER.md, Playing together: when the server disagrees, the
// player is put right.
#[test]
fn a_guest_is_put_right_where_the_host_disagrees() {
    let (mut party, anna) = Party::walking();
    party.hold(&[Action::Back]);
    (0..5).for_each(|_| party.frame());
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        body.feet.x += 2.0;
    }
    (0..5).for_each(|_| party.frame());
    party.hold(&[]);
    (0..20).for_each(|_| party.frame());
    let body = party.own_body();
    assert_eq!(body, party.body_of(anna));
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    assert_eq!(body.feet.x, start.x + 2.0);
    assert!(body.feet.z > start.z + 1.0, "they walked on meanwhile");
}

// specification/FOOD-AND-HUNGER.md, When hunger is low or empty. The host knows
// how hungry the guest is, and their game has to know it to move them the same.
#[test]
fn a_hungry_guest_cannot_run() {
    let (mut party, anna) = Party::walking();
    let hungry = PlayerHunger {
        points: 3,
        ..default()
    };
    party.app.world_mut().entity_mut(anna).insert(hungry);
    (0..5).for_each(|_| party.frame());
    assert_eq!(party.visitor.own::<PlayerHunger>().points, 3);
    party.hold(&[Action::Forward, Action::Run]);
    (0..5).for_each(|_| party.frame());
    assert!(!party.own_body().running);
}

/// A guest in the hands of the test, who is in the world with the rules, and the
/// entity that is theirs.
fn guest_by_hand() -> (Party, GuestLink, Entity) {
    let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
    party.app.insert_resource(Difficulty::Peaceful);
    let guest = party.guest_in(State::Playing, "Ben");
    let ben = party.players()[0].1;
    (party, guest, ben)
}

/// What the guest wishes in the tick `tick`, changed by `how`.
fn wish(tick: u64, how: impl Fn(&mut Moves)) -> ClientMessage {
    let ClientMessage::Input(mut sent) = input(tick) else {
        unreachable!("it is input");
    };
    how(&mut sent.now);
    ClientMessage::Input(sent)
}

// PROTOCOL.md, Playing: one input per tick, and the server moves the body itself.
#[test]
fn a_guest_who_cheats_gets_no_further_than_others() {
    let (mut party, guest, ben) = guest_by_hand();
    let before = party.body_of(ben);
    for frame in 0..20 {
        // Many inputs in each frame, and numbers from far ahead.
        guest.send(&wish(frame * 3 + 1, |moves| moves.fly = true));
        guest.send(&wish(u64::MAX - 40 + frame, |moves| moves.run = true));
        party.frame();
    }
    let body = party.body_of(ben);
    assert!(!body.flying, "in survival mode");
    let far = body.feet.distance(before.feet);
    // game-mechanics/PLAYER.md, Player: movement: running, 7 blocks a second.
    assert!((1.0..7.0).contains(&far), "{far} blocks in a second");
}

// PROTOCOL.md, Playing: the body of a guest who sends nothing falls.
#[test]
fn a_guest_who_says_nothing_does_not_hang_in_the_air() {
    let (mut party, guest, ben) = guest_by_hand();
    let start = party.body_of(ben).feet;
    let high = Body::at(start + Vec3::Y * 3.0, 0.0);
    party.app.world_mut().entity_mut(ben).insert(high);
    // One wish now and then buys no time.
    for tick in 0..60 {
        if tick % 9 == 0 {
            guest.send(&wish(tick + 1, |moves| moves.forward = false));
        }
        party.frame();
    }
    assert_eq!(party.body_of(ben).feet, start);
}

// AGENTS.md rule 28: a server may say anything of the guest's body and count its
// ticks from anywhere.
#[test]
fn a_guest_goes_on_wherever_the_server_puts_them() {
    let mut party = Party::start();
    let mut says = vec![content(content_digest()), world_state(vec![])];
    for at in chunks_around(chunk_of_feet(Vec3::Y), DistanceSettings::of_view(9)) {
        let chunk = ChunkPlace::new(at).map(|chunk| Chunk {
            chunk,
            revision: 1,
            land: land(1),
        });
        says.extend(chunk.map(ServerMessage::Chunk));
    }
    let host = party.server_says(says);
    (0..20).for_each(|_| party.frame());
    assert_eq!(party.visit_state(), Some(State::Playing));

    let parts = (
        Point::new(Vec3::splat(2_147_483_648.0)),
        Finite::new(f32::MIN),
        Turn::new(FRAC_PI_2, FRAC_PI_2),
    );
    let (Some(feet), Some(vertical_speed), Some(turn)) = parts else {
        unreachable!("they are the last ones in range");
    };
    let body = BodyState {
        feet,
        vertical_speed,
        turn,
        ducking: true,
        running: true,
        flying: true,
        jumped: true,
        swimming: true,
        swimming_pose: true,
    };
    for last_input in [0, 7, u64::MAX] {
        let body = body.clone();
        host.send(&ServerMessage::OwnBody(OwnBody { last_input, body }));
        (0..2).for_each(|_| party.frame());
        assert_eq!(party.visit_state(), Some(State::Playing));
        assert!(party.own_body().feet.x > 1.0e9, "after {last_input}");
    }
}

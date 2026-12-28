//! Everyone sees the items that lie in the world.

use super::land::{content, flat_land, look, world_state};
use super::slots::{frames, give, sand};
use super::*;
use crate::controls::Action;
use crate::multiplayer::land::content_digest;
use crate::player::input::PlayerInput;
use crate::player::testing::OwnPlayer;
use crate::protocol::{
    Appear, Bearing, Change, EntityLook, Moved, Point, Positions, Stack, Vanish,
};

/// The stacks that lie in the world of `app`, and where.
fn lying(app: &App) -> Vec<(u32, Vec3)> {
    let items = app.world().resource::<MadeWorld>().items();
    let mut lying: Vec<_> = (items.iter())
        .map(|item| (item.stack.count, item.position))
        .collect();
    lying.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.x.total_cmp(&b.1.x)));
    lying
}

// Issue #1236: dropping and picking up work for a guest, and everyone sees the result.
#[test]
fn everyone_sees_what_a_guest_drops_and_what_is_left_of_it() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(5));
    frames(&mut party, 3);
    let mut input = PlayerInput::default();
    input.trigger(Action::Drop, 1);
    input.hold(Action::WholeStack);
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        // Away from the host, who would pick it up.
        body.feet += Vec3::new(6.0, 4.0, 0.0);
    }
    frames(&mut party, 2);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.frame();
    *party.visitor.own_mut::<PlayerInput>() = PlayerInput::default();
    party.frame();
    // They would pick it up again as they fall beside it.
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        body.feet.x += 4.0;
    }
    // The messages that tell where it falls are lost now and then.
    for tick in 0..40 {
        party.visitor.update();
        party.app.update();
        if tick % 3 == 0
            && let Some(Wire(Some(host), _)) = party.wires.last_mut()
        {
            while let Ok(lost) = host.outgoing.motion.try_recv() {
                host.unsent.sent(&lost);
            }
        }
        party.wires.iter_mut().for_each(Wire::carry);
    }
    let there = lying(&party.app);
    assert_eq!(there.iter().map(|it| it.0).collect::<Vec<_>>(), [5]);
    assert_eq!(lying(&party.visitor), there);

    // The host has room for a part of it.
    let full = ItemStack::new("wanderlands:item:dirt", STACK_LIMIT);
    let mut slots: [_; 9] = std::array::from_fn(|_| Some(full.clone()));
    slots[0] = Some(sand(STACK_LIMIT - 2));
    *party.app.own_mut::<Inventory>() =
        Inventory::from_slots(slots, std::array::from_fn(|_| Some(full.clone())), 0);
    let at = there[0].1;
    party.app.own_mut::<Body>().feet = at;
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        body.feet = at + Vec3::X * 4.0;
    }
    frames(&mut party, 4);
    assert_eq!(lying(&party.visitor), [(3, at)]);
    *party.app.own_mut::<Inventory>() = Inventory::default();
    frames(&mut party, 4);
    assert_eq!(lying(&party.visitor), []);
}

// PROTOCOL.md, Playing: not of what lies outside, and of no more than 1,024.
#[test]
fn a_guest_is_told_of_the_items_on_their_land_and_of_not_too_many() {
    let mut party = Party::start();
    party.visit("Anna");
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
    world.put_item(start + Vec3::X * 500.0, sand(2), true);
    world.put_item(start, sand(1), true);
    frames(&mut party, 3);
    assert_eq!(lying(&party.visitor), [(1, start)]);
    let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
    (0..1100).for_each(|_| world.put_item(start, sand(3), true));
    frames(&mut party, 40);
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_eq!(lying(&party.visitor), vec![(3, start); 1024]);
}

// AGENTS.md rules 28 and 35: a bad server must not crash a game.
#[test]
fn impossible_items_end_the_visit() {
    let (Some(position), Some(turn), Some(count)) = (
        Point::new(Vec3::splat(2_147_483_648.0)),
        Turn::new(0.0, 0.0),
        Within::new(64),
    ) else {
        unreachable!("they are in range");
    };
    let bearing = Bearing {
        hurt: true,
        dying: true,
        ducking: true,
        swimming: true,
        keeps_footing: true,
    };
    let stack = |kind| {
        EntityLook::LyingItem(Stack {
            kind: look(kind).kind,
            count,
            states: default(),
            wear: u32::MAX,
        })
    };
    let appear = |entity, look| {
        ServerMessage::Appear(Appear {
            entity: EntityId(entity),
            look,
            bearing: bearing.clone(),
            position,
            turn,
        })
    };
    let change = |look| {
        ServerMessage::Change(Change {
            entity: EntityId(1),
            look,
            bearing: bearing.clone(),
        })
    };
    let moved = Moved {
        entity: EntityId(1),
        position,
        turn,
    };
    let moved = ServerMessage::Positions(Positions {
        tick: u64::MAX,
        moved: List::new(vec![moved]).unwrap_or_default(),
    });
    let vanish = ServerMessage::Vanish(Vanish {
        entity: EntityId(1),
    });
    let many = |count| (0..count).map(|at| appear(at, stack(1))).collect();
    for (case, says, stays) in [
        (
            "an item",
            vec![appear(1, stack(1)), moved.clone(), vanish.clone()],
            true,
        ),
        ("nothing known", vec![change(stack(1)), moved, vanish], true),
        ("as many as there may be", many(1024), true),
        ("too many", many(1025), false),
        ("twice", vec![appear(1, stack(1)); 2], false),
        ("an unknown kind", vec![appear(1, stack(9))], false),
        (
            "one that turns into an arrow",
            vec![appear(1, stack(1)), change(EntityLook::Arrow)],
            false,
        ),
    ] {
        let mut party = Party::start();
        let mut start = vec![content(content_digest()), world_state(vec![])];
        start.extend(flat_land());
        let host = party.server_says(start);
        frames(&mut party, 20);
        assert_eq!(party.visit_state(), Some(State::Playing), "{case}");
        says.iter().for_each(|message| host.send(message));
        frames(&mut party, 30);
        assert_eq!(party.visit_state().is_some(), stays, "{case}");
    }
}

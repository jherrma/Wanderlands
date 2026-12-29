//! The messages against `PROTOCOL.md`, and against what a broken or hostile
//! other side may send.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]

use std::f32::consts::{FRAC_PI_2, TAU};
use std::fmt::Debug;

use bevy::math::{IVec2, IVec3, Vec2, Vec3};

use super::sample::{Dice, Sample};
use super::wire::Rule;
use super::*;
use crate::world::block_world::CHUNK_PLACES;

/// The document the messages must follow.
fn document() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/PROTOCOL.md");
    std::fs::read_to_string(path).expect("PROTOCOL.md is there")
}

/// The rows of the table of `document` under the heading `heading`, each split into its
/// cells, without the row of titles.
fn table<'a>(document: &'a str, heading: &str) -> Vec<Vec<&'a str>> {
    let section = document.split_once(&format!("\n{heading}\n"));
    let (_, section) = section.unwrap_or_else(|| panic!("no heading {heading:?}"));
    let rows = section.lines().skip_while(|line| !line.starts_with('|'));
    rows.take_while(|line| line.starts_with('|'))
        .skip(2)
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
        .collect()
}

/// The bytes of `message` as its channel carries them.
fn bytes_of<M: Wire>(message: &M) -> Vec<u8> {
    let bytes = match message.rule().channel {
        Channel::Motion => write_motion(message),
        Channel::Control | Channel::Bulk => frame(message),
    };
    bytes.expect("the message is within its limit")
}

/// The message in `bytes`, which came where and when `rule` allows it. `None`
/// if it is not whole yet.
fn read_as<M: Wire>(bytes: &[u8], rule: Rule) -> Result<Option<M>, BadMessage> {
    match rule.channel {
        Channel::Motion => read_motion(bytes, rule.states[0]),
        channel => Ok(
            read_frame(bytes, channel, rule.states[0])?.map(|(message, used)| {
                assert_eq!(used, bytes.len(), "{}: the whole frame is used", rule.name);
                message
            }),
        ),
    }
}

/// A frame of the message `number` with these fields.
fn frame_of(number: u16, fields: &[u8]) -> Vec<u8> {
    let length = fields.len() as u32 + 2;
    [&length.to_le_bytes()[..], &number.to_le_bytes(), fields].concat()
}

/// Reads `frame` as the only thing a client in play has sent.
fn from_client(frame: &[u8]) -> Result<Option<ClientMessage>, BadMessage> {
    Ok(read_frame(frame, Channel::Control, State::Playing)?.map(|(message, _)| message))
}

/// A number as postcard writes it: seven bits a byte, the lowest first.
fn varint(mut number: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    while number > 0x7f {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
    bytes
}

/// PROTOCOL.md, Every message: the number, the sender and the channel of each
/// message, and the states in which it may come.
#[test]
fn every_message_of_the_document_is_there_with_its_number_channel_and_states() {
    let state_name = |state: &State| match state {
        State::Connected => "connected",
        State::Hello => "hello",
        State::SignIn => "sign-in",
        State::Packs => "packs",
        State::Joining => "joining",
        State::Playing => "playing",
    };
    let row = |rule: &Rule, from: &str| {
        let channel = match rule.channel {
            Channel::Control => "control",
            Channel::Bulk => "bulk",
            Channel::Motion => "motion",
        };
        let states: Vec<_> = rule.states.iter().map(state_name).collect();
        vec![
            rule.number.to_string(),
            format!("`{}`", rule.name),
            from.to_owned(),
            channel.to_owned(),
            states.join(", "),
        ]
    };
    let mut coded: Vec<_> = (ClientMessage::RULES.iter().map(|rule| row(rule, "client")))
        .chain(ServerMessage::RULES.iter().map(|rule| row(rule, "server")))
        .collect();
    coded.sort_by_key(|row| row[0].parse::<u16>().ok());
    let written: Vec<_> = table(&document(), "### Every message")
        .into_iter()
        .map(|row| {
            row[..5]
                .iter()
                .map(|cell| (*cell).to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(coded, written);
}

/// PROTOCOL.md, Error codes.
#[test]
fn every_error_code_of_the_document_is_there() {
    fn codes_of(cell: &str) -> impl Iterator<Item = &str> {
        cell.split('`').skip(1).step_by(2)
    }
    let document = document();
    let (denials, errors): (Vec<_>, Vec<_>) = table(&document, "## 7. Error codes")
        .into_iter()
        .map(|row| row[0])
        .partition(|cell| cell.starts_with("For `Denied`"));
    let errors: Vec<_> = errors.into_iter().flat_map(codes_of).collect();
    let denials: Vec<_> = denials.into_iter().flat_map(codes_of).skip(1).collect();
    let coded: Vec<_> = ErrorCode::ALL.iter().map(|code| code.text()).collect();
    assert_eq!(coded, errors);
    let coded: Vec<_> = DenyCode::ALL.iter().map(|code| code.text()).collect();
    assert_eq!(coded, denials);
}

/// PROTOCOL.md, Format: the length of what follows and the type number in fixed
/// bytes, then the fields as postcard writes them. The bytes are worked out by
/// hand from there.
#[test]
fn a_message_is_its_length_its_number_and_its_fields() {
    let hello = ClientMessage::Hello(Hello {
        protocol: 300,
        game: Text::new("0.1.0").expect("it is short"),
    });
    let mut expected = vec![10, 0, 0, 0, 1, 0]; // ten bytes follow; type 1
    expected.extend([0xac, 0x02]); // 300, seven bits a byte
    expected.extend(b"\x050.1.0"); // five bytes of text
    assert_eq!(frame(&hello), Ok(expected));

    let gone = ServerMessage::ChunkGone(ChunkGone {
        chunk: ChunkPlace::new(IVec2::new(-1, 2)).expect("it is in the world"),
        revision: 7,
    });
    // -1 and 2 are written as 1 and 4: the sign is the lowest bit.
    assert_eq!(frame(&gone), Ok(vec![5, 0, 0, 0, 64, 0, 1, 4, 7]));
}

fn number<const LOW: u32, const HIGH: u32>(number: u32) -> Within<LOW, HIGH> {
    Within::new(number).expect("it is in the range")
}

/// PROTOCOL.md, Values: the number of each kind of slot and look, then what
/// belongs to it. The bytes are worked out by hand from there.
#[test]
fn a_slot_and_a_look_are_the_number_of_their_kind_and_what_belongs_to_it() {
    let slot = |slot: SlotPlace| postcard::to_allocvec(&slot);
    let look = |look: EntityLook| postcard::to_allocvec(&look);
    let block = || Look {
        kind: Kind(5),
        states: States::default(),
    };
    let stack = Stack {
        kind: Kind(5),
        count: number(64),
        states: States::default(),
        wear: 3,
    };
    let player = |holds| EntityLook::Player {
        username: Text::new("mira").expect("it is short"),
        holds,
    };

    assert_eq!(slot(SlotPlace::Hotbar(number(8))), Ok(vec![0, 8]));
    assert_eq!(slot(SlotPlace::Backpack(number(26))), Ok(vec![1, 26]));
    assert_eq!(slot(SlotPlace::Crafting(number(8))), Ok(vec![2, 8]));
    assert_eq!(slot(SlotPlace::CraftingOutput), Ok(vec![3]));
    assert_eq!(slot(SlotPlace::FurnaceInput), Ok(vec![4]));
    assert_eq!(slot(SlotPlace::FurnaceFuel), Ok(vec![5]));
    assert_eq!(slot(SlotPlace::FurnaceOutput), Ok(vec![6]));
    assert_eq!(slot(SlotPlace::Chest(number(53))), Ok(vec![7, 53]));
    assert_eq!(slot(SlotPlace::Pointer), Ok(vec![8]));
    assert_eq!(slot(SlotPlace::ItemList(block())), Ok(vec![9, 5, 0]));

    assert_eq!(look(player(None)), Ok(b"\x00\x04mira\x00".to_vec()));
    let holding = b"\x00\x04mira\x01\x05\x00".to_vec();
    assert_eq!(look(player(Some(block()))), Ok(holding));
    let creature = EntityLook::Creature {
        kind: Kind(300),
        young: true,
        fading: false,
        attacking: true,
        upright: false,
        flying: false,
        at_ease: true,
    };
    assert_eq!(look(creature), Ok(vec![1, 0xac, 0x02, 1, 0, 1, 0, 0, 1]));
    assert_eq!(look(EntityLook::LyingItem(stack)), Ok(vec![2, 5, 64, 0, 3]));
    assert_eq!(look(EntityLook::Arrow), Ok(vec![3]));
    assert_eq!(look(EntityLook::FallingBlock(block())), Ok(vec![4, 5, 0]));
}

fn assert_round_trips<M: Wire + PartialEq + Debug>(message: &M) {
    let read = read_as::<M>(&bytes_of(message), message.rule());
    assert_eq!(read.as_ref().map(Option::as_ref), Ok(Some(message)));
}

/// PROTOCOL.md, Format, for made-up messages of every type.
#[test]
fn every_message_reads_back_as_it_was_written() {
    let mut dice = Dice::new(1);
    for _ in 0..100 {
        ClientMessage::samples(&mut dice)
            .iter()
            .for_each(assert_round_trips);
        ServerMessage::samples(&mut dice)
            .iter()
            .for_each(assert_round_trips);
    }
}

/// Reads `message` cut short, with a byte too many and with single bits
/// changed.
fn assert_damage_is_refused<M: Wire + Debug>(message: &M, dice: &mut Dice) {
    let rule = message.rule();
    let whole = bytes_of(message);
    let start = if rule.channel == Channel::Motion {
        0
    } else {
        4
    };
    // The frame says it is this long, so its length is not what is wrong.
    let with_length = |mut bytes: Vec<u8>| {
        if start > 0 {
            let length = bytes.len() as u32 - 4;
            bytes[..4].copy_from_slice(&length.to_le_bytes());
        }
        bytes
    };
    for end in start..whole.len() {
        let cut = with_length(whole[..end].to_vec());
        let read = read_as::<M>(&cut, rule);
        assert_eq!(
            read.err(),
            Some(BadMessage::Damaged),
            "{} cut at {end}",
            rule.name
        );
        if start > 0 {
            let waits = read_as::<M>(&whole[..end], rule);
            assert!(matches!(waits, Ok(None)), "{}: more is to come", rule.name);
        }
    }
    let longer = with_length([&whole[..], &[0]].concat());
    let read = read_as::<M>(&longer, rule);
    assert_eq!(
        read.err(),
        Some(BadMessage::Damaged),
        "{} with a byte left over",
        rule.name
    );
    for _ in 0..20 {
        let mut changed = whole.clone();
        let at = dice.below(whole.len() as u64) as usize;
        changed[at] ^= 1 << dice.below(8);
        // It may still be a message, but nothing breaks.
        let _ = read_as::<M>(&with_length(changed), rule);
    }
}

#[test]
fn a_cut_a_lengthened_or_a_changed_message_does_no_harm() {
    let mut dice = Dice::new(2);
    for _ in 0..5 {
        for message in ClientMessage::samples(&mut dice) {
            assert_damage_is_refused(&message, &mut dice);
        }
        for message in ServerMessage::samples(&mut dice) {
            assert_damage_is_refused(&message, &mut dice);
        }
    }
}

#[test]
fn bytes_that_are_no_message_do_no_harm() {
    let mut dice = Dice::new(3);
    for _ in 0..200 {
        let fields: Vec<u8> = (0..dice.below(200))
            .map(|_| u8::sample(&mut dice))
            .collect();
        for rule in ClientMessage::RULES {
            let _ = ClientMessage::read_fields(rule.number, &fields);
        }
        for rule in ServerMessage::RULES {
            let _ = ServerMessage::read_fields(rule.number, &fields);
        }
        let _ = PackedLand::of(fields).unpack();
    }
}

/// PROTOCOL.md, Limits: 4 KiB from a client, 1 MiB from the server. Only the
/// first bytes are there, so nothing was kept for the rest.
#[test]
fn a_message_over_its_limit_is_refused_from_its_first_bytes() {
    let start = |length: usize, number: u16| {
        [&(length as u32).to_le_bytes()[..], &number.to_le_bytes()].concat()
    };
    let chat = |length| from_client(&start(length, 46));
    assert_eq!(
        chat(4096),
        Ok(None),
        "as long as allowed: the rest may come"
    );
    let refused = |number, length| BadMessage::TooLarge { number, length };
    assert_eq!(chat(4097), Err(refused(46, 4097)));
    assert_eq!(chat(u32::MAX as usize), Err(refused(46, u32::MAX as usize)));

    let chunk = |length| {
        read_frame::<ServerMessage>(&start(length, 11), Channel::Bulk, State::Playing)
            .map(|read| read.is_some())
    };
    assert_eq!(chunk(1024 * 1024), Ok(false));
    assert_eq!(chunk(1024 * 1024 + 1), Err(refused(11, 1024 * 1024 + 1)));

    let datagram = [&70u16.to_le_bytes()[..], &[0; 1099]].concat();
    let motion = read_motion::<ServerMessage>(&datagram, State::Playing);
    assert_eq!(
        motion,
        Err(refused(70, 1101)),
        "more than one datagram takes"
    );
}

#[test]
fn a_message_over_its_limit_is_not_sent() {
    let command = ClientMessage::Command(Command {
        sequence: 1,
        name: Text::default(),
        arguments: List::new(vec![Text::new(&"語".repeat(256)).expect("it fits"); 16])
            .expect("it fits"),
    });
    assert_eq!(frame(&command), Err(TooLarge("Command")));
}

/// PROTOCOL.md, Limits: what may be in one list of positions fits into one
/// datagram, however large its numbers are.
#[test]
fn the_longest_list_of_positions_fits_into_a_datagram() {
    let moved = Moved {
        entity: EntityId(u64::MAX),
        position: Point::new(Vec3::ZERO).expect("it is in the world"),
        turn: Turn::new(0.0, 0.0).expect("it is in range"),
    };
    let longest = (0..).map_while(|length| List::new(vec![moved.clone(); length]));
    let positions = ServerMessage::Positions(Positions {
        tick: u64::MAX,
        moved: longest.last().expect("a list can be empty"),
    });
    let written = write_motion(&positions).map(|bytes| bytes.len() <= 1100);
    assert_eq!(written, Ok(true));
}

/// PROTOCOL.md, States: a message is taken only in its states and on its
/// channel. A motion message can overtake the start of its state, so an early
/// one is dropped instead.
#[test]
fn a_message_out_of_place_is_refused() {
    fn check<M: Wire + PartialEq + Debug>(message: &M) {
        let rule = message.rule();
        let bytes = bytes_of(message);
        let out_of_place = Some(BadMessage::OutOfPlace(rule.number));
        for state in State::ALL {
            let allowed = rule.states.contains(&state);
            if rule.channel == Channel::Motion {
                let read = read_motion::<M>(&bytes, state);
                assert_eq!(
                    read.map(|read| read.is_some()),
                    Ok(allowed),
                    "{}",
                    rule.name
                );
                let framed = frame_of(rule.number, &bytes[2..]);
                let read = read_frame::<M>(&framed, Channel::Control, state);
                assert_eq!(read.err(), out_of_place, "{} as a frame", rule.name);
                continue;
            }
            let read = read_frame::<M>(&bytes, rule.channel, state);
            let expected = if allowed { None } else { out_of_place };
            assert_eq!(read.err(), expected, "{} in {state:?}", rule.name);
            let read = read_motion::<M>(&bytes[4..], state);
            assert_eq!(read.err(), out_of_place, "{} as a datagram", rule.name);
        }
    }
    let mut dice = Dice::new(4);
    ClientMessage::samples(&mut dice).iter().for_each(check);
    ServerMessage::samples(&mut dice).iter().for_each(check);
}

#[test]
fn a_message_of_the_other_side_or_of_no_side_is_unknown() {
    for number in [0, 2, 52, 81, u16::MAX] {
        let read = from_client(&frame_of(number, &[]));
        assert_eq!(read, Err(BadMessage::Unknown(number)));
    }
}

#[test]
fn a_frame_too_short_for_a_number_is_damaged() {
    for length in [0u8, 1] {
        let read = from_client(&[length, 0, 0, 0, 46, 0]);
        assert_eq!(read, Err(BadMessage::Damaged));
    }
}

/// PROTOCOL.md, Format: every text and list has its own limit.
#[test]
fn a_text_or_a_list_over_its_own_limit_is_refused() {
    let chat = |letters: usize| {
        let text = "ß".repeat(letters);
        let length = varint(text.len() as u64);
        from_client(&frame_of(
            46,
            &[&[1], &length[..], text.as_bytes()].concat(),
        ))
    };
    assert!(matches!(chat(256), Ok(Some(_))), "256 letters of two bytes");
    assert_eq!(chat(257), Err(BadMessage::Damaged));

    // A command without a name whose arguments are all empty.
    let command = |count: u64, there: usize| {
        let fields = [&[1, 0], &varint(count)[..], &vec![0; there]].concat();
        from_client(&frame_of(47, &fields))
    };
    assert!(matches!(command(16, 16), Ok(Some(_))));
    assert_eq!(command(17, 17), Err(BadMessage::Damaged));
    let most = command(u64::MAX, 16);
    assert_eq!(most, Err(BadMessage::Damaged), "far more than there are");
}

/// PROTOCOL.md, Playing: no control characters.
#[test]
fn a_chat_with_a_control_character_is_refused() {
    let chat = |text: &str| {
        let fields = [&[1, text.len() as u8], text.as_bytes()].concat();
        from_client(&frame_of(46, &fields)).map(|read| read.is_some())
    };
    assert_eq!(chat("Grüße, 語 🐈!"), Ok(true));
    for bad in ["a\nb", "a\0b", "\x1b[31m", "\x7f", "a\u{85}b"] {
        assert_eq!(chat(bad), Err(BadMessage::Damaged), "{bad:?}");
    }
}

/// game-mechanics/WAYPOINTS.md, Number of waypoints: at most 100.
#[test]
fn more_waypoints_than_a_player_can_have_are_refused() {
    // Waypoint 1 without a name, at the middle of the world.
    let waypoint = [&[1, 0][..], &[0; 13]].concat();
    let waypoints = |count: u8| {
        let fields = [&[count], &waypoint.repeat(count.into())[..]].concat();
        read_frame::<ServerMessage>(&frame_of(84, &fields), Channel::Control, State::Playing)
            .map(|read| read.is_some())
    };
    assert_eq!(waypoints(100), Ok(true));
    assert_eq!(waypoints(101), Err(BadMessage::Damaged));
}

/// game-mechanics/BLOCKS.md, Ids: at most 256 characters.
#[test]
fn an_id_too_long_or_against_the_id_rules_is_refused() {
    let added = |id: &str| {
        let fields = [&[1], &varint(id.len() as u64)[..], id.as_bytes()].concat();
        read_frame::<ServerMessage>(&frame_of(80, &fields), Channel::Control, State::Playing)
            .map(|read| read.is_some())
    };
    let id_of = |length: usize| format!("{:a<length$}", "wanderlands:block:");
    assert_eq!(added(&id_of(256)), Ok(true));
    assert_eq!(added(&id_of(257)), Err(BadMessage::Damaged));
    assert_eq!(
        added("wanderlands:block"),
        Err(BadMessage::Damaged),
        "no descriptor"
    );
}

/// PROTOCOL.md, Format: numbers are finite and in range, indices too.
#[test]
fn a_number_out_of_range_is_refused() {
    let select = |slot: u8| from_client(&frame_of(37, &[1, slot]));
    assert!(
        matches!(select(8), Ok(Some(_))),
        "the last slot of the hotbar"
    );
    assert_eq!(select(9), Err(BadMessage::Damaged));

    // Level 256 is written as 512.
    let break_at = |level: &[u8]| from_client(&frame_of(33, &[&[1, 0], level, &[0, 0]].concat()));
    assert!(matches!(break_at(&varint(510)), Ok(Some(_))), "level 255");
    assert_eq!(
        break_at(&varint(512)),
        Err(BadMessage::Damaged),
        "level 256"
    );
    assert_eq!(break_at(&varint(1)), Err(BadMessage::Damaged), "level -1");

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let place = [&[1, b'a'][..], &bad.to_le_bytes(), &[0; 8]].concat();
        let sound =
            read_frame::<ServerMessage>(&frame_of(76, &place), Channel::Control, State::Playing);
        assert_eq!(sound, Err(BadMessage::Damaged), "a sound at {bad}");
        assert_eq!(Turn::new(bad, 0.0), None, "a turn by {bad}");
        assert_eq!(Turn::new(0.0, bad), None, "a tilt by {bad}");
        assert_eq!(Stick::new(Vec2::new(0.0, bad)), None, "a stick at {bad}");
        assert_eq!(Finite::new(bad), None, "a speed of {bad}");
        assert_eq!(HealthPoints::new(bad), None, "a health of {bad}");
    }
    assert_eq!(Point::new(Vec3::splat(3e9)), None, "beyond every block");
    assert_eq!(BlockPlace::new(IVec3::new(0, 256, 0)), None);
    assert_eq!(ChunkPlace::new(IVec2::new(i32::MAX, 0)), None);
}

/// PROTOCOL.md, Values and Every message: the ranges of finite numbers.
#[test]
fn a_finite_number_just_out_of_its_range_is_refused() {
    fn reads<'a, T: serde::Deserialize<'a>>(bytes: &'a [u8]) -> bool {
        postcard::from_bytes::<T>(bytes).is_ok()
    }
    let two = |a: f32, b: f32| [a.to_le_bytes(), b.to_le_bytes()].concat();
    let turn = |yaw, pitch| reads::<Turn>(&two(yaw, pitch));
    assert!(turn(TAU, FRAC_PI_2) && turn(-TAU, -FRAC_PI_2));
    assert!(!turn(6.29, 0.0) && !turn(-6.29, 0.0), "beyond a full turn");
    assert!(
        !turn(0.0, 1.58) && !turn(0.0, -1.58),
        "beyond straight up or down"
    );
    let stick = |x, y| reads::<Stick>(&two(x, y));
    assert!(stick(1.0, -1.0));
    assert!(!stick(1.01, 0.0) && !stick(-1.01, 0.0) && !stick(0.0, 1.01) && !stick(0.0, -1.01));
    let health = |points: f32| reads::<HealthPoints>(&points.to_le_bytes());
    assert!(health(0.0) && !health(-0.5));

    let stack = |count: u8| reads::<Stack>(&[5, count, 0, 0]);
    assert!(
        stack(1) && !stack(0) && stack(64) && !stack(65),
        "items in a stack"
    );
    let port = |port: u64| reads::<SignInStart>(&[&[0; 33][..], &varint(port)].concat());
    assert!(
        port(1) && !port(0) && port(65_535) && !port(65_536),
        "ports"
    );
    let ticks = |ticks: u64| reads::<Admitted>(&[&[1, 0, 25][..], &varint(ticks)].concat());
    assert!(
        ticks(1) && !ticks(0) && ticks(1000) && !ticks(1001),
        "ticks a second"
    );
}

/// PROTOCOL.md, Error codes: each code has its own details.
#[test]
fn details_of_another_error_code_are_refused() {
    let refused = |fields: &[u8]| {
        read_frame::<ServerMessage>(&frame_of(5, fields), Channel::Control, State::Hello)
            .map(|read| read.is_some())
    };
    assert_eq!(refused(b"\x04full\x00"), Ok(true), "no details");
    assert_eq!(refused(b"\x04full\x03\x02no"), Ok(true), "a reason");
    assert_eq!(
        refused(b"\x04full\x04\x02no"),
        Err(BadMessage::Damaged),
        "a pack"
    );
    assert_eq!(
        refused(b"\x07version\x00"),
        Err(BadMessage::Damaged),
        "no versions"
    );
    assert_eq!(
        refused(b"\x04fuII\x00"),
        Err(BadMessage::Damaged),
        "no such code"
    );
}

#[test]
fn a_state_given_twice_is_refused() {
    let look = |second: &str| {
        let state = |name: &str| [&[name.len() as u8], name.as_bytes(), b"\x011"].concat();
        let states = [&[2], &state("age")[..], &state(second)].concat();
        postcard::from_bytes::<Look>(&[&[5], &states[..]].concat()).is_ok()
    };
    assert!(look("lit"));
    assert!(!look("age"));
}

#[test]
fn land_unpacks_as_it_was_packed() {
    let mut dice = Dice::new(5);
    for _ in 0..3 {
        let land = Land::sample(&mut dice);
        let packed = land.pack().expect("it is not too large");
        assert_eq!(packed.unpack(), Ok(land));
    }
}

/// PROTOCOL.md, Land: what is not one whole chunk is refused, and unpacking
/// stops at 1 MiB.
#[test]
fn land_that_is_no_whole_chunk_is_refused() {
    let pack = |bytes: &[u8]| {
        PackedLand::of(zstd::bulk::compress(bytes, 0).expect("it can be compressed"))
    };
    // One block, block 5 without states, at each of `count` places.
    let land = |count: usize, at: u8, fluids: &[u8]| {
        let places = vec![at; count];
        pack(&[&[1, 5, 0], &varint(count as u64)[..], &places, fluids].concat()).unpack()
    };
    assert!(land(CHUNK_PLACES, 0, &[0]).is_ok());
    assert!(
        land(CHUNK_PLACES, 0, &[2, 3, 8, 4, 8]).is_ok(),
        "two fluids"
    );
    let bad = Err(BadMessage::Damaged);
    assert_eq!(land(CHUNK_PLACES - 1, 0, &[0]), bad, "a place is missing");
    assert_eq!(
        land(CHUNK_PLACES, 1, &[0]),
        bad,
        "a block that is not there"
    );
    assert_eq!(
        land(CHUNK_PLACES, 0, &[2, 4, 8, 4, 8]),
        bad,
        "a fluid twice"
    );
    assert_eq!(land(CHUNK_PLACES, 0, &[1, 3, 9]), bad, "a level too high");
    assert_eq!(land(CHUNK_PLACES, 0, &[0, 0]), bad, "a byte left over");

    // Right in every other way: 65,536 blocks to choose from, all with a state
    // whose value has `letters` letters.
    let with_long_states = |letters: usize| {
        let look = [&[5, 1, 1, b'a', letters as u8][..], &vec![b'b'; letters]].concat();
        let count = varint(CHUNK_PLACES as u64);
        pack(
            &[
                &count[..],
                &look.repeat(CHUNK_PLACES),
                &count,
                &[0; CHUNK_PLACES],
                &[0],
            ]
            .concat(),
        )
    };
    assert!(with_long_states(1).unpack().is_ok(), "less than 1 MiB");
    assert_eq!(with_long_states(60).unpack(), bad, "4 MiB");
}

/// AGENTS.md, rule 33: secrets are not logged.
#[test]
fn a_password_is_not_shown_when_a_message_is_logged() {
    let enter = Enter {
        username: Text::new("mira").expect("it is short"),
        password: Text::new("open sesame").map(Secret),
        view_distance: 25,
    };
    let shown = format!("{enter:?}");
    assert!(
        shown.contains("mira") && !shown.contains("sesame"),
        "{shown}"
    );
}

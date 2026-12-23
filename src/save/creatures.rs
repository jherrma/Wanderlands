//! The creatures of a save (`specification/MOBS.md`, Rules;
//! `specification/WORLD.md`, Saves): every creature of the world, near the
//! player or not, and the chunks that already had the creatures that come
//! with new land.
//!
//! They are one entry of the save, after the chunks. A save made before
//! creatures were saved has none, and an older game passes over it. Unpacked,
//! the entry is lines of text, each one record on its own:
//!
//! ```text
//! CRC-32 of the JSON bytes (8 hex digits), a space, the JSON of a [`Record`]
//! ```
//!
//! So a damaged line costs only what it holds. State that creatures get later
//! joins [`CreatureJson`] as a field that older saves do not have.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use crate::combat::burning::Burning;
use crate::ids::is_valid_id;

use super::compress::checksum;

/// How many chunks one line lists.
const CHUNKS_IN_A_LINE: usize = 256;
/// No creature stands this far from the middle of the world, in blocks: the
/// places around it would leave the range of block coordinates.
const TOO_FAR: f32 = (1 << 30) as f32;

/// One creature as a save keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCreature {
    /// The full id of its kind, which the game need not know.
    pub kind: String,
    pub young: bool,
    /// The centre of the bottom of its body.
    pub feet: Vec3,
    /// Which way it faces, in radians.
    pub yaw: f32,
    /// Its health, in points; always above zero.
    pub health: f32,
    /// Where it appeared or was born (x and z).
    pub home: Vec2,
    /// How long it still burns.
    pub burning: Burning,
}

/// The creatures of a save. As a resource, those of the open world that have
/// not come into it: all of them until play starts, then those of kinds the
/// game does not know, which the next save keeps as they are.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SavedCreatures {
    pub creatures: Vec<SavedCreature>,
    /// The chunks that had their chance of creatures when their land was made.
    pub settled: Vec<IVec2>,
}

impl SavedCreatures {
    pub fn is_empty(&self) -> bool {
        self.creatures.is_empty() && self.settled.is_empty()
    }
}

/// One line of the entry.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Record {
    Creature(CreatureJson),
    Settled(Vec<[i32; 2]>),
}

/// The JSON form of a [`SavedCreature`]. The numbers are written as `f64`,
/// which holds every `f32` exactly, so they read back to the bit.
#[derive(Serialize, Deserialize)]
struct CreatureJson {
    kind: String,
    young: bool,
    feet: [f64; 3],
    yaw: f64,
    health: f64,
    /// A save made before creatures wandered has none.
    #[serde(default)]
    home: Option<[f64; 2]>,
    /// Ticks until its burning ends. Missing in a save made before creatures
    /// kept it, whose creatures do not burn.
    #[serde(default)]
    burning: u32,
}

impl CreatureJson {
    fn of(creature: &SavedCreature) -> Self {
        Self {
            kind: creature.kind.clone(),
            young: creature.young,
            feet: creature.feet.to_array().map(f64::from),
            yaw: f64::from(creature.yaw),
            health: f64::from(creature.health),
            home: Some(creature.home.to_array().map(f64::from)),
            burning: creature.burning.left,
        }
    }

    /// The creature, if its kind is an id, it stands somewhere in the world,
    /// faces somewhere and is alive. It burns no longer than play can make it
    /// ([`Burning::within_limits`]); a burning that is negative, not whole or
    /// too large for a `u32` is an error already when the line is read, and
    /// the creature is left out. One with no usable home has it where it
    /// stands.
    fn creature(self) -> Option<SavedCreature> {
        // `as` turns a value beyond the range of f32 into infinity, which is
        // refused below.
        let feet = Vec3::from_array(self.feet.map(|part| part as f32));
        let (yaw, health) = (self.yaw as f32, self.health as f32);
        let valid = is_valid_id(&self.kind)
            && feet.is_finite()
            && feet.abs().max_element() < TOO_FAR
            && yaw.is_finite()
            && health.is_finite()
            && health > 0.0;
        let home = (self.home)
            .map(|home| Vec2::from_array(home.map(|part| part as f32)))
            .filter(|home| home.is_finite() && home.abs().max_element() < TOO_FAR)
            .unwrap_or(feet.xz());
        valid.then_some(SavedCreature {
            kind: self.kind,
            young: self.young,
            feet,
            yaw,
            health,
            home,
            burning: Burning { left: self.burning }.within_limits(),
        })
    }
}

/// The bytes of the entry, before compression.
pub(super) fn encode(saved: &SavedCreatures) -> Vec<u8> {
    let creatures = saved
        .creatures
        .iter()
        .map(|creature| Record::Creature(CreatureJson::of(creature)));
    let settled = saved
        .settled
        .chunks(CHUNKS_IN_A_LINE)
        .map(|chunks| Record::Settled(chunks.iter().map(|chunk| chunk.to_array()).collect()));
    let mut out = Vec::new();
    for record in creatures.chain(settled) {
        // Plain structs of numbers, strings and lists always serialise.
        push_line(&mut out, &serde_json::to_vec(&record).unwrap_or_default());
    }
    out
}

fn push_line(out: &mut Vec<u8>, json: &[u8]) {
    out.extend_from_slice(format!("{:08x} ", checksum(json)).as_bytes());
    out.extend_from_slice(json);
    out.push(b'\n');
}

/// Reads the entry's bytes: every record that is whole and valid, and whether
/// that is all of them.
pub(super) fn decode(bytes: &[u8]) -> (SavedCreatures, bool) {
    let mut saved = SavedCreatures::default();
    let mut whole = true;
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        whole &= read_line(line, &mut saved).is_some();
    }
    (saved, whole)
}

/// Adds the record of `line` to `saved`; `None` when it is damaged.
fn read_line(line: &[u8], saved: &mut SavedCreatures) -> Option<()> {
    let (sum, json) = line.strip_suffix(b"\n")?.split_at_checked(9)?;
    let sum = std::str::from_utf8(sum).ok()?.strip_suffix(' ')?;
    if u32::from_str_radix(sum, 16).ok()? != checksum(json) {
        return None;
    }
    match serde_json::from_slice(json).ok()? {
        Record::Creature(creature) => saved.creatures.push(creature.creature()?),
        Record::Settled(chunks) => saved.settled.extend(chunks.into_iter().map(IVec2::from)),
    }
    Some(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Two creatures, one of a kind the game does not know, and some land.
    pub(crate) fn some_creatures() -> SavedCreatures {
        // 0.1 and 1.3 are not exact in binary.
        let cow = SavedCreature {
            kind: "wanderlands:creature:cow".to_owned(),
            young: true,
            feet: Vec3::new(-41.1, 65.0, 200.3),
            yaw: 1.3,
            health: 7.1,
            home: Vec2::new(-30.7, 190.1),
            burning: Burning { left: 140 },
        };
        let unknown = SavedCreature {
            kind: "faraway:creature:moth".to_owned(),
            young: false,
            ..cow.clone()
        };
        SavedCreatures {
            creatures: vec![cow, unknown],
            settled: (-200..200).map(|x| IVec2::new(x, -x)).collect(),
        }
    }

    #[test]
    fn a_damaged_or_cut_off_entry_loses_only_the_damaged_lines() {
        // specification/WORLD.md, Saves: a damaged save is never a crash, and
        // what can be recovered is kept.
        let saved = some_creatures();
        let bytes = encode(&saved);
        assert_eq!(decode(&bytes), (saved.clone(), true));
        for at in (0..bytes.len()).step_by(13) {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x5a;
            let (read, whole) = decode(&damaged);
            assert!(!whole, "the damage at byte {at} is noticed");
            let known = |creature| saved.creatures.contains(creature);
            assert!(read.creatures.iter().all(known), "none is made up");
            assert!(!read.is_empty(), "the other lines are kept");
            if !bytes[..at].ends_with(b"\n") {
                let (cut, whole) = decode(&bytes[..at]);
                assert!(!whole || at == 0, "the cut at byte {at} is noticed");
                assert!(cut.creatures.iter().all(known));
            }
        }
    }

    #[test]
    fn a_creature_with_no_usable_home_has_it_where_it_stands() {
        // Saves made before creatures had one: specification/WORLD.md, Saves.
        for home in ["", r#","home":null"#, r#","home":[1e300,0]"#] {
            let json = format!(
                r#"{{"creature":{{"kind":"wanderlands:creature:cow","young":false,"feet":[1,65,2],"yaw":0,"health":3{home}}}}}"#
            );
            let mut bytes = Vec::new();
            push_line(&mut bytes, json.as_bytes());
            let homes: Vec<Vec2> = (decode(&bytes).0.creatures.iter())
                .map(|creature| creature.home)
                .collect();
            assert_eq!(homes, [Vec2::new(1.0, 2.0)], "{home}");
        }
    }

    #[test]
    fn a_creature_with_impossible_values_is_left_out_and_the_others_stay() {
        // AGENTS.md rule 28: the lines are whole, their values are not.
        let good = r#"{"creature":{"kind":"wanderlands:creature:cow","young":false,"feet":[1,65,1],"yaw":0,"health":3}}"#;
        for (from, to) in [
            ("wanderlands:creature:cow", "no id"),
            ("[1,65,1]", "[1e300,65,1]"),
            ("[1,65,1]", "[1,65,-3e9]"),
            ("[1,65,1]", "[1,65]"),
            (r#""yaw":0"#, r#""yaw":-1e300"#),
            (r#""health":3"#, r#""health":0"#),
            (r#""health":3"#, r#""health":-2"#),
            (r#""health":3"#, r#""health":1e300"#),
            (r#""health":3"#, r#""health":null"#),
            ("creature\":{", "something_else\":{"),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good, "{to} is in it");
            let mut bytes = Vec::new();
            push_line(&mut bytes, bad.as_bytes());
            push_line(&mut bytes, good.as_bytes());
            let (read, whole) = decode(&bytes);
            assert_eq!((read.creatures.len(), whole), (1, false), "{to}");
        }
    }

    #[test]
    fn a_creature_with_missing_or_damaged_burning_is_kept() {
        // One of a save made before creatures kept their burning does not
        // burn, and one whose burning is damaged burns no longer than lava
        // makes it (game-mechanics/FLUIDS.md, Lava: 300 ticks).
        let saved = |burning: &str| {
            format!(
                r#"{{"creature":{{"kind":"wanderlands:creature:cow","young":false,"feet":[1,65,1],"yaw":0,"health":3{burning}}}}}"#
            )
        };
        for (burning, left) in [("", 0), (r#","burning":4294967295"#, 300)] {
            let mut bytes = Vec::new();
            push_line(&mut bytes, saved(burning).as_bytes());
            let (read, whole) = decode(&bytes);
            let read: Vec<u32> = read.creatures.iter().map(|c| c.burning.left).collect();
            assert_eq!((read, whole), (vec![left], true), "{burning:?}");
        }
    }
}

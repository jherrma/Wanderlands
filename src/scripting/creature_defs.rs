//! What a script says about a creature kind and about how creatures appear and vanish, and how it
//! is read (`super::content`). The fields are explained where the base game's script uses them, in
//! `data/scripts/core/creatures.lua`.

use mlua::{Table, Value};

use super::content::{
    bad, number_of, optional_bool, required_string, texture_name, valid_id, valid_id_of,
    whole_number,
};
use super::defs::{optional_count, optional_table};
use crate::creatures::arrows::Flight;
use crate::creatures::gait::{Blow, Gait, Motion, Pull, Turn};
use crate::creatures::idle::Habit;
use crate::creatures::kinds::{
    Blaster, Calls, CreatureKind, Damages, Defender, Drop, Flier, Form, Hit, Hunter, Nature,
    Shooter, Strike,
};
use crate::creatures::spawning::Spawning;
use crate::creatures::strikes::LANDS_AFTER;
use crate::ids::IdKind;
use crate::light::BRIGHTEST;
use crate::tick::TICKS_PER_SECOND;
use crate::worldgen::Biome;

/// The longest time a script may give, in ticks: a day in the world of a player.
const MOST_TICKS: u32 = 24 * 60 * 60 * TICKS_PER_SECOND as u32;
/// The most entries of a list, such as the parts that move.
const MOST_ENTRIES: usize = 64;
/// The fastest a creature or an arrow moves, in blocks per second.
const MOST_SPEED: f32 = 100.0;
/// The farthest a distance reaches, in blocks.
const MOST_DISTANCE: f32 = 256.0;
/// The most health points.
const MOST_POINTS: f32 = 1000.0;
/// Every creature is narrower than a block, which finding its way counts on
/// (`crate::creatures::steps`).
const WIDTHS: (f32, f32) = (0.05, 0.98);
const SIZES: (f32, f32) = (0.05, 16.0);
/// How far a part of a model turns, in radians.
const TURNS: (f32, f32) = (-10.0, 10.0);

fn real_of(value: Value, what: &str, (least, most): (f32, f32)) -> mlua::Result<f32> {
    let number = number_of(value, what)? as f32;
    if (least..=most).contains(&number) {
        Ok(number)
    } else {
        Err(bad(format!("{what} must be from {least} to {most}")))
    }
}

/// The number `key` of `table`.
fn real(table: &Table, key: &str, range: (f32, f32)) -> mlua::Result<f32> {
    real_of(table.get::<Value>(key)?, key, range)
}

/// The number `key` of `table`, if it is there.
fn optional_real(table: &Table, key: &str, range: (f32, f32)) -> mlua::Result<Option<f32>> {
    match table.get::<Value>(key)? {
        Value::Nil => Ok(None),
        value => real_of(value, key, range).map(Some),
    }
}

/// The whole number `key` of `table` from 1 to `most`.
fn count(table: &Table, key: &str, most: u32) -> mlua::Result<u32> {
    optional_count(table, key, most)?.ok_or_else(|| bad(format!("{key} is missing")))
}

/// The table `key` of `table`, read with `read`, if it is there.
fn part<T>(
    table: &Table,
    key: &str,
    read: impl FnOnce(&Table) -> mlua::Result<T>,
) -> mlua::Result<Option<T>> {
    optional_table(table, key, "a table")?
        .map(|table| read(&table))
        .transpose()
}

/// The list of tables `key` of `table`, each read with `read`; empty where it is left out. It is
/// kept for as long as the program runs, as the kind is.
fn list<T>(
    table: &Table,
    key: &str,
    read: impl Fn(&Table) -> mlua::Result<T>,
) -> mlua::Result<&'static [T]> {
    let mut entries = Vec::new();
    if let Some(list) = optional_table(table, key, "a list")? {
        for entry in list.sequence_values::<Table>() {
            if entries.len() >= MOST_ENTRIES {
                return Err(bad(format!("{key} has more than {MOST_ENTRIES} entries")));
            }
            entries.push(read(&entry?)?);
        }
    }
    Ok(Vec::leak(entries))
}

/// A range of whole numbers `{ least, most }`, from 1 on.
fn counts(table: &Table, key: &str, most: u32) -> mlua::Result<Option<(u32, u32)>> {
    range_in(table, key, (1, most))
}

/// A range of whole numbers `{ least, most }`, both within `bounds`.
pub(super) fn range_in(
    table: &Table,
    key: &str,
    (least, most): (u32, u32),
) -> mlua::Result<Option<(u32, u32)>> {
    part(table, key, |range| {
        let at = |index: i32| {
            let number = number_of(range.get::<Value>(index)?, key)?;
            if number.fract() == 0.0 && (f64::from(least)..=f64::from(most)).contains(&number) {
                Ok(number as u32)
            } else {
                Err(bad(format!(
                    "{key} must be whole numbers from {least} to {most}"
                )))
            }
        };
        let (low, high) = (at(1)?, at(2)?);
        if low > high {
            return Err(bad(format!("{key} must be the least and the most")));
        }
        Ok((low, high))
    })
}

/// One value for each difficulty, read with `read` from its name; that of peaceful is `peaceful`
/// where it is left out.
fn by_difficulty<T>(
    peaceful: T,
    read: impl Fn(&str) -> mlua::Result<Option<T>>,
) -> mlua::Result<[T; 4]> {
    let needed =
        |name: &str| read(name)?.ok_or_else(|| bad(format!("a value for {name} is missing")));
    Ok([
        read("peaceful")?.unwrap_or(peaceful),
        needed("easy")?,
        needed("medium")?,
        needed("hard")?,
    ])
}

/// The health points `damage` of an attack: one number, or one for each difficulty.
fn damages(table: &Table) -> mlua::Result<Damages> {
    let points = (0.0, MOST_POINTS);
    match table.get::<Value>("damage")? {
        Value::Table(each) => {
            by_difficulty(0.0, |name| optional_real(&each, name, points)).map(Damages)
        }
        value => Ok(Damages([real_of(value, "damage", points)?; 4])),
    }
}

fn form(table: &Table) -> mlua::Result<Form> {
    let hit: Table = optional_table(table, "hit", "a list of its width, length and height")?
        .ok_or_else(|| bad("hit is missing"))?;
    let size = |index: i32| real_of(hit.get::<Value>(index)?, "hit", SIZES);
    Ok(Form {
        width: real(table, "width", WIDTHS)?,
        height: real(table, "height", SIZES)?,
        hit: Hit {
            width: size(1)?,
            length: size(2)?,
            height: size(3)?,
        },
        model: texture_name(required_string(table, "model")?, "model")?,
    })
}

fn nature(name: &str) -> mlua::Result<Nature> {
    match name {
        "friendly" => Ok(Nature::Friendly),
        "neutral" => Ok(Nature::Neutral),
        "hostile" => Ok(Nature::Hostile),
        "bird" => Ok(Nature::Bird),
        _ => Err(bad(format!("`{name}` is not a nature of a creature"))),
    }
}

fn home(table: &Table) -> mlua::Result<&'static [Biome]> {
    let mut home = Vec::new();
    if let Some(names) = optional_table(table, "home", "a list of biomes")? {
        for name in names.sequence_values::<String>() {
            let name = name?;
            let biome = Biome::ALL
                .into_iter()
                .find(|biome| biome.label().replace(' ', "_") == name)
                .ok_or_else(|| bad(format!("`{name}` is not a biome")))?;
            if !home.contains(&biome) {
                home.push(biome);
            }
        }
    }
    Ok(Vec::leak(home))
}

fn hunter(table: &Table) -> mlua::Result<Hunter> {
    Ok(Hunter {
        speed: real(table, "speed", (0.1, MOST_SPEED))?,
        sees: real(table, "sees", (0.0, MOST_DISTANCE))?,
        climbs: optional_real(table, "climbs", (0.1, MOST_SPEED))?,
    })
}

fn strike(table: &Table) -> mlua::Result<Strike> {
    let every = count(table, "every", MOST_TICKS)?;
    if every <= LANDS_AFTER {
        return Err(bad(format!(
            "every must be more than the {LANDS_AFTER} ticks after which a strike lands"
        )));
    }
    Ok(Strike {
        damages: damages(table)?,
        every,
    })
}

fn shooter(table: &Table) -> mlua::Result<Shooter> {
    let (draws, every) = (
        count(table, "draws", MOST_TICKS)?,
        count(table, "every", MOST_TICKS)?,
    );
    if draws < 2 || every <= draws {
        return Err(bad(
            "draws must be at least 2 ticks, and every more than that",
        ));
    }
    let falls = real(table, "falls", (0.0, MOST_SPEED))?;
    Ok(Shooter {
        damages: damages(table)?,
        draws,
        every,
        flight: Flight {
            speed: real(table, "speed", (0.1, MOST_SPEED))? / TICKS_PER_SECOND as f32,
            drop: falls / (TICKS_PER_SECOND * TICKS_PER_SECOND) as f32,
        },
        height: real(table, "height", SIZES)?,
    })
}

fn blaster(table: &Table) -> mlua::Result<Blaster> {
    let distance = |key: &str| real(table, key, (0.0, 16.0));
    // Whole numbers up to 8, so they fit.
    let blocks = |key: &str| whole_number(table, key, key, 0, (0, 8)).map(|blocks| blocks as i32);
    Ok(Blaster {
        near: distance("near")?,
        far: distance("far")?,
        laughs: count(table, "laughs", MOST_TICKS)?,
        destroys: blocks("destroys")?,
        leaves_nothing: blocks("leaves_nothing")?,
        reach: real(table, "reach", (0.1, 16.0))?,
        push: distance("push")?,
        damages: damages(table)?,
    })
}

fn defender(table: &Table) -> mlua::Result<Defender> {
    Ok(Defender {
        speed: real(table, "speed", (0.1, MOST_SPEED))?,
        lets_go: real(table, "lets_go", (0.0, MOST_DISTANCE))?,
        angry: count(table, "angry", MOST_TICKS)?,
        unreached: count(table, "unreached", MOST_TICKS)?,
        tamed_health: real(table, "tamed_health", (1.0, MOST_POINTS))?,
    })
}

fn drop(table: &Table) -> mlua::Result<Drop> {
    let cooked: Option<String> = table.get("cooked")?;
    Ok(Drop {
        item: valid_id(&required_string(table, "item")?, "the drop")?,
        cooked: cooked
            .map(|cooked| valid_id(&cooked, "the cooked drop"))
            .transpose()?,
        chance: whole_number(table, "chance", "chance", 100, (1, 100))?,
        count: counts(table, "count", 64)?.unwrap_or((1, 1)),
    })
}

fn part_name(table: &Table) -> mlua::Result<&'static str> {
    texture_name(required_string(table, "part")?, "part")
}

fn motion(table: &Table) -> mlua::Result<Motion> {
    let turn = match required_string(table, "turn")?.as_str() {
        "swing" => Turn::Swing,
        "sway" => Turn::Sway,
        "roll" => Turn::Roll,
        other => return Err(bad(format!("`{other}` is not a way to turn"))),
    };
    Ok(Motion {
        part: part_name(table)?,
        turn,
        by: real(table, "by", TURNS)?,
        // From 1 to 16, so it fits.
        times: whole_number(table, "times", "times", 1, (1, 16))? as u8,
        start: optional_real(table, "start", (0.0, 1.0))?.unwrap_or(0.0),
    })
}

/// The gait `table` of a creature that draws its bow for `draws` ticks.
fn gait(table: &Table, draws: u32) -> mlua::Result<Gait> {
    Ok(Gait {
        stride: real(table, "stride", (0.05, 16.0))?,
        motions: list(table, "motions", motion)?,
        blow: list(table, "blow", |table| {
            Ok(Blow {
                part: part_name(table)?,
                by: real(table, "by", TURNS)?,
            })
        })?,
        draw: list(table, "draw", |table| {
            Ok(Pull {
                part: part_name(table)?,
                raised: real(table, "raised", TURNS)?,
                drawn: real(table, "drawn", TURNS)?,
                draws,
            })
        })?,
    })
}

fn habit(table: &Table) -> mlua::Result<Habit> {
    Ok(Habit {
        part: part_name(table)?,
        down: optional_real(table, "down", TURNS)?.unwrap_or(0.0),
        up: optional_real(table, "up", (0.0, 1.0))?.unwrap_or(0.0),
        bite: optional_count(table, "bite", MOST_TICKS)?.unwrap_or(1),
        aside: optional_real(table, "aside", TURNS)?.unwrap_or(0.0),
    })
}

pub(super) fn parse_creature(table: &Table) -> mlua::Result<CreatureKind> {
    let id = valid_id_of(
        &required_string(table, "id")?,
        IdKind::Creature,
        "the creature",
    )?;
    let speed = |key: &str| optional_real(table, key, (0.1, MOST_SPEED));
    let shoots = part(table, "shoots", shooter)?;
    let draws = shoots.map_or(1, |shooter| shooter.draws);
    let kind = CreatureKind {
        id,
        nature: nature(&required_string(table, "nature")?)?,
        swims: optional_bool(table, "swims", false)?,
        home: home(table)?,
        group: counts(table, "group", 16)?.unwrap_or((1, 1)),
        health: real(table, "health", (0.5, MOST_POINTS))?,
        grown: part(table, "grown", form)?.ok_or_else(|| bad("grown is missing"))?,
        young: part(table, "young", form)?,
        hunts: part(table, "hunts", hunter)?,
        flies: part(table, "flies", |table| {
            Ok(Flier {
                flying: form(table)?,
                by_night: optional_bool(table, "by_night", false)?,
            })
        })?,
        strikes: part(table, "strikes", strike)?,
        wanders: speed("wanders")?,
        area: optional_real(table, "area", (1.0, MOST_DISTANCE))?,
        flees: speed("flees")?,
        shoots,
        blasts: part(table, "blasts", blaster)?,
        leaps: optional_bool(table, "leaps", false)?,
        defends: part(table, "defends", defender)?,
        drops: list(table, "drops", drop)?,
        calls: part(table, "calls", |table| {
            Ok(Calls {
                every: count(table, "every", MOST_TICKS)?,
                loudness: real(table, "loudness", (-60.0, 0.0))?,
            })
        })?,
        chitters: optional_count(table, "chitters", MOST_TICKS)?,
        gait: part(table, "gait", |table| gait(table, draws))?,
        habit: part(table, "head", habit)?,
    };
    let is = |nature: Nature| kind.nature == nature;
    for (wrong, message) in [
        (
            kind.hunts.is_some() && !is(Nature::Hostile),
            "only a hostile creature hunts",
        ),
        (
            kind.defends.is_some() && !is(Nature::Neutral),
            "only a neutral creature defends itself",
        ),
        (
            kind.flies.is_some() != is(Nature::Bird),
            "a bird flies, and nothing else does",
        ),
    ] {
        if wrong {
            return Err(bad(format!("`{id}`: {message}")));
        }
    }
    Ok(kind)
}

pub(super) fn parse_spawning(table: &Table) -> mlua::Result<Spawning> {
    let each = |key: &str, most: u32| {
        part(table, key, |each| {
            by_difficulty(0, |name| {
                let there = each.contains_key(name)?;
                let number = whole_number(each, name, key, 0, (0, most))?;
                Ok(there.then_some(number))
            })
        })?
        .ok_or_else(|| bad(format!("{key} is missing")))
    };
    let distance = |key: &str| real(table, key, (0.0, MOST_DISTANCE));
    let birds = counts(table, "birds_appear", 128)?;
    let (nearest, farthest) = birds.ok_or_else(|| bad("birds_appear is missing"))?;
    let rules = Spawning {
        too_near: distance("too_near")?,
        around: distance("around")?,
        // From 0 to 15, so it fits.
        dark_enough: whole_number(
            table,
            "dark_enough",
            "dark_enough",
            0,
            (0, u32::from(BRIGHTEST)),
        )? as u8,
        chunks_for_a_group: count(table, "chunks_for_a_group", 10_000)?,
        young_one_in: count(table, "young_one_in", 10_000)?,
        new_group_every: count(table, "new_group_every", MOST_TICKS)?,
        enough_friendly: count(table, "enough_friendly", 1000)?,
        most_hostile: each("most_hostile", 1000)?,
        hostile_one_in: each("hostile_one_in", 10_000)?,
        alone_beyond: distance("alone_beyond")?,
        alone_for: count(table, "alone_for", MOST_TICKS)?,
        vanishes_one_in: count(table, "vanishes_one_in", 1_000_000)?,
        none_near_return: distance("none_near_return")?,
        waits_in_daylight: count(table, "waits_in_daylight", MOST_TICKS)?,
        fades_for: count(table, "fades_for", MOST_TICKS)?,
        birds_appear: (nearest, farthest),
        day_birds: count(table, "day_birds", 1000)?,
        owl_one_in: count(table, "owl_one_in", 10_000)?,
    };
    // The light of a torch in a player's hand is not asked for where creatures appear, so they
    // appear farther away than any light reaches (`specification/PLAYER.md`, Light in hand).
    if rules.too_near <= f32::from(BRIGHTEST) {
        return Err(bad(format!("too_near must be more than {BRIGHTEST}")));
    }
    Ok(rules)
}

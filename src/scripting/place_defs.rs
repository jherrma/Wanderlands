//! What a script says about the place of a block: what it stands on, what gives way to what, and
//! what passes through it (`super::defs`). The fields are explained where the base game uses them,
//! in `data/scripts/core/blocks.lua`.

use mlua::{Table, Value};

use super::breaking_defs::{parse_number_states, parse_states};
use super::content::{bad, optional_bool, optional_string, valid_block_id, whole_number};
use super::defs::optional_table;
use crate::blocks::drops::NumberState;
use crate::blocks::state::BlockStates;
use crate::light::BRIGHTEST;

/// The most blocks a list of what a block stands on, or does not, may name.
const MOST_GROUNDS: usize = 64;
/// The highest space over a block that can be kept free, in blocks.
pub const MOST_SPACE_OVER: u8 = 4;

/// What a block says about its place. What a block says that no script defines is
/// [`Place::UNKNOWN`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Whether bodies stand on it and cannot pass through it.
    pub solid: bool,
    /// Whether it lets no light pass.
    pub opaque: bool,
    /// The number each of these states is while it lets no light pass, for one that otherwise
    /// does; none for one that always does.
    pub opaque_when: Vec<(NumberState, u32)>,
    /// How many more levels light drops passing through it than through air.
    pub dims: u8,
    /// Whether what lies behind it stays visible.
    pub see_through: bool,
    /// Whether the player can place it; `None` where the game spec leaves it open.
    pub placeable: Option<bool>,
    /// Whether a block that comes to its place takes it.
    pub replaceable: bool,
    /// Whether a tree that grows leaves it where it is, although it is replaceable.
    pub stops_trees: bool,
    /// What it takes to be placed; `None` for one that can be placed anywhere.
    pub stands_on: Option<StandsOn>,
    /// Whether it breaks when what it stands on goes away.
    pub breaks_with_support: bool,
    /// Whether flowing water sweeps it away.
    pub swept_away: bool,
    /// Whether it breaks into its item where it is placed into water.
    pub breaks_in_water: bool,
    /// Whether a falling block that lands on it breaks.
    pub breaks_falling: bool,
    /// How many blocks high the space over it is that nothing solid is placed or grows in.
    pub space_over: u8,
}

/// What a block stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandsOn {
    /// Whether every solid block will do, besides `blocks`.
    pub solid: bool,
    pub blocks: Vec<&'static str>,
    /// The solid blocks that will not do.
    pub except: Vec<&'static str>,
    /// Whether it is set on the sides of a block too, with its state `facing` telling which.
    pub sides: bool,
}

impl StandsOn {
    /// Every block it names.
    pub fn named(&self) -> impl Iterator<Item = &'static str> {
        self.blocks.iter().chain(&self.except).copied()
    }

    /// Whether the block `ground` (`None` for no block) will do, which is `solid` as it stands
    /// there.
    pub fn takes(&self, ground: Option<&str>, solid: bool) -> bool {
        let among = |ids: &[&str]| ground.is_some_and(|ground| ids.contains(&ground));
        among(&self.blocks) || (self.solid && solid && !among(&self.except))
    }
}

impl Place {
    /// A full block that is not to be placed and stays where it is.
    pub const UNKNOWN: Place = Place {
        solid: true,
        opaque: true,
        opaque_when: Vec::new(),
        dims: 0,
        see_through: false,
        placeable: None,
        replaceable: false,
        stops_trees: false,
        stands_on: None,
        breaks_with_support: false,
        swept_away: false,
        breaks_in_water: false,
        breaks_falling: false,
        space_over: 0,
    };

    /// Whether light passes through it in the states `states`.
    pub fn lets_light_through(&self, states: &BlockStates) -> bool {
        let holds = |&(state, is): &(NumberState, u32)| state.of(states) == is;
        !self.opaque && (self.opaque_when.is_empty() || !self.opaque_when.iter().all(holds))
    }

    /// Whether the player can place it.
    pub fn can_be_placed(&self) -> bool {
        self.placeable == Some(true)
    }
}

fn block_ids(table: &Table, what: &str) -> mlua::Result<Vec<&'static str>> {
    let mut ids = Vec::new();
    for id in table.sequence_values::<String>() {
        ids.push(valid_block_id(&id?, what)?);
        if ids.len() > MOST_GROUNDS {
            return Err(bad(format!("{what} names at most {MOST_GROUNDS} blocks")));
        }
    }
    Ok(ids)
}

/// What a block stands on: `"solid"`, or a list of blocks that may also say `solid`, `except`
/// and `sides`.
fn parse_stands_on(table: &Table) -> mlua::Result<Option<StandsOn>> {
    let what = "stands_on";
    let on = match table.get::<Value>(what)? {
        Value::Nil => return Ok(None),
        Value::String(_) => {
            let solid = optional_string(table, what)?.is_some_and(|text| text == "solid");
            StandsOn {
                solid,
                blocks: Vec::new(),
                except: Vec::new(),
                sides: false,
            }
        }
        Value::Table(on) => StandsOn {
            solid: optional_bool(&on, "solid", false)?,
            blocks: block_ids(&on, what)?,
            except: match optional_table(&on, "except", "a list of blocks")? {
                Some(except) => block_ids(&except, "except")?,
                None => Vec::new(),
            },
            sides: optional_bool(&on, "sides", false)?,
        },
        _ => return Err(bad("stands_on must be \"solid\" or a table")),
    };
    if !on.solid && on.blocks.is_empty() {
        return Err(bad("stands_on must be \"solid\" or name a block"));
    }
    Ok(Some(on))
}

/// What the block `table` says about its place.
pub(super) fn parse_place(table: &Table) -> mlua::Result<Place> {
    let normal = Place::UNKNOWN;
    let flag = |key: &str, default: bool| optional_bool(table, key, default);
    let place = Place {
        solid: flag("solid", normal.solid)?,
        opaque: flag("opaque", normal.opaque)?,
        opaque_when: if table.contains_key("opaque_when")? {
            parse_number_states(table, "opaque_when", &parse_states(table)?)?
        } else {
            Vec::new()
        },
        // Both are at most a small number, so they fit.
        dims: whole_number(table, "dims", "dims", 0, (0, u32::from(BRIGHTEST)))? as u8,
        see_through: flag("see_through", normal.see_through)?,
        placeable: match table.get::<Value>("placeable")? {
            Value::Nil => None,
            Value::Boolean(flag) => Some(flag),
            _ => return Err(bad("placeable must be true or false")),
        },
        replaceable: flag("replaceable", normal.replaceable)?,
        stops_trees: flag("stops_trees", normal.stops_trees)?,
        stands_on: parse_stands_on(table)?,
        breaks_with_support: flag("breaks_with_support", normal.breaks_with_support)?,
        swept_away: flag("swept_away", normal.swept_away)?,
        breaks_in_water: flag("breaks_in_water", normal.breaks_in_water)?,
        breaks_falling: flag("breaks_falling", normal.breaks_falling)?,
        space_over: {
            let most = u32::from(MOST_SPACE_OVER);
            whole_number(table, "space_over", "space_over", 0, (0, most))? as u8
        },
    };
    if place.opaque && !place.opaque_when.is_empty() {
        return Err(bad(
            "a block with opaque_when lets light pass otherwise: opaque = false",
        ));
    }
    if place.breaks_with_support && place.stands_on.is_none() {
        return Err(bad(
            "a block that breaks with its support says what it stands_on",
        ));
    }
    Ok(place)
}

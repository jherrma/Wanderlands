//! What a script says about breaking a block: how hard it is, the tools for it, what it gives and
//! what comes down with it (`super::defs`). The fields are explained where the base game uses
//! them, in `data/scripts/core/blocks.lua`.

use mlua::{Table, Value};

use super::content::{
    bad, number_of, optional_bool, optional_string, required_string, tool_class, tool_material,
    valid_id, whole_number,
};
use super::defs::{optional_count, optional_table};
use crate::blocks::drops::{Chance, Count, DropDef, Drops, ItemTree, Needs, NumberState};
use crate::blocks::state::{BlockStates, is_valid_state_part};
use crate::blocks::times::Hardness;
use crate::ids::{intern, item_of_defined_block};
use crate::inventory::STACK_LIMIT;
use crate::items::stack::ItemStack;
use crate::items::tools::{Material, Tool, ToolClass};

/// The most blocks of which one gives an item that goes by chance.
const MOST_BLOCKS_FOR_A_DROP: u32 = 1_000_000;
/// The most items a list of drops may name.
const MOST_DROPS: usize = 16;
/// The most number states a block may have, and the most one may be.
const MOST_STATES: usize = 8;
const MOST_STATE: u32 = 1000;
/// The most a further block may lengthen a felling, in times of one block.
const MOST_EACH: f64 = 100.0;

/// How a block is broken; a block that is never broken has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breaking {
    /// Its hardness, which gives its breaking times (`blocks::times`).
    pub hardness: Hardness,
    /// The tool class that breaks it faster than the hand, if one does.
    pub faster_with: Option<ToolClass>,
    /// The tool it takes to collect it: anything else breaks it as slowly as what cannot collect
    /// it, and gets nothing.
    pub needs: Option<Needs>,
    pub drops: Drops,
}

impl Breaking {
    /// Whether `tool` (`None` is the hand) can collect the block.
    pub fn collected_by(&self, tool: Option<Tool>) -> bool {
        self.needs.as_ref().is_none_or(|needs| needs.met_by(tool))
    }

    /// A tool that gets the most from the block; `None` for the hand, where it gets as much.
    pub fn right_tool(&self) -> Option<Tool> {
        let of_a_drop = self.drops.list.iter().find_map(|drop| drop.needs.as_ref());
        self.needs.as_ref().or(of_a_drop)?.tool()
    }

    /// What the block gives in the states `states` to `tool`, with the draws of `next`
    /// ([`Drops::given`]).
    pub fn given(
        &self,
        states: &BlockStates,
        tool: Option<Tool>,
        next: impl FnMut() -> u64,
    ) -> Vec<ItemStack> {
        if self.collected_by(tool) {
            self.drops.given(states, tool, next)
        } else {
            Vec::new()
        }
    }
}

/// How a block comes down with those joined to it, as the logs of a tree do
/// (`specification/BLOCKS.md`, Trees, Felling a tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Felled {
    /// The state that is yes for a block that comes down so.
    pub state: &'static str,
    /// The tool class it takes.
    pub tool: ToolClass,
    /// How much longer each further block makes it, in thousandths of the time of one.
    pub each: u32,
    /// Whether they come down also while the player ducks.
    pub ducking: bool,
    /// Whether those lower than the broken block come down too.
    pub lower: bool,
}

/// The number `key` of `table` in steps of one `parts`th, from 0 to `most`.
fn in_steps(table: &Table, key: &str, parts: u32, most: f64) -> mlua::Result<u32> {
    let parts = f64::from(parts);
    let steps = number_of(table.get::<Value>(key)?, key)? * parts;
    if !(0.0..=most * parts).contains(&steps) || (steps - steps.round()).abs() > 1e-6 {
        let step = 1.0 / parts;
        return Err(bad(format!(
            "{key} must be from 0 to {most}, in steps of {step}"
        )));
    }
    Ok(steps.round() as u32)
}

/// A tool a block or a drop takes: the name of a tool class, or a table with the class and the
/// materials it may be of. Three names stand for pickaxes of certain materials.
fn parse_needs(value: Value, key: &str) -> mlua::Result<Option<Needs>> {
    let pickaxe = |materials: &[Material]| Needs {
        class: ToolClass::Pickaxe,
        materials: materials.to_vec(),
    };
    let needs = match value {
        Value::Nil => return Ok(None),
        Value::String(name) => match &*name.to_str()? {
            "any_pickaxe" => pickaxe(&Material::ALL),
            "iron_gold_or_diamond_pickaxe" => {
                pickaxe(&[Material::Iron, Material::Gold, Material::Diamond])
            }
            "diamond_pickaxe" => pickaxe(&[Material::Diamond]),
            class => Needs {
                class: tool_class(class)?,
                materials: Material::ALL.to_vec(),
            },
        },
        Value::Table(table) => {
            let class = tool_class(&required_string(&table, "class")?)?;
            let mut materials = Material::ALL.to_vec();
            if let Some(names) = optional_table(&table, "materials", "a list of tool materials")? {
                let mut named = Vec::new();
                for name in names.sequence_values::<String>() {
                    named.push(tool_material(&name?)?);
                }
                materials.retain(|material| named.contains(material));
            }
            if materials.is_empty() {
                return Err(bad(format!("{key} names no tool material")));
            }
            Needs { class, materials }
        }
        _ => return Err(bad(format!("{key} must be a tool class or a table"))),
    };
    Ok(Some(needs))
}

/// The states of a block that are numbers: `{ growth_stage = { 0, 7 } }`.
pub(super) fn parse_states(table: &Table) -> mlua::Result<Vec<NumberState>> {
    let mut states = Vec::new();
    let Some(ranges) = optional_table(table, "states", "a table of number states")? else {
        return Ok(states);
    };
    for pair in ranges.pairs::<String, Table>() {
        let (name, range) = pair?;
        let name = state_name(&name)?;
        let (least, most) = parse_range(&range, name, (0, MOST_STATE))?;
        states.push(NumberState { name, least, most });
        if states.len() > MOST_STATES {
            return Err(bad(format!("a block has at most {MOST_STATES} states")));
        }
    }
    Ok(states)
}

fn state_name(name: &str) -> mlua::Result<&'static str> {
    if is_valid_state_part(name) {
        Ok(intern(name))
    } else {
        Err(bad(format!("`{name}` is not a state name")))
    }
}

/// `{ least, most }`, two whole numbers within `bounds`.
fn parse_range(range: &Table, what: &str, bounds: (u32, u32)) -> mlua::Result<(u32, u32)> {
    let end = |at: i32| {
        let number = number_of(range.get::<Value>(at)?, what)?;
        if number.fract() != 0.0 || !(f64::from(bounds.0)..=f64::from(bounds.1)).contains(&number) {
            return Err(bad(format!(
                "{what} must be whole numbers from {} to {}",
                bounds.0, bounds.1
            )));
        }
        Ok(number as u32)
    };
    let (least, most) = (end(1)?, end(2)?);
    if least > most {
        return Err(bad(format!("{what} must give the least number first")));
    }
    Ok((least, most))
}

/// The state `name` of the number states `states`.
fn state_of(states: &[NumberState], name: &str) -> mlua::Result<NumberState> {
    (states.iter().copied())
        .find(|state| state.name == name)
        .ok_or_else(|| bad(format!("`{name}` is not among the states of the block")))
}

/// The number each of some of the number states `states` must be: `{ growth_stage = 7 }`.
pub(super) fn parse_number_states(
    table: &Table,
    key: &str,
    states: &[NumberState],
) -> mlua::Result<Vec<(NumberState, u32)>> {
    let mut when = Vec::new();
    if let Some(wanted) = optional_table(table, key, "a table of number states")? {
        for pair in wanted.pairs::<String, Value>() {
            let (name, _) = pair?;
            let state = state_of(states, &name)?;
            let is = whole_number(&wanted, &name, &name, 0, (state.least, state.most))?;
            when.push((state, is));
        }
    }
    when.sort_unstable_by_key(|(state, _)| state.name);
    Ok(when)
}

/// One entry of a list of drops of the block whose own item is `own`.
fn parse_drop(table: &Table, own: &'static str, states: &[NumberState]) -> mlua::Result<DropDef> {
    let item = match optional_string(table, "item")? {
        Some(item) => valid_id(&item, "the drop")?,
        None => own,
    };
    let count = match table.get::<Value>("count")? {
        Value::Table(range) => {
            let (least, most) = parse_range(&range, "count", (1, STACK_LIMIT))?;
            Count::Between(least, most)
        }
        Value::String(name) => Count::State(state_of(states, &name.to_str()?)?),
        _ => Count::Exactly(whole_number(table, "count", "count", 1, (1, STACK_LIMIT))?),
    };
    let one_in = optional_count(table, "one_in", MOST_BLOCKS_FOR_A_DROP)?.map(Chance::OneIn);
    let chance = match (one_in, table.get::<Value>("chance")?) {
        (one_in, Value::Nil) => one_in,
        (Some(_), _) => return Err(bad("a drop has one_in or a chance, not both")),
        (None, share) => {
            let share = number_of(share, "chance")?;
            if share <= 0.0 || share >= 1.0 {
                return Err(bad("chance must be more than 0 and less than 1"));
            }
            // That share of all numbers of 64 bits.
            Some(Chance::Below((share * 2f64.powi(64)) as u64))
        }
    };
    Ok(DropDef {
        item,
        count,
        chance,
        needs: parse_needs(table.get("to")?, "to")?,
        when: parse_number_states(table, "when", states)?,
        otherwise: optional_bool(table, "otherwise", false)?,
        tree: match optional_bool(table, "tree_type", false)? {
            false => ItemTree::None,
            true if item == own => ItemTree::Same,
            true => ItemTree::Kin,
        },
    })
}

/// What the block `id` gives: its list `drops`, or its one `drop` with what it now and then gives
/// instead, `rare_drop`. A block that says nothing gives its own item.
fn parse_drops(table: &Table, id: &'static str) -> mlua::Result<Drops> {
    let own = item_of_defined_block(id);
    let drop = optional_string(table, "drop")?;
    let rare = optional_table(table, "rare_drop", "a table")?;
    let Some(entries) = optional_table(table, "drops", "a list")? else {
        let mut list = Vec::new();
        if let Some(rare) = rare {
            let one_in = optional_count(&rare, "one_in", MOST_BLOCKS_FOR_A_DROP)?;
            list.push(DropDef {
                chance: Some(Chance::OneIn(
                    one_in.ok_or_else(|| bad("one_in is missing"))?,
                )),
                ..DropDef::one(valid_id(&required_string(&rare, "item")?, "the rare drop")?)
            });
        }
        let item = drop.map_or(Ok(own), |drop| valid_id(&drop, "the drop"))?;
        list.push(DropDef {
            otherwise: true,
            ..DropDef::one(item)
        });
        return Ok(Drops { apart: false, list });
    };
    if drop.is_some() || rare.is_some() {
        return Err(bad(
            "a block has drops, or a drop and a rare_drop, not both",
        ));
    }
    let states = parse_states(table)?;
    let mut list = Vec::new();
    for entry in entries.sequence_values::<Table>() {
        list.push(parse_drop(&entry?, own, &states)?);
        if list.len() > MOST_DROPS {
            return Err(bad(format!("a block has at most {MOST_DROPS} drops")));
        }
    }
    Ok(Drops {
        apart: optional_bool(&entries, "apart", false)?,
        list,
    })
}

/// How the block `id` is broken, `None` for one that says no hardness.
pub(super) fn parse_breaking(table: &Table, id: &'static str) -> mlua::Result<Option<Breaking>> {
    if !table.contains_key("hardness")? {
        return Ok(None);
    }
    Ok(Some(Breaking {
        hardness: Hardness::from_tenths(in_steps(table, "hardness", 10, 50.0)?),
        faster_with: optional_string(table, "tool")?
            .map(|class| tool_class(&class))
            .transpose()?,
        needs: parse_needs(table.get("needs")?, "needs")?,
        drops: parse_drops(table, id)?,
    }))
}

/// How the block comes down with those joined to it, if it does.
pub(super) fn parse_felled(table: &Table) -> mlua::Result<Option<Felled>> {
    let Some(felled) = optional_table(table, "felled", "a table")? else {
        return Ok(None);
    };
    Ok(Some(Felled {
        state: state_name(&required_string(&felled, "state")?)?,
        tool: tool_class(&required_string(&felled, "tool")?)?,
        each: in_steps(&felled, "each", 1000, MOST_EACH)?,
        ducking: optional_bool(&felled, "ducking", false)?,
        lower: optional_bool(&felled, "lower", false)?,
    }))
}

//! The script that says how creatures heal and what they leave when they die,
//! `data/scripts/core/creature_life.lua` (`AGENTS.md` rule 62). The game asks it in each tick for
//! every creature that is hurt and once for each that has died, and carries out what it answers
//! (`crate::creatures::health`, `crate::creatures::drops`).
//!
//! It is asked in a game tick, so it works with the basic operations alone, as the tick does.

use std::cell::RefCell;

use mlua::Table;

use super::ScriptError;
use super::behaviour::Behaviour;
use super::content::active;
use crate::assets::built_in::BuiltIn;
use crate::creatures::draws::Draws;
use crate::creatures::kinds::Drop;
use crate::items::stack::ItemStack;

/// The most stacks one creature may leave, so that a script cannot fill the world.
const MOST_STACKS: usize = 64;

/// The script of healing and drops. Once it failed, no creature heals or leaves anything.
pub struct CreatureLifeScript(Behaviour);

impl Default for CreatureLifeScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::CREATURE_LIFE_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl CreatureLifeScript {
    /// How many health points a hurt creature gets back that has been hurt, or got none back, for
    /// `ticks` ticks. `None` once the script failed, whose error is given once.
    pub fn heal(&mut self, ticks: u32) -> Result<Option<f32>, ScriptError> {
        self.0.ask(|script| {
            let points: f32 = script.call("heal", ticks)?;
            if !points.is_finite() || points < 0.0 {
                return Err(script.error("heal gave no health points"));
            }
            Ok(points)
        })
    }

    /// What a creature leaves whose kind has the drops `drops`, `young` or grown, if it died
    /// `burning` or not. `None` once the script failed, whose error is given once.
    pub fn leaves(
        &mut self,
        drops: &[Drop],
        (young, burning): (bool, bool),
        draws: &mut Draws,
    ) -> Result<Option<Vec<ItemStack>>, ScriptError> {
        let draws = RefCell::new(draws);
        self.0.ask(|script| {
            let left = script.state.scope(|scope| {
                let whole = scope.create_function(|_, (least, most): (u32, u32)| {
                    if least > most {
                        return Err(mlua::Error::runtime("whole needs a least and a most"));
                    }
                    Ok(draws.borrow_mut().between((least, most)))
                })?;
                let lines = drops.iter().map(|drop| {
                    let line = script.state.create_table()?;
                    line.raw_set("item", drop.item)?;
                    line.raw_set("cooked", drop.cooked)?;
                    line.raw_set("chance", drop.chance)?;
                    line.raw_set("least", drop.count.0)?;
                    line.raw_set("most", drop.count.1)?;
                    Ok(line)
                });
                let lines: Vec<Table> = lines.collect::<mlua::Result<_>>()?;
                Ok(script.call::<Vec<Table>>("leaves", (lines, young, burning, whole)))
            });
            let fail = |error: mlua::Error| script.error(&error.to_string());
            let left = left.map_err(fail)??;
            if left.len() > MOST_STACKS {
                return Err(script.error("leaves gave too many stacks"));
            }
            let stacks = left.iter().map(|stack| {
                let item: String = stack.raw_get("item").map_err(fail)?;
                let count: u32 = stack.raw_get("count").map_err(fail)?;
                if active().item(&item).is_none() {
                    return Err(script.error(&format!("leaves gave {item}, which is no item")));
                }
                if !(1..=active().stack_limit(&item)).contains(&count) {
                    return Err(script.error(&format!("leaves gave {count} of {item}")));
                }
                Ok(ItemStack::new(&item, count))
            });
            stacks.collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::WorldSeed;

    fn of(source: &str) -> CreatureLifeScript {
        CreatureLifeScript(Behaviour::load("test", source))
    }

    #[test]
    fn a_script_that_heals_by_no_number_is_stopped() {
        // AGENTS.md rules 28 and 35.
        for answer in ["-1", "0 / 0", "1 / 0", "'much'", "nil"] {
            let mut script = of(&format!("function heal() return {answer} end"));
            assert!(script.heal(5).is_err(), "{answer}");
            assert_eq!(script.heal(5), Ok(None), "{answer}: only once");
        }
    }

    #[test]
    fn a_script_that_leaves_no_real_items_is_stopped() {
        // AGENTS.md rules 28 and 35.
        let bone = "item = 'wanderlands:item:bone'";
        for answer in [
            "nil".to_owned(),
            "{ 3 }".to_owned(),
            "{ { count = 1 } }".to_owned(),
            "{ { item = 'wanderlands:item:nothing', count = 1 } }".to_owned(),
            format!("{{ {{ {bone} }} }}"),
            format!("{{ {{ {bone}, count = 0 }} }}"),
            format!("{{ {{ {bone}, count = 1.5 }} }}"),
            format!("{{ {{ {bone}, count = 1e6 }} }}"),
            format!("table.create(65, {{ {bone}, count = 1 }})"),
            format!("{{ {{ {bone}, count = whole(2, 1) }} }}"),
        ] {
            let source =
                format!("function leaves(lines, young, burning, whole) return {answer} end");
            let mut script = of(&source);
            let mut draws = Draws::named(WorldSeed::chosen(3), "test");
            let mut leaves = || script.leaves(&[], (false, false), &mut draws);
            assert!(leaves().is_err(), "{answer}");
            assert_eq!(leaves(), Ok(None), "{answer}: only once");
        }
    }
}

//! The crafting function of a script: `craft(grid)`.
//!
//! `grid` is a table with `width` and `height` and `slots`, a list of `width * height` entries
//! row by row from the top left (index 1 is the top left). An entry is `false` for an empty slot,
//! and otherwise a table with `id` (the full item id) and `tree` (the tree type, or `nil`). The
//! script returns the id and the count of what the grid makes, or nothing. The grid is a copy;
//! changing it changes nothing in the game.

use mlua::{Lua, Table, Value};

use super::{Script, ScriptError};

/// The most items one script craft may make.
pub const MAX_COUNT: i64 = 64;

/// What a script sees of a crafting grid.
#[derive(Debug, Clone)]
pub struct GridView {
    width: usize,
    height: usize,
    slots: Vec<Option<(String, Option<String>)>>,
}

impl GridView {
    pub fn empty(width: usize, height: usize) -> GridView {
        GridView {
            width,
            height,
            slots: vec![None; width.saturating_mul(height)],
        }
    }

    /// Puts an item in a slot, counted from the top left. Does nothing outside the grid.
    pub fn put(&mut self, column: usize, row: usize, id: &str, tree: Option<&str>) {
        if column < self.width
            && let Some(slot) = self.slots.get_mut(row * self.width + column)
        {
            *slot = Some((id.to_owned(), tree.map(str::to_owned)));
        }
    }

    fn to_lua(&self, lua: &Lua) -> mlua::Result<Table> {
        let grid = lua.create_table()?;
        grid.set("width", self.width)?;
        grid.set("height", self.height)?;
        let slots = lua.create_table()?;
        for (index, slot) in self.slots.iter().enumerate() {
            let entry = match slot {
                None => Value::Boolean(false),
                Some((id, tree)) => {
                    let item = lua.create_table()?;
                    item.set("id", id.as_str())?;
                    item.set("tree", tree.as_deref())?;
                    Value::Table(item)
                }
            };
            slots.set(index + 1, entry)?;
        }
        grid.set("slots", slots)?;
        Ok(grid)
    }
}

impl Script {
    /// What the script makes from `grid`: the output item and how many, or `None` when it makes
    /// nothing or has no `craft` function. The output must be one of `known` (an id the script
    /// hands back is never trusted) and the count from 1 to [`MAX_COUNT`]; otherwise the call is
    /// an error.
    pub fn craft(
        &self,
        grid: &GridView,
        known: &[&'static str],
    ) -> Result<Option<(&'static str, u32)>, ScriptError> {
        let fail = |error: mlua::Error| self.error(error);
        self.start_call();
        let lua = self.lua();
        let function: Value = lua.globals().get("craft").map_err(fail)?;
        let Value::Function(function) = function else {
            return Ok(None);
        };
        let table = grid.to_lua(lua).map_err(fail)?;
        let (id, count): (Value, Value) = function.call(table).map_err(fail)?;
        match (id, count) {
            (Value::Nil, Value::Nil) => Ok(None),
            (Value::String(id), Value::Integer(count)) => {
                let id = id.to_str().map_err(fail)?;
                let id = known
                    .iter()
                    .copied()
                    .find(|known| *known == &*id)
                    .ok_or_else(|| {
                        self.error(format!("makes `{id}`, which is not a known item"))
                    })?;
                match u32::try_from(count) {
                    Ok(count) if (1..=MAX_COUNT).contains(&i64::from(count)) => {
                        Ok(Some((id, count)))
                    }
                    _ => Err(self.error(format!("makes {count} of `{id}`, not 1 to {MAX_COUNT}"))),
                }
            }
            _ => Err(self.error("craft must return an item id and a whole count, or nothing")),
        }
    }
}

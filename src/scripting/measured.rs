//! Keeps one call of a library function from running for minutes. The work budget counts what the
//! interpreter does ([`super::Work`]), but a function of the runtime counts as one step however
//! long it takes: comparing a long text with another at each of its places never came to an end.
//!
//! What is left: a comparison (`<`) or a joining (`..`) of texts of many MiB takes milliseconds
//! and counts nothing by itself, only in a loop or a call.

use mlua::{Function, Lua, MultiValue, Table, Value};

use super::Work;

/// The functions that look for their second text in their first.
const SEARCHES: [&str; 5] = ["find", "match", "gmatch", "gsub", "split"];

/// How many pairs of letters a search may compare for one step.
const PAIRS_A_STEP: usize = 10_000;

/// Without a function to compare with, a sort of long texts would not count its comparisons.
const SORT: &str = "
local sort = table.sort
function table.sort(list, before)
  return sort(list, before or function(a, b) return a < b end)
end
";

/// The longest text `loadstring` takes, in bytes: that of a script (`game-mechanics/PACKS.md`).
/// The script memory does not count what the compiler needs.
pub(super) const LONGEST_SOURCE: usize = 256 * 1024;

/// Makes `lua`, before its globals become read-only, count long work of the library as `work`.
pub(super) fn measure(lua: &Lua, work: &Work) -> mlua::Result<()> {
    let string: Table = lua.globals().get("string")?;
    for name in SEARCHES {
        let search: Function = string.get(name)?;
        let work = work.clone();
        let counted = lua.create_function(move |_, given: MultiValue| {
            let length = |at| match given.get(at) {
                Some(Value::String(text)) => text.as_bytes().len(),
                _ => 0,
            };
            let steps = length(0).saturating_mul(length(1)) / PAIRS_A_STEP;
            work.spend(u32::try_from(steps).unwrap_or(u32::MAX))?;
            search.call::<MultiValue>(given)
        })?;
        string.raw_set(name, counted)?;
    }
    lua.load(SORT).set_name("sort").exec()
}

#[cfg(test)]
mod tests {
    use crate::scripting::{Script, Stop};

    // specification/PACKS.md, Scripts: a script that does too much is stopped. Each of these is
    // one call, which without a count goes on for as long as the script likes.
    #[test]
    fn one_call_that_works_for_long_is_stopped() {
        for call in [
            "string.find(string.rep('a', 80000), string.rep('a', 40000) .. 'b', 1, true)",
            "string.rep('a', 80000):match('[' .. string.rep('b', 40000) .. ']')",
            "string.gsub(string.rep('a', 80000), string.rep('a', 40000) .. 'b', '')",
            "string.gmatch(string.rep('a', 80000), string.rep('a', 40000) .. 'b')()",
            "string.split(string.rep('a', 80000), string.rep('a', 40000) .. 'b')",
            "local t = {} for i = 1, 20000 do t[i] = i * 7919 % 20011 end table.sort(t)",
        ] {
            let error = Script::load("slow", call).err();
            assert_eq!(
                error.map(|error| error.stop),
                Some(Stop::OutOfTime),
                "{call}"
            );
        }
    }

    #[test]
    fn what_is_counted_still_does_what_it_did() {
        let source = "
            local first, last = string.find('a lamp', 'l%a+')
            assert(first == 3 and last == 6)
            assert(('a.b'):find('.', 1, true) == 2 and not pcall(string.find))
            assert(('a=1'):match('(%a)=(%d)') == 'a')
            local text, count = ('aab'):gsub('a', 'c')
            assert(text == 'ccb' and count == 2)
            for word in ('one'):gmatch('%a+') do assert(word == 'one') end
            assert(#('a,b,c'):split(',') == 3 and #('a,b'):split() == 2)
            local list = { 3, 1, 2 }
            table.sort(list)
            assert(table.concat(list) == '123')
            table.sort(list, function(a, b) return a > b end)
            assert(table.concat(list) == '321')";
        assert_eq!(Script::load("honest", source).err(), None);
    }

    #[test]
    fn loadstring_takes_no_more_than_a_script_can_be_long() {
        // game-mechanics/PACKS.md: one script file is at most 256 KiB.
        let source = "assert(loadstring(string.rep(' ', 256 * 1024)))
            assert(not pcall(loadstring, string.rep(' ', 256 * 1024 + 1)))";
        assert_eq!(Script::load("long", source).err(), None);
    }
}

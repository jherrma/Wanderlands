//! A script gives the same result every time and on every computer (issue #1224): what would
//! differ is taken away or replaced before the script runs.
//!
//! - Random numbers, which the runtime starts from the clock, are gone, and so is what tells how
//!   much memory is in use, and `require`, which reads files of the computer.
//! - The functions of `math` that the runtime takes from the system are those of the `libm`
//!   crate instead, which works them out with basic operations alone, as the game tick does
//!   (`TOOLS.md`, Game tick and movement). `noise`, `lerp` and `map` are gone: the compiler of the
//!   runtime may round their steps differently on another processor.
//! - A text of a table or a function does not tell its address ([`TEXTS`]).
//!
//! What is left to the script: the order in which `pairs` gives a table whose keys are tables or
//! functions. The sign `^` is refused (`power_sign`).

use mlua::chunk::Compiler;
use mlua::{Lua, Table, Variadic};

use super::power_sign;

/// What is not there any more, in `math` and by itself.
const GONE: [(Option<&str>, &str); 8] = [
    (Some("math"), "random"),
    (Some("math"), "randomseed"),
    (Some("math"), "noise"),
    (Some("math"), "lerp"),
    (Some("math"), "map"),
    (None, "gcinfo"),
    (None, "collectgarbage"),
    (None, "require"),
];

/// A function of one number.
type OfOne = fn(f64) -> f64;

/// The functions of one number that come from `libm`.
const OF_ONE: [(&str, OfOne); 11] = [
    ("sin", libm::sin),
    ("cos", libm::cos),
    ("tan", libm::tan),
    ("asin", libm::asin),
    ("acos", libm::acos),
    ("atan", libm::atan),
    ("sinh", libm::sinh),
    ("cosh", libm::cosh),
    ("tanh", libm::tanh),
    ("exp", libm::exp),
    ("log10", libm::log10),
];

/// Run in every script's state before the script: a text of a table, a function or another thing
/// that has no text of its own tells its type, not where it lies in memory, which differs from one
/// start of the game to the next. A text in back quotes calls `string.format` as well.
const TEXTS: &str = r##"
local text_of, format, find = tostring, string.format, string.find
local type_of, choose, unpack_all = type, select, table.unpack
local with_address = { table = true, ["function"] = true, userdata = true, thread = true, buffer = true }

function tostring(...)
  if choose("#", ...) == 0 then
    return text_of()
  end
  local thing = ...
  local text = text_of(thing)
  if with_address[type_of(thing)] and find(text, "^.-: 0x%x+$") then
    return type_of(thing)
  end
  return text
end

local steady = tostring
function string.format(form, ...)
  local count, things = choose("#", ...), { ... }
  for i = 1, count do
    if with_address[type_of(things[i])] then
      things[i] = steady(things[i])
    end
  end
  return format(form, unpack_all(things, 1, count))
end
"##;

/// The logarithm of `number` to `base`, the natural one without a base.
fn log(number: f64, base: Option<f64>) -> f64 {
    match base {
        None => libm::log(number),
        Some(2.0) => libm::log2(number),
        Some(10.0) => libm::log10(number),
        Some(base) => libm::log(number) / libm::log(base),
    }
}

/// Makes `lua`, before its globals become read-only, give the same results everywhere.
pub(super) fn make_steady(lua: &Lua) -> mlua::Result<()> {
    let math: Table = lua.globals().get("math")?;
    // The compiler puts its own code in the place of calls of the functions it knows, and works
    // calls with fixed numbers out itself: not for those that are replaced here.
    let mut replaced: Vec<String> = vec!["tostring".to_owned()];
    for (library, name) in GONE {
        let full = library.map_or_else(|| name.to_owned(), |library| format!("{library}.{name}"));
        let message = format!(
            "{full} is not available: a script gives the same result every time and on every \
             computer"
        );
        let gone = lua.create_function(move |_, _: Variadic<mlua::Value>| -> mlua::Result<()> {
            Err(mlua::Error::runtime(&message))
        })?;
        match library {
            Some(_) => math.raw_set(name, gone)?,
            None => lua.globals().raw_set(name, gone)?,
        }
        replaced.push(full);
    }
    for (name, function) in OF_ONE {
        math.raw_set(
            name,
            lua.create_function(move |_, number: f64| Ok(function(number)))?,
        )?;
        replaced.push(format!("math.{name}"));
    }
    math.raw_set(
        "log",
        lua.create_function(|_, (number, base): (f64, Option<f64>)| Ok(log(number, base)))?,
    )?;
    math.raw_set(
        "atan2",
        lua.create_function(|_, (y, x): (f64, f64)| Ok(libm::atan2(y, x)))?,
    )?;
    math.raw_set(
        "pow",
        lua.create_function(|_, (base, to): (f64, f64)| Ok(libm::pow(base, to)))?,
    )?;
    replaced.extend(["math.log", "math.atan2", "math.pow"].map(str::to_owned));
    lua.set_compiler(Compiler::new().set_disabled_builtins(replaced));
    power_sign::refuse_in_loadstring(lua)?;
    lua.load(TEXTS).set_name("steady").exec()
}

#[cfg(test)]
mod tests {
    use crate::scripting::{Script, ScriptMemory, Stop};

    /// What the script `source` gives from its function `result`.
    fn given(source: &str) -> Result<String, crate::scripting::ScriptError> {
        let memory = ScriptMemory::new(64 * 1024 * 1024);
        let script = Script::load_within(&memory, "test", source, |_| Ok(()))?;
        script.call("result", ())
    }

    #[test]
    fn a_script_that_draws_a_random_number_is_reported_by_what_it_used() {
        // Issue #1224: reported with its name and what it used.
        for (used, call) in [
            ("math.random", "math.random()"),
            ("math.random", "local pick = math.random pick(1, 6)"),
            ("math.randomseed", "math.randomseed(1)"),
            ("math.noise", "math.noise(1.5)"),
            ("math.lerp", "math.lerp(1, 2, 0.5)"),
            ("collectgarbage", "collectgarbage('count')"),
        ] {
            let error = Script::load("dice", call).err();
            let named = error.as_ref().is_some_and(|error| {
                error.script == "dice" && error.stop == Stop::Error && error.message.contains(used)
            });
            assert!(named, "{call}: {error:?}");
        }
    }

    #[test]
    fn the_functions_of_math_are_those_that_are_the_same_on_every_computer() {
        // Issue #1224. Fixed numbers, which the compiler could work out, and others.
        let expected = [
            libm::sin(1.0e5),
            libm::exp(1.3),
            libm::pow(1.7, 2.3),
            libm::atan2(0.3, -2.0),
            libm::log(7.0) / libm::log(3.0),
        ]
        .map(|number| format!("{number:?}"))
        .join(" ");
        for (sin, two) in [("1e5", "1.7"), ("tonumber('1e5')", "tonumber('1.7')")] {
            let source = format!(
                "function result() local s = {{}} for _, n in {{ math.sin({sin}), math.exp(1.3), \
                 math.pow({two}, 2.3), math.atan2(0.3, -2), math.log(7, 3) }} do \
                 s[#s + 1] = string.format('%.17g', n) end return table.concat(s, ' ') end"
            );
            let given = given(&source).map(|text| {
                let numbers = text.split(' ').filter_map(|n| n.parse::<f64>().ok());
                numbers
                    .map(|number| format!("{number:?}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            assert_eq!(given, Ok(expected.clone()), "sin({sin})");
        }
    }

    #[test]
    fn a_text_of_a_thing_without_one_does_not_tell_where_it_lies_in_memory() {
        // Issue #1224.
        let source = "function result() local t, f = {}, function() end \
             local named = setmetatable({}, { __tostring = function() return 'a ruby' end }) \
             return tostring(t) .. ' ' .. `{f} {named}` .. ' ' .. ('%*'):format(t) .. ' ' .. \
             tostring(1.5) .. ' ' .. tostring(nil) .. ' ' .. string.format('%d %*', 3, true) end";
        assert_eq!(
            given(source),
            Ok("table function a ruby table 1.5 nil 3 true".to_owned())
        );
    }
}

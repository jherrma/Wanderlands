-- An example mod (issue 777). Put a file like this in the `mods` folder of the
-- game's data folder and the game loads it when it starts: nothing of it is
-- compiled into the game.
--
-- A mod adds items, blocks and crafting recipes. Its ids are in a namespace of
-- its own (never `wanderlands`), it cannot define an id that already exists,
-- and a recipe it adds is only tried when no recipe of the base game matches,
-- so it can never replace one.

item { id = "ruby_mod:ruby" }

-- A block of the block table: how hard it is (in steps of 0.1), the tool that
-- breaks it faster than the hand, and what it drops (itself, unless it says).
block {
  id = "ruby_mod:ruby_block", tool = "pickaxe", hardness = 3.0,
  texture = "ruby_mod:block/ruby_block",
}

-- A cobblestone above a stick makes two rubies.
recipe {
  pattern = { "C", "S" },
  keys = { C = "wanderlands:cobblestone", S = "wanderlands:stick" },
  output = "ruby_mod:ruby", count = 2,
}

-- Nine rubies make a ruby block.
recipe {
  pattern = { "RRR", "RRR", "RRR" },
  keys = { R = "ruby_mod:ruby" },
  output = "ruby_mod:ruby_block",
}

-- Tries to take over the workbench recipe: the base game's recipe still wins.
recipe {
  pattern = { "PP", "PP" },
  keys = { P = "wanderlands:planks" },
  output = "ruby_mod:ruby", count = 9,
}

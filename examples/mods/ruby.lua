-- An example mod (issue 777). Put a file like this in the `mods` folder of the
-- game's data folder and the game loads it when it starts: nothing of it is
-- compiled into the game.
--
-- A mod adds items, blocks and crafting recipes. Its ids are in a namespace of
-- its own (never `wanderlands`) and it cannot define an id that already exists.
-- An id is `namespace:kind:descriptor`: a block is `ruby_mod:block:...`, the
-- item that places it `ruby_mod:item:...` and a recipe `ruby_mod:recipe:...`
-- (game-mechanics/BLOCKS.md, Ids).
-- A recipe that would match the same grid as another recipe is an error, and
-- neither of the two is used, unless it says which recipe of the base game it
-- replaces (`replaces`).

-- An item may say which picture it shows, by the name of a texture (a mod cannot
-- bring files of its own yet, so this one borrows the diamond's), what it is
-- called, whether it is food or fuel and how much a hit with it hurts. The base
-- game's items (data/scripts/core/items.lua) use every field.
item { id = "ruby_mod:item:ruby", picture = "wanderlands:item/diamond" }

-- A block of the block table: how hard it is (in steps of 0.1), the tool that
-- breaks it faster than the hand, what it drops (itself, unless it says) and
-- which material it sounds like. Its item shows its side.
block {
  id = "ruby_mod:block:ruby_block", tool = "pickaxe", hardness = 3.0, sound = "stone",
  texture = "ruby_mod:block/ruby_block",
}

-- A cobblestone above a stick makes two rubies.
recipe {
  id = "ruby_mod:recipe:ruby",
  pattern = { "C", "S" },
  keys = { C = "wanderlands:item:cobblestone", S = "wanderlands:item:stick" },
  output = "ruby_mod:item:ruby", count = 2,
}

-- Nine rubies make a ruby block.
recipe {
  id = "ruby_mod:recipe:ruby_block",
  pattern = { "RRR", "RRR", "RRR" },
  keys = { R = "ruby_mod:item:ruby" },
  output = "ruby_mod:item:ruby_block",
}

-- Replaces the base game's bonemeal recipe: one bone gives two bonemeal.
recipe {
  id = "ruby_mod:recipe:more_bonemeal", replaces = "wanderlands:recipe:bonemeal",
  pattern = { "B" },
  keys = { B = "wanderlands:item:bone" },
  output = "wanderlands:item:bonemeal", count = 2,
}

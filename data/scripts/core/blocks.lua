-- The blocks of the block table: dirt, the grass block, tilled dirt, sand and
-- gravel (game-mechanics/BLOCKS.md). Hardness is in whole tenths from
-- game-mechanics/BREAKING-TIMES.md; `tool` is the tool class that breaks the
-- block faster than the hand.

block {
  id = "wanderlands:dirt", tool = "shovel", hardness = 0.5,
  texture = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:grass_block", tool = "shovel", hardness = 0.6,
  drop = "wanderlands:dirt",
  texture = "wanderlands:block/grass_block",
  side = "wanderlands:block/grass_block_side",
  bottom = "wanderlands:block/dirt",
}

-- Made only with a hoe, so it is not placed from an item.
block {
  id = "wanderlands:tilled_dirt", tool = "shovel", hardness = 0.5,
  placeable = false, drop = "wanderlands:dirt",
  texture = "wanderlands:block/tilled_dirt",
  side = "wanderlands:block/dirt",
  bottom = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:sand", tool = "shovel", hardness = 0.5, falls = true,
  texture = "wanderlands:block/sand",
}

block {
  id = "wanderlands:gravel", tool = "shovel", hardness = 0.6, falls = true,
  texture = "wanderlands:block/gravel",
}

-- The blocks of the stone family: stone, cobblestone, the five ores and obsidian
-- (game-mechanics/BLOCKS.md, Blocks: drops and tools). `needs` says which pickaxe
-- gives the drop. An ore leaves `placeable` out: the game spec leaves it open.
stone { id = "wanderlands:stone", drop = "wanderlands:cobblestone", needs = "any_pickaxe",
        hardness = 1.5, placeable = true }
stone { id = "wanderlands:cobblestone", drop = "wanderlands:cobblestone", needs = "any_pickaxe",
        hardness = 2.0, placeable = true }
stone { id = "wanderlands:coal_ore", drop = "wanderlands:coal", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:copper_ore", drop = "wanderlands:raw_copper", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:iron_ore", drop = "wanderlands:raw_iron", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:gold_ore", drop = "wanderlands:raw_gold",
        needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:diamond_ore", drop = "wanderlands:diamond",
        needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:obsidian", drop = "wanderlands:obsidian", needs = "diamond_pickaxe",
        hardness = 50, placeable = true }

-- The blocks of the block table: dirt, the grass block, tilled dirt, sand and
-- gravel (game-mechanics/BLOCKS.md). Hardness is in whole tenths from
-- game-mechanics/BREAKING-TIMES.md; `tool` is the tool class that breaks the
-- block faster than the hand.

block {
  id = "wanderlands:block:dirt", tool = "shovel", hardness = 0.5,
  texture = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:block:grass_block", tool = "shovel", hardness = 0.6,
  drop = "wanderlands:item:dirt",
  texture = "wanderlands:block/grass_block",
  side = "wanderlands:block/grass_block_side",
  bottom = "wanderlands:block/dirt",
}

-- Made only with a hoe, so it is not placed from an item.
block {
  id = "wanderlands:block:tilled_dirt", tool = "shovel", hardness = 0.5,
  placeable = false, drop = "wanderlands:item:dirt",
  texture = "wanderlands:block/tilled_dirt",
  side = "wanderlands:block/tilled_dirt_side",
  bottom = "wanderlands:block/tilled_dirt_side",
}

block {
  id = "wanderlands:block:sand", tool = "shovel", hardness = 0.5, falls = true,
  texture = "wanderlands:block/sand",
}

block {
  id = "wanderlands:block:gravel", tool = "shovel", hardness = 0.6, falls = true,
  texture = "wanderlands:block/gravel",
}

-- The blocks of the stone family: stone, cobblestone, the five ores and obsidian
-- (game-mechanics/BLOCKS.md, Blocks: drops and tools). `needs` says which pickaxe
-- gives the drop. An ore leaves `placeable` out: the game spec leaves it open.
stone { id = "wanderlands:block:stone", drop = "wanderlands:item:cobblestone", needs = "any_pickaxe",
        hardness = 1.5, placeable = true }
stone { id = "wanderlands:block:cobblestone", drop = "wanderlands:item:cobblestone", needs = "any_pickaxe",
        hardness = 2.0, placeable = true }
stone { id = "wanderlands:block:coal_ore", drop = "wanderlands:item:coal", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:block:copper_ore", drop = "wanderlands:item:raw_copper", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:block:iron_ore", drop = "wanderlands:item:raw_iron", needs = "any_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:block:gold_ore", drop = "wanderlands:item:raw_gold",
        needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:block:diamond_ore", drop = "wanderlands:item:diamond",
        needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
stone { id = "wanderlands:block:obsidian", drop = "wanderlands:item:obsidian", needs = "diamond_pickaxe",
        hardness = 50, placeable = true }

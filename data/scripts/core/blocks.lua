-- The blocks of the base game (game-mechanics/BLOCKS.md). A mod defines its
-- blocks with `block` and `stone`. Hardness is in whole tenths from
-- game-mechanics/BREAKING-TIMES.md; `tool` is the tool class that breaks the
-- block faster than the hand. Every block may also say:
--
-- sound           the material it sounds like (game-mechanics/SOUND.md, Block
--                 materials); else it makes no sound
-- light           the light level it gives (game-mechanics/LIGHT.md, Light
--                 sources)
-- light_when_lit  the light level it gives only while its state `lit` is yes
-- survives_blast  true for one the cackler's blast leaves whole
--                 (specification/MOBS.md, The cackler's blast)
-- flammable       for one that burns: `spread`, how readily fire spreads to it,
--                 and `burn`, how fast it burns down (game-mechanics/FIRE.md,
--                 the table of flammable blocks)
--
-- One made with `block` may also say:
--
-- rare_drop       what it now and then gives instead of its drop: one `item`, with a
--                 chance of 1 in `one_in`

block {
  id = "wanderlands:block:dirt", tool = "shovel", hardness = 0.5, sound = "earth",
  texture = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:block:grass_block", tool = "shovel", hardness = 0.6, sound = "grass",
  drop = "wanderlands:item:dirt",
  texture = "wanderlands:block/grass_block",
  side = "wanderlands:block/grass_block_side",
  bottom = "wanderlands:block/dirt",
}

-- Made only with a hoe, so it is not placed from an item.
block {
  id = "wanderlands:block:tilled_dirt", tool = "shovel", hardness = 0.5, sound = "earth",
  placeable = false, drop = "wanderlands:item:dirt",
  texture = "wanderlands:block/tilled_dirt",
  side = "wanderlands:block/tilled_dirt_side",
  bottom = "wanderlands:block/tilled_dirt_side",
}

block {
  id = "wanderlands:block:sand", tool = "shovel", hardness = 0.5, falls = true, sound = "sand",
  texture = "wanderlands:block/sand",
}

block {
  id = "wanderlands:block:gravel", tool = "shovel", hardness = 0.6, falls = true, sound = "gravel",
  rare_drop = { item = "wanderlands:item:flint", one_in = 10 },
  texture = "wanderlands:block/gravel",
}

-- Its own faces: a work surface on top, a bench with a hammer on the sides,
-- plain oak planks below.
block {
  id = "wanderlands:block:workbench", tool = "axe", hardness = 2.5, sound = "planks",
  flammable = { spread = 5, burn = 20 },
  texture = "wanderlands:block/workbench_top",
  side = "wanderlands:block/workbench_side",
  bottom = "wanderlands:block/oak_planks",
}

-- The blocks of the stone family: stone, cobblestone, the five ores and obsidian
-- (game-mechanics/BLOCKS.md, Blocks: drops and tools). `needs` says which pickaxe
-- gives the drop. An ore leaves `placeable` out: the game spec leaves it open.
local function rock(about)
  about.sound = "stone"
  stone(about)
end
rock { id = "wanderlands:block:stone", drop = "wanderlands:item:cobblestone", needs = "any_pickaxe",
       hardness = 1.5, placeable = true }
rock { id = "wanderlands:block:cobblestone", drop = "wanderlands:item:cobblestone", needs = "any_pickaxe",
       hardness = 2.0, placeable = true }
rock { id = "wanderlands:block:coal_ore", drop = "wanderlands:item:coal", needs = "any_pickaxe", hardness = 3.0 }
rock { id = "wanderlands:block:copper_ore", drop = "wanderlands:item:raw_copper", needs = "any_pickaxe", hardness = 3.0 }
rock { id = "wanderlands:block:iron_ore", drop = "wanderlands:item:raw_iron", needs = "any_pickaxe", hardness = 3.0 }
rock { id = "wanderlands:block:gold_ore", drop = "wanderlands:item:raw_gold",
       needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
rock { id = "wanderlands:block:diamond_ore", drop = "wanderlands:item:diamond",
       needs = "iron_gold_or_diamond_pickaxe", hardness = 3.0 }
rock { id = "wanderlands:block:obsidian", drop = "wanderlands:item:obsidian", needs = "diamond_pickaxe",
       hardness = 50, placeable = true, survives_blast = true }

-- The blocks whose shape and behaviour are still in the game's own code: what
-- every block may say (above), and nothing else.
local function built_in(name, about)
  about.id = "wanderlands:block:" .. name
  properties(about)
end
built_in("bedrock", { sound = "stone", survives_blast = true })
built_in("snow", { sound = "snow" })
built_in("snow_block", { sound = "snow" })
built_in("log", { sound = "log", flammable = { spread = 5, burn = 5 } })
built_in("leaves", { sound = "plant", flammable = { spread = 30, burn = 60 } })
built_in("sapling", { sound = "plant", flammable = { spread = 60, burn = 100 } })
built_in("planks", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("wooden_stairs", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("stone_stairs", { sound = "stone" })
built_in("furnace", { sound = "stone", light_when_lit = 13 })
built_in("chest", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("torch", { sound = "planks", light = 14 })
built_in("bed", { sound = "cloth", flammable = { spread = 30, burn = 60 } })
built_in("wooden_door", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("fence", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("fence_gate", { sound = "planks", flammable = { spread = 5, burn = 20 } })
built_in("glass", { sound = "glass" })
built_in("glass_pane", { sound = "glass" })
built_in("fire", { light = 15 })
for _, plant in ipairs({
  "grass", "high_grass", "potato_crop", "carrot_crop", "wheat_crop",
  "dandelion", "poppy", "azure_bluet", "red_tulip", "orange_tulip",
  "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
}) do
  built_in(plant, { sound = "plant", flammable = { spread = 60, burn = 100 } })
end
properties { id = "wanderlands:fluid:lava", light = 15, survives_blast = true }

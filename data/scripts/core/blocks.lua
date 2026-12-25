-- The blocks of the base game (game-mechanics/BLOCKS.md). A mod defines its
-- blocks with `block` and `stone`. Every block may say:
--
-- hardness        how hard it is to break, in steps of 0.1 (game-mechanics/
--                 BREAKING-TIMES.md; breaking.lua makes the times of it); one that
--                 says none is never broken
-- tool            the tool class that breaks it faster than the hand
-- needs           the tool it takes to collect it: anything else breaks it more slowly
--                 and gets nothing. A tool class, or { class = ..., materials = { ... } }
-- drop            the item it gives, one of it; else its own item
-- rare_drop       what it now and then gives instead of its drop: one `item`, with a
--                 chance of 1 in `one_in`
-- drops           a list of all it gives, for one that gives more than that, or nothing
--                 (game-mechanics/BLOCKS.md, Blocks: drops and tools). See below
-- states          its states that are numbers, each with the least and the most; the
--                 least holds for a block that does not say
-- felled          for one that comes down with those of its kind joined to it face to
--                 face, as the logs of a tree do (specification/BLOCKS.md, Felling a
--                 tree): the `state` that is yes for one that does, the `tool` class it
--                 takes, and how much longer `each` further one makes it, in times of
--                 one. `ducking = true` if they do so also while the player ducks,
--                 `lower = true` if those lower than the broken one do too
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
-- An entry of `drops` may say:
--
-- item            else the block's own
-- count           how many, else one: a number, { least, most } with each as likely, or
--                 the name of a number state that says it
-- one_in          given for one of so many blocks
-- chance          given with this chance, as a part of 1
-- to              given only to this tool, written as `needs`
-- when            given only when these number states are these numbers
-- otherwise       true for one given only when nothing before it in the list is
-- tree_type       true for an item that has the tree type of the block
--
-- One draw of random bits decides every chance and count of a block, unless its list says
-- `apart = true`: then each has a draw of its own.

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
-- (game-mechanics/BLOCKS.md, Blocks: drops and tools). A pickaxe is faster on them
-- all. An ore leaves `placeable` out: the game spec leaves it open.
local PICKAXE = "pickaxe"
local STRONG_PICKAXE = { class = "pickaxe", materials = { "iron", "gold", "diamond" } }
local DIAMOND_PICKAXE = { class = "pickaxe", materials = { "diamond" } }
local function rock(about)
  about.sound = "stone"
  stone(about)
end
rock { id = "wanderlands:block:stone", drop = "wanderlands:item:cobblestone", needs = PICKAXE,
       hardness = 1.5, placeable = true }
rock { id = "wanderlands:block:cobblestone", drop = "wanderlands:item:cobblestone", needs = PICKAXE,
       hardness = 2.0, placeable = true }
rock { id = "wanderlands:block:coal_ore", drop = "wanderlands:item:coal", needs = PICKAXE, hardness = 3.0 }
rock { id = "wanderlands:block:copper_ore", drop = "wanderlands:item:raw_copper", needs = PICKAXE, hardness = 3.0 }
rock { id = "wanderlands:block:iron_ore", drop = "wanderlands:item:raw_iron", needs = PICKAXE, hardness = 3.0 }
rock { id = "wanderlands:block:gold_ore", drop = "wanderlands:item:raw_gold",
       needs = STRONG_PICKAXE, hardness = 3.0 }
rock { id = "wanderlands:block:diamond_ore", drop = "wanderlands:item:diamond",
       needs = STRONG_PICKAXE, hardness = 3.0 }
rock { id = "wanderlands:block:obsidian", drop = "wanderlands:item:obsidian", needs = DIAMOND_PICKAXE,
       hardness = 50, placeable = true, survives_blast = true }

-- The blocks whose shape and behaviour are still in the game's own code: what
-- every block may say (above), and nothing else.
local function built_in(name, about)
  about.id = "wanderlands:block:" .. name
  properties(about)
end

-- What a block gives that gives itself with its tree type, and one that gives nothing.
local ITSELF_OF_ITS_TREE = { { tree_type = true } }
local NOTHING = {}

local function wooden(name, burn, about)
  about.sound = about.sound or "planks"
  about.tool = "axe"
  about.flammable = { spread = 5, burn = burn }
  built_in(name, about)
end

built_in("bedrock", { sound = "stone", survives_blast = true })
-- Snow breaks at once: its hardness in the game spec, 0.1, does not set its time.
built_in("snow", {
  sound = "snow", hardness = 0, needs = "shovel",
  states = { layers = { 1, 8 } },
  drops = { { item = "wanderlands:item:snowball", count = "layers" } },
})
built_in("snow_block", {
  sound = "snow", hardness = 0.2, tool = "shovel", needs = "shovel",
  drops = { { item = "wanderlands:item:snowball", count = 9 } },
})
wooden("log", 5, {
  sound = "log", hardness = 2, drops = ITSELF_OF_ITS_TREE,
  felled = { state = "grown", tool = "axe", each = 0.5 },
})
-- No tool is faster on leaves, but only the scissors get something. Leaves that decay
-- give the same (game-mechanics/MISC.md, Trees: leaves and saplings).
built_in("leaves", {
  sound = "plant", hardness = 0.2, flammable = { spread = 30, burn = 60 },
  drops = {
    apart = true,
    { item = "wanderlands:item:sapling", tree_type = true, one_in = 20, to = "scissors" },
    { item = "wanderlands:item:stick", count = { 1, 2 }, one_in = 50, to = "scissors" },
  },
})
wooden("planks", 20, { hardness = 2, drops = ITSELF_OF_ITS_TREE })
wooden("wooden_stairs", 20, { hardness = 2, drops = ITSELF_OF_ITS_TREE })
built_in("stone_stairs", { sound = "stone", hardness = 1.5, tool = "pickaxe", needs = "pickaxe" })
built_in("furnace", { sound = "stone", hardness = 3.5, tool = "pickaxe", light_when_lit = 13 })
wooden("chest", 20, { hardness = 2.5 })
built_in("torch", { sound = "planks", hardness = 0, light = 14 })
built_in("bed", { sound = "cloth", hardness = 0.2, flammable = { spread = 30, burn = 60 } })
wooden("wooden_door", 20, { hardness = 3 })
wooden("fence", 20, { hardness = 2 })
wooden("fence_gate", 20, { hardness = 2 })
built_in("glass", { sound = "glass", hardness = 0.3, drops = NOTHING })
built_in("glass_pane", { sound = "glass" })
-- Hitting a fire puts it out (specification/FIRE.md, How fire goes out).
built_in("fire", { light = 15, hardness = 0, drops = NOTHING })

-- The small plants. All break at once, with anything.
local function plant(name, about)
  about.sound = "plant"
  about.hardness = 0
  about.flammable = { spread = 60, burn = 100 }
  built_in(name, about)
end
plant("sapling", { drops = ITSELF_OF_ITS_TREE })
plant("grass", { drops = NOTHING })
plant("high_grass", { drops = { { item = "wanderlands:item:wheat_seeds", chance = 1 / 2 } } })
for _, flower in ipairs({
  "dandelion", "poppy", "azure_bluet", "red_tulip", "orange_tulip",
  "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
}) do
  plant(flower, {})
end

-- The crops, grown at the last growth stage (game-mechanics/CROPS.md, Crops).
local STAGES, GROWN = { growth_stage = { 0, 7 } }, { growth_stage = 7 }
plant("potato_crop", {
  states = STAGES,
  drops = { { item = "wanderlands:item:potato", count = { 3, 4 }, when = GROWN } },
})
plant("carrot_crop", {
  states = STAGES,
  drops = { { item = "wanderlands:item:carrot", count = { 3, 4 }, when = GROWN } },
})
plant("wheat_crop", {
  states = STAGES,
  drops = {
    { item = "wanderlands:item:wheat_seeds", count = { 2, 3 }, when = GROWN },
    { item = "wanderlands:item:wheat", count = { 2, 3 }, when = GROWN },
    { item = "wanderlands:item:wheat_seeds", otherwise = true },
  },
})

properties { id = "wanderlands:fluid:lava", light = 15, survives_blast = true }

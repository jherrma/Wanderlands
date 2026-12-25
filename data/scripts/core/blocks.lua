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
-- What it stands on, what gives way to it and what passes through it
-- (game-mechanics/BLOCKS.md, Blocks: properties). One that says nothing of this is a
-- solid block that lets nothing pass and stays where it is:
--
-- solid           false for one that bodies pass through
-- opaque          false for one that lets light pass
-- opaque_when     the numbers of its number states with which it lets none pass, for one
--                 that otherwise does
-- dims            how many more levels light drops passing through it than through air
--                 (game-mechanics/LIGHT.md)
-- see_through     true for one that shows what lies behind it
-- placeable       whether the player can place it. A `block` can be placed unless it says
--                 false; any other only if it says true. One that says nothing is open in
--                 the game spec
-- replaceable     true for one whose place another block takes: one that is placed there or
--                 falls there, lava, and a tree that grows
-- stops_trees     true for a replaceable one that a growing tree leaves where it is
-- stands_on       what it takes to place it: "solid" for a solid block under it, or a list
--                 of the blocks it stands on, which may also say `solid = true` for every
--                 solid block, `except`, a list of those that will not do, and
--                 `sides = true` for one that is set on the sides of a block too. Its
--                 state `facing` then says which side: `up` for the top
-- breaks_with_support  true for one that breaks when what it stands on goes away
-- swept_away      true for one that flowing water takes away (specification/FLUIDS.md;
--                 fluids.lua)
-- breaks_in_water true for one that breaks into its item where it is placed into water
-- breaks_falling  true for one that a falling block breaks on, in place of landing on it
--                 (specification/FALLING-BLOCKS.md; falling.lua)
-- space_over      how many blocks high the space over it is, up to 4, in which nothing
--                 solid is placed and no tree grows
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

-- One that lets light pass and shows what lies behind it.
local function clear(about)
  about.opaque = false
  about.see_through = true
  return about
end

-- What a door and a bed stand on: a solid block, but no door, of which only the thin panel
-- is solid.
local SOLID_BUT_NO_DOOR = { solid = true, except = { "wanderlands:block:wooden_door" } }

local function wooden(name, burn, about)
  about.sound = about.sound or "planks"
  about.tool = "axe"
  about.flammable = { spread = 5, burn = burn }
  built_in(name, about)
end

-- What is never broken. Nothing is drawn of air; a cloud lies only in the sky and is only
-- drawn.
built_in("air", {
  solid = false, opaque = false, replaceable = true, swept_away = true, survives_blast = true,
})
built_in("bedrock", { sound = "stone", placeable = false, survives_blast = true })
built_in("cloud", { solid = false, placeable = false, survives_blast = true })
-- Snow breaks at once: its hardness in the game spec, 0.1, does not set its time. Whether
-- it is solid is open there; here bodies pass through it. Of eight layers it is as high as
-- a full block and lets no light pass.
built_in("snow", clear {
  sound = "snow", hardness = 0, needs = "shovel",
  solid = false, placeable = true, stands_on = "solid",
  states = { layers = { 1, 8 } },
  opaque_when = { layers = 8 },
  drops = { { item = "wanderlands:item:snowball", count = "layers" } },
})
built_in("snow_block", {
  placeable = true,
  sound = "snow", hardness = 0.2, tool = "shovel", needs = "shovel",
  drops = { { item = "wanderlands:item:snowball", count = 9 } },
})
wooden("log", 5, {
  placeable = true,
  sound = "log", hardness = 2, drops = ITSELF_OF_ITS_TREE,
  felled = { state = "grown", tool = "axe", each = 0.5 },
})
-- No tool is faster on leaves, but only the scissors get something. Leaves that decay
-- give the same (game-mechanics/MISC.md, Trees: leaves and saplings). How a player gets
-- them as an item is open, so they are not placed yet.
built_in("leaves", clear {
  dims = 1,
  sound = "plant", hardness = 0.2, flammable = { spread = 30, burn = 60 },
  drops = {
    apart = true,
    { item = "wanderlands:item:sapling", tree_type = true, one_in = 20, to = "scissors" },
    { item = "wanderlands:item:stick", count = { 1, 2 }, one_in = 50, to = "scissors" },
  },
})
wooden("planks", 20, { placeable = true, hardness = 2, drops = ITSELF_OF_ITS_TREE })
-- Stairs and the chest leave a part of their square open to sight, but let no light pass.
-- Stairs cannot be placed yet.
wooden("wooden_stairs", 20, { see_through = true, hardness = 2, drops = ITSELF_OF_ITS_TREE })
built_in("stone_stairs", {
  sound = "stone", hardness = 1.5, tool = "pickaxe", needs = "pickaxe", see_through = true,
})
built_in("furnace", {
  sound = "stone", hardness = 3.5, tool = "pickaxe", light_when_lit = 13, placeable = true,
})
wooden("chest", 20, { see_through = true, placeable = true, hardness = 2.5 })
built_in("torch", clear {
  sound = "planks", hardness = 0, light = 14, solid = false, placeable = true,
  stands_on = { solid = true, sides = true }, breaks_with_support = true,
  swept_away = true, breaks_in_water = true, breaks_falling = true,
})
-- A bed stays when the block under it goes away. The space over it is for the player who
-- returns there (specification/BLOCKS.md, Space over a bed).
built_in("bed", clear {
  sound = "cloth", hardness = 0.2, flammable = { spread = 30, burn = 60 }, placeable = true,
  dims = 1, stands_on = SOLID_BUT_NO_DOOR, space_over = 2, breaks_falling = true,
})
wooden("wooden_door", 20, clear {
  hardness = 3, placeable = true,
  dims = 4, stands_on = SOLID_BUT_NO_DOOR, breaks_with_support = true,
})
wooden("fence", 20, clear { hardness = 2, placeable = true })
wooden("fence_gate", 20, clear { hardness = 2, placeable = true })
built_in("glass", clear { sound = "glass", hardness = 0.3, placeable = true, drops = NOTHING })
-- Not in the game yet.
built_in("glass_pane", { sound = "glass" })
-- Hitting a fire puts it out (specification/FIRE.md, How fire goes out), and so does a
-- block that takes its place. Whether it lets light of others pass is open.
built_in("fire", {
  light = 15, hardness = 0, drops = NOTHING,
  solid = false, replaceable = true, stops_trees = true, swept_away = true,
})

-- The small plants. All break at once, with anything, and none stops a body or light. Each
-- needs the ground it stands on.
local GRASS_BLOCK = "wanderlands:block:grass_block"
local DIRT = "wanderlands:block:dirt"
local TILLED_DIRT = "wanderlands:block:tilled_dirt"
local function plant(name, about)
  about.sound = "plant"
  about.hardness = 0
  about.flammable = { spread = 60, burn = 100 }
  about.solid = false
  about.breaks_with_support = true
  about.swept_away = true
  about.breaks_falling = true
  built_in(name, clear(about))
end
plant("sapling", {
  placeable = true, stands_on = { GRASS_BLOCK, DIRT }, drops = ITSELF_OF_ITS_TREE,
})
-- Whether the player can place grass and high grass is open in the game spec.
plant("grass", { replaceable = true, stands_on = { GRASS_BLOCK }, drops = NOTHING })
plant("high_grass", {
  replaceable = true, stands_on = { GRASS_BLOCK },
  drops = { { item = "wanderlands:item:wheat_seeds", chance = 1 / 2 } },
})
for _, flower in ipairs({
  "dandelion", "poppy", "azure_bluet", "red_tulip", "orange_tulip",
  "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
}) do
  plant(flower, { placeable = true, stands_on = { GRASS_BLOCK, DIRT, TILLED_DIRT } })
end

-- The crops, grown at the last growth stage (game-mechanics/CROPS.md, Crops). They are
-- planted from what they give, never placed as a block. Whether they are replaceable is open:
-- here they are not, so that a misplaced block destroys no field.
local STAGES, GROWN = { growth_stage = { 0, 7 } }, { growth_stage = 7 }
plant("potato_crop", {
  placeable = false, stands_on = { TILLED_DIRT },
  states = STAGES,
  drops = { { item = "wanderlands:item:potato", count = { 3, 4 }, when = GROWN } },
})
plant("carrot_crop", {
  placeable = false, stands_on = { TILLED_DIRT },
  states = STAGES,
  drops = { { item = "wanderlands:item:carrot", count = { 3, 4 }, when = GROWN } },
})
plant("wheat_crop", {
  placeable = false, stands_on = { TILLED_DIRT },
  states = STAGES,
  drops = {
    { item = "wanderlands:item:wheat_seeds", count = { 2, 3 }, when = GROWN },
    { item = "wanderlands:item:wheat", count = { 2, 3 }, when = GROWN },
    { item = "wanderlands:item:wheat_seeds", otherwise = true },
  },
})

-- The fluids. Whether lava is replaceable and lets light pass is open.
properties(clear {
  id = "wanderlands:fluid:water", survives_blast = true,
  solid = false, dims = 1, replaceable = true,
})
properties { id = "wanderlands:fluid:lava", light = 15, survives_blast = true, solid = false }

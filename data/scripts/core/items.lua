-- The items of the base game (specification/ITEMS.md), in the order the item
-- list shows them: the items of blocks first. A mod defines its items the same
-- way. An item is an id and what is known about it, all of it optional:
--
-- name       what the player reads; else the descriptor of the id
-- picture    the logical name of the picture a slot shows; else a side of the
--            block it stands for, or its name if it has none
-- food       what eating it does: { hunger = points, can_poison = true }
-- fuel       how long it burns in the furnace, in ticks
-- tool       which tool it is: { class = ..., material = ..., uses = ... };
--            it lasts the uses of its material unless it says its own
-- damage     the health points a hit with it takes; else that of its tool
--            material and class, or of the hand
-- stacks     false for one that takes a slot for each item; a tool never stacks
-- emptied    the item a recipe leaves of it when it takes what it holds
-- takes_fluid  true for one with which the player points at still water and lava,
--            not through the water; what it does there is in using.lua
-- states     { "tree_type" } for one that has a tree type; its name and its
--            picture may then be a table with one for each tree type

local function id_of(name)
  return "wanderlands:item:" .. name
end

-- Defines the item `name`, which shows the picture of the same name.
local function define(name, about)
  about = about or {}
  about.id = id_of(name)
  about.picture = about.picture or "wanderlands:item/" .. name
  item(about)
end

-- Defines the item `name` with a tree type. It is called after its tree and
-- `part`, or as `names` says for a tree type, and shows one picture for each.
local function define_of_trees(name, part, about, names)
  about = about or {}
  about.states = { "tree_type" }
  about.name, about.picture = {}, {}
  for _, tree in ipairs({ "oak", "birch", "beech", "pine" }) do
    about.name[tree] = names and names[tree] or tree .. " " .. part
    about.picture[tree] = "wanderlands:item/" .. tree .. "_" .. name
  end
  define(name, about)
end

-- The tool materials: how much faster than the hand they break a block, how
-- many uses they last and the health points a hit takes, by the class of the
-- tool (game-mechanics/BREAKING-TIMES.md, Hardness and tool speed;
-- game-mechanics/TOOLS-AND-WEAPONS.md, Wear and Hitting creatures).
tool_material { name = "wood", speed = 2, uses = 59,
                damage = { sword = 4, axe = 7, pickaxe = 2, shovel = 2.5, hoe = 1 } }
tool_material { name = "stone", speed = 4, uses = 131,
                damage = { sword = 5, axe = 9, pickaxe = 3, shovel = 3.5, hoe = 1 } }
tool_material { name = "copper", speed = 5, uses = 190,
                damage = { sword = 5, axe = 9, pickaxe = 3, shovel = 3.5, hoe = 1 } }
tool_material { name = "iron", speed = 6, uses = 250,
                damage = { sword = 6, axe = 9, pickaxe = 4, shovel = 4.5, hoe = 1 } }
tool_material { name = "gold", speed = 12, uses = 32,
                damage = { sword = 4, axe = 7, pickaxe = 2, shovel = 2.5, hoe = 1 } }
tool_material { name = "diamond", speed = 8, uses = 1561,
                damage = { sword = 7, axe = 9, pickaxe = 5, shovel = 5.5, hoe = 1 } }

-- How long the fuels burn, in ticks (game-mechanics/FURNACE.md, Fuel).
local COAL, WOODEN_BLOCK, WOODEN_THING, SMALL_WOOD = 1600, 300, 200, 100

-- The items of blocks.
for _, name in ipairs({
  "dirt", "grass_block", "sand", "gravel", "stone", "cobblestone",
  "coal_ore", "copper_ore", "iron_ore", "gold_ore", "diamond_ore", "obsidian",
  "snow", "snow_block",
}) do
  define(name)
end
define_of_trees("log", "log", { fuel = WOODEN_BLOCK })
define_of_trees("leaves", "leaves", nil, { pine = "pine needles" })
define_of_trees("sapling", "sapling", { fuel = SMALL_WOOD })
define_of_trees("planks", "planks", { fuel = WOODEN_BLOCK })
define_of_trees("wooden_stairs", "stairs", { fuel = WOODEN_BLOCK })
define("stone_stairs")
define("workbench", { fuel = WOODEN_BLOCK })
define("furnace")
define("chest", { fuel = WOODEN_BLOCK })
define("torch")
define("bed")
define("wooden_door", { fuel = WOODEN_THING })
define("fence", { fuel = WOODEN_BLOCK })
define("fence_gate", { fuel = WOODEN_BLOCK })
define("glass", { name = "glass block" })
for _, name in ipairs({
  "dandelion", "poppy", "azure_bluet", "red_tulip", "orange_tulip",
  "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
}) do
  define(name)
end
define("glass_pane")

-- Materials.
define("raw_copper")
define("raw_iron")
define("raw_gold")
define("stick", { fuel = SMALL_WOOD })
define("wool", { fuel = SMALL_WOOD })
define("iron_ingot")
define("copper_ingot")
define("gold_ingot")
define("diamond")
define("coal", { fuel = COAL })
define("charcoal", { fuel = COAL })
define("bone")
define("bonemeal")
define("string")
define("snowball")
define("arrow")
define("dough")
define("flint")

-- A bucket of water or of lava does not stack: each takes a slot of its own. A
-- recipe that takes the water leaves the empty bucket of the same material in
-- its slot.
define("wood_bucket", { takes_fluid = true })
define("iron_bucket", { takes_fluid = true })
define("wood_water_bucket", { name = "wood bucket of water", stacks = false, emptied = id_of("wood_bucket") })
define("iron_water_bucket", { name = "iron bucket of water", stacks = false, emptied = id_of("iron_bucket") })
define("iron_lava_bucket", { name = "iron bucket of lava", stacks = false })

-- The pickaxe, the axe, the shovel, the hoe and the sword, each in six materials.
for _, class in ipairs({ "pickaxe", "axe", "shovel", "hoe", "sword" }) do
  for _, material in ipairs({ "wood", "stone", "copper", "iron", "gold", "diamond" }) do
    define(material .. "_" .. class, {
      tool = { class = class, material = material },
      fuel = material == "wood" and WOODEN_THING or nil,
    })
  end
end

-- The scissors, made in iron only. They hurt no more than the hand.
define("scissors", { tool = { class = "scissors", material = "iron", uses = 238 } })

-- The lighter, made in iron only. It starts fires (fire.lua), one use for each,
-- and works like the hand otherwise.
define("lighter", { tool = { class = "lighter", material = "iron", uses = 64 } })

-- The fishing rod: a tool that breaks no block, so it has no class. It does not
-- stack either. How long it burns is open (game-mechanics/FURNACE.md, Fuel).
define("fishing_rod", { stacks = false })

define("wheat")
define("wheat_seeds")

-- Food (game-mechanics/FOOD.md, Food: values). Raw pork, chicken, mutton and
-- fish can poison (specification/FOOD-AND-HUNGER.md, Poisoning); the raw egg
-- cannot be eaten.
local function food(name, hunger, can_poison)
  define(name, { food = { hunger = hunger, can_poison = can_poison } })
end
food("raw_beef", 3)
food("raw_pork", 3, true)
food("raw_chicken", 2, true)
food("raw_mutton", 2, true)
food("fish", 2, true)
define("egg")
food("potato", 1)
food("carrot", 3)
food("cooked_beef", 8)
food("cooked_pork", 8)
food("cooked_chicken", 6)
food("cooked_mutton", 6)
food("cooked_fish", 5)
food("boiled_egg", 4)
food("baked_potato", 5)
food("bread", 5)

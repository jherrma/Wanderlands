-- The items of the base game that are not blocks of the block table
-- (specification/ITEMS.md). An item is an id; a tool item also says which tool
-- it is, so that the game knows what the player holds. A tool item never stacks.

local function plain(id)
  item { id = "wanderlands:item:" .. id }
end

for _, id in ipairs({
  "stick", "wool", "iron_ingot", "copper_ingot", "gold_ingot", "diamond",
  "coal", "charcoal", "bone", "bonemeal", "string", "snowball", "arrow",
  "dough", "glass_pane",
  "wood_bucket", "iron_bucket",
}) do
  plain(id)
end

-- A bucket of water or of lava does not stack: each takes a slot of its own. A
-- recipe that takes the water leaves the empty bucket of the same material
-- (`emptied`) in its slot.
item { id = "wanderlands:item:wood_water_bucket", stacks = false, emptied = "wanderlands:item:wood_bucket" }
item { id = "wanderlands:item:iron_water_bucket", stacks = false, emptied = "wanderlands:item:iron_bucket" }
item { id = "wanderlands:item:iron_lava_bucket", stacks = false }

-- The pickaxe, the axe, the shovel, the hoe and the sword, each in six materials.
for _, class in ipairs({ "pickaxe", "axe", "shovel", "hoe", "sword" }) do
  for _, material in ipairs({ "wood", "stone", "copper", "iron", "gold", "diamond" }) do
    item {
      id = "wanderlands:item:" .. material .. "_" .. class,
      tool = { class = class, material = material },
    }
  end
end

-- The scissors, made in iron only.
item { id = "wanderlands:item:scissors", tool = { class = "scissors", material = "iron" } }

-- The fishing rod: a tool that breaks no block, so it has no class. It does not
-- stack either.
item { id = "wanderlands:item:fishing_rod", stacks = false }

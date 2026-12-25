-- What a player does with a click on a block that places none: using the block itself,
-- tilling, planting, piling up snow, bonemeal, buckets; and what treading on a field does
-- (specification/CONTROLS.md; specification/ITEMS.md, Hoe, Bonemeal, Containers;
-- specification/BLOCKS.md, Tilled dirt, Crops, Snow; specification/FLUIDS.md, Buckets;
-- specification/PLAYER.md, Spawn point; game-mechanics/CROPS.md, Crops).

local function block(name)
  return "wanderlands:block:" .. name
end

local function item(name)
  return "wanderlands:item:" .. name
end

local WATER, LAVA = "wanderlands:fluid:water", "wanderlands:fluid:lava"
local DIRT, TILLED_DIRT = block("dirt"), block("tilled_dirt")
local SNOW, SAPLING = block("snow"), block("sapling")

-- What a click on a block that can be used does, whatever is in hand.
local USES = {
  [block("workbench")] = "open_workbench",
  [block("furnace")] = "open_furnace",
  [block("chest")] = "open_chest",
  [block("wooden_door")] = "turn_door",
  [block("bed")] = "set_spawn_point",
}

local TILLABLE = { [DIRT] = true, [block("grass_block")] = true }

-- The crop each of these items grows into.
local PLANTED = {
  [item("potato")] = block("potato_crop"),
  [item("carrot")] = block("carrot_crop"),
  [item("wheat_seeds")] = block("wheat_crop"),
}
local CROPS = {}
for _, crop in pairs(PLANTED) do
  CROPS[crop] = true
end
local LEAST_LIGHT_TO_PLANT = 8
local GROWN = 7 -- the last growth stage
local LEAST_STAGES, MOST_STAGES = 2, 5 -- how far one bonemeal moves a crop on

local MOST_LAYERS = 8 -- of snow

-- What an empty bucket becomes with each fluid, and what a filled one pours out and becomes.
local FILLS = {
  [item("wood_bucket")] = { [WATER] = item("wood_water_bucket") },
  [item("iron_bucket")] = {
    [WATER] = item("iron_water_bucket"),
    [LAVA] = item("iron_lava_bucket"),
  },
}
local POURS = {
  [item("wood_water_bucket")] = { fluid = WATER, empty = item("wood_bucket") },
  [item("iron_water_bucket")] = { fluid = WATER, empty = item("iron_bucket") },
  [item("iron_lava_bucket")] = { fluid = LAVA, empty = item("iron_bucket") },
}

-- Asked first at a click on a block: what does using the block with this id do? Nothing for
-- one that cannot be used; then the item in hand is used.
function use_block(id)
  return USES[id]
end

local function fill(used, filled)
  if not used.block.still then
    return { once = true }
  end
  local full = filled[used.block.id]
  if not full then
    -- Lava burns a wood bucket.
    return { once = true, use_up = not used.creative }
  elseif used.creative then
    return { once = true, take = true, gives = full }
  end
  return { once = true, take = true, turns_into = full }
end

local function pour(used, full)
  local place = used.beside
  if not place or place.still or (place.id and place.id ~= WATER and place.id ~= LAVA) then
    return { once = true }
  end
  return {
    once = true,
    put = { at = "beside", block = full.fluid, silent = true },
    turns_into = not used.creative and full.empty or nil,
  }
end

local function fertilise(used)
  local stage = used.block.states.growth_stage
  local wish = { use_up = not used.creative, stops_eating = true }
  if used.block.id == SAPLING then
    wish.grow = true
  elseif CROPS[used.block.id] and stage < GROWN then
    local more = LEAST_STAGES + used.random(MOST_STAGES - LEAST_STAGES + 1)
    wish.set = { growth_stage = math.min(stage + more, GROWN) }
  else
    return nil
  end
  return wish
end

local function pile_snow(used)
  local layers = used.block.states.layers
  if used.block.id ~= SNOW or layers >= MOST_LAYERS then
    return nil
  end
  return {
    put = { at = "here", block = SNOW, states = { layers = layers + 1 } },
    use_up = not used.creative,
  }
end

local function till(used)
  if used.above.id or not TILLABLE[used.block.id] then
    return nil
  end
  return { put = { at = "here", block = TILLED_DIRT }, wear = 1, stops_eating = true }
end

local function plant(used, crop)
  if used.above.id or not used.carries(crop) or used.light_above() < LEAST_LIGHT_TO_PLANT then
    return nil
  end
  return {
    put = { at = "above", block = crop, states = { growth_stage = 0 } },
    use_up = not used.creative,
    stops_eating = true,
  }
end

-- Asked next, for the item in hand: what does using it on the block do? Nothing where it does
-- nothing special; then it is placed, if it is a block.
--
-- used.item       the item: its `id`, the class of `tool` it is and the block it `places`, if any
-- used.creative   whether the player is in creative mode
-- used.block      the block it is used on: its `id`, nil for none; whether it is a `still`
--                 fluid; and its `states` that are numbers
-- used.above      the same of the place above it
-- used.beside     the same of the place beside it on the side the player looks at; nil for none
-- used.light_above()  the light level above the block, slow to find out: ask it last
-- used.carries(block) whether the block with this id can stand on the one it is used on
-- used.random(n)  a random whole number from 0 up to, but not including, n
--
-- It gives what is to happen, all of it optional. Of `put`, `set`, `take` and `grow` it holds
-- one at most, and where that cannot be done nothing else happens either:
--
-- put             puts the `block` with the `states` `at` one of "here", "above" and "beside",
--                 in place of what is there. It is heard as a placed block unless `silent`
-- set             the new states of the block it is used on
-- take            true to take that block away
-- grow            true to grow that sapling into a tree
-- use_up          true to use up one of the item
-- wear            how many uses of the tool it costs; none in creative mode
-- turns_into      the item that one of the item in hand becomes
-- gives           an item the player gets besides
-- once            true for a use that a button held on does not do again
-- stops_eating    true if the button, held on, does not eat the item then
function use_item(used)
  local id = used.item.id
  if FILLS[id] then
    return fill(used, FILLS[id])
  elseif POURS[id] then
    return pour(used, POURS[id])
  elseif id == item("bonemeal") then
    return fertilise(used)
  elseif used.item.places == SNOW then
    return pile_snow(used)
  elseif used.item.tool == "hoe" then
    return till(used)
  elseif PLANTED[id] then
    return plant(used, PLANTED[id])
  end
end

-- Asked in a tick in which a player fell onto a block or ran across it: the block it turns
-- into, nil for none, and whether the block above it breaks.
--
-- ground: the id of the block
-- above: the id of the block above it; nil for none
function tread(ground, above)
  if ground ~= TILLED_DIRT then
    return nil, false
  end
  return DIRT, CROPS[above] == true
end

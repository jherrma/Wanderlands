-- The furnace recipes of the base game (game-mechanics/FURNACE.md, Furnace
-- recipes; specification/RECIPES.md, The furnace). One input gives one output.
-- An input is an item id or a list of ids; a log of any tree type gives the
-- one charcoal. Every recipe has an id, by which a mod may replace it, and no
-- two recipes take the same input.

local function smelt(name, input, output)
  furnace { id = "wanderlands:" .. name, input = input, output = output }
end

smelt("iron_ingot_from_raw_iron", "wanderlands:raw_iron", "wanderlands:iron_ingot")
smelt("gold_ingot_from_raw_gold", "wanderlands:raw_gold", "wanderlands:gold_ingot")
smelt("copper_ingot_from_raw_copper", "wanderlands:raw_copper", "wanderlands:copper_ingot")
smelt("iron_ingot_from_ore", "wanderlands:iron_ore", "wanderlands:iron_ingot")
smelt("gold_ingot_from_ore", "wanderlands:gold_ore", "wanderlands:gold_ingot")
smelt("copper_ingot_from_ore", "wanderlands:copper_ore", "wanderlands:copper_ingot")
smelt("stone", "wanderlands:cobblestone", "wanderlands:stone")
smelt("charcoal", "wanderlands:log", "wanderlands:charcoal")
smelt("glass", "wanderlands:sand", "wanderlands:glass")

-- Cooking and baking.
smelt("cooked_beef", "wanderlands:raw_beef", "wanderlands:cooked_beef")
smelt("cooked_pork", "wanderlands:raw_pork", "wanderlands:cooked_pork")
smelt("cooked_chicken", "wanderlands:raw_chicken", "wanderlands:cooked_chicken")
smelt("cooked_mutton", "wanderlands:raw_mutton", "wanderlands:cooked_mutton")
smelt("cooked_fish", "wanderlands:fish", "wanderlands:cooked_fish")
smelt("boiled_egg", "wanderlands:egg", "wanderlands:boiled_egg")
smelt("baked_potato", "wanderlands:potato", "wanderlands:baked_potato")
smelt("bread", "wanderlands:dough", "wanderlands:bread")

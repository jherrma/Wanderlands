-- The furnace recipes of the base game (game-mechanics/FURNACE.md, Furnace
-- recipes; specification/RECIPES.md, The furnace). One input gives one output.
-- An input is an item id or a list of ids; a log of any tree type gives the
-- one charcoal. Every recipe has an id, by which a mod may replace it, and no
-- two recipes take the same input.

local function smelt(name, input, output)
  furnace { id = "wanderlands:recipe:" .. name, input = input, output = output }
end

smelt("iron_ingot_from_raw_iron", "wanderlands:item:raw_iron", "wanderlands:item:iron_ingot")
smelt("gold_ingot_from_raw_gold", "wanderlands:item:raw_gold", "wanderlands:item:gold_ingot")
smelt("copper_ingot_from_raw_copper", "wanderlands:item:raw_copper", "wanderlands:item:copper_ingot")
smelt("iron_ingot_from_ore", "wanderlands:item:iron_ore", "wanderlands:item:iron_ingot")
smelt("gold_ingot_from_ore", "wanderlands:item:gold_ore", "wanderlands:item:gold_ingot")
smelt("copper_ingot_from_ore", "wanderlands:item:copper_ore", "wanderlands:item:copper_ingot")
smelt("stone", "wanderlands:item:cobblestone", "wanderlands:item:stone")
smelt("charcoal", "wanderlands:item:log", "wanderlands:item:charcoal")
smelt("glass", "wanderlands:item:sand", "wanderlands:item:glass")

-- Cooking and baking.
smelt("cooked_beef", "wanderlands:item:raw_beef", "wanderlands:item:cooked_beef")
smelt("cooked_pork", "wanderlands:item:raw_pork", "wanderlands:item:cooked_pork")
smelt("cooked_chicken", "wanderlands:item:raw_chicken", "wanderlands:item:cooked_chicken")
smelt("cooked_mutton", "wanderlands:item:raw_mutton", "wanderlands:item:cooked_mutton")
smelt("cooked_fish", "wanderlands:item:fish", "wanderlands:item:cooked_fish")
smelt("boiled_egg", "wanderlands:item:egg", "wanderlands:item:boiled_egg")
smelt("baked_potato", "wanderlands:item:potato", "wanderlands:item:baked_potato")
smelt("bread", "wanderlands:item:dough", "wanderlands:item:bread")

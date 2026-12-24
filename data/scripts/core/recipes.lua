-- The crafting recipes of the base game (game-mechanics/RECIPES.md, Recipes:
-- grids and counts). A pattern is written row by row, "." is an empty slot;
-- it may lie anywhere in the grid and works mirrored. Loose inputs lie in any
-- slots outside the pattern, `count` of them; with `leaves = "emptied"` each
-- leaves the item it is emptied into (items.lua) in its slot. A key takes its
-- items in every tree type, mixed, and cannot ask for one (specification/
-- RECIPES.md, Tree types in recipes). An output with a tree type gives one
-- ({ id = ..., state = { tree_type = "oak" } }) or copies the one tree type of
-- its inputs (copy = "tree_type"), which then must all share it. Every recipe has
-- an id, by which a mod may replace it, and no two recipes match the same grid.

local planks, stick, cobble = "wanderlands:item:planks", "wanderlands:item:stick", "wanderlands:item:cobblestone"
local iron = "wanderlands:item:iron_ingot"

-- A tool material: the item that stands for it in a tool recipe.
local materials = {
  wood = planks, stone = cobble, copper = "wanderlands:item:copper_ingot",
  iron = iron, gold = "wanderlands:item:gold_ingot", diamond = "wanderlands:item:diamond",
}

-- A tool recipe: every M slot holds the same material, and the output is the
-- tool of that material.
local function tool(class, pattern)
  local made = {}
  for material in pairs(materials) do
    made[material] = "wanderlands:item:" .. material .. "_" .. class
  end
  recipe {
    id = "wanderlands:recipe:" .. class,
    pattern = pattern,
    keys = { M = { variants = materials }, S = stick },
    output = { variants = made },
  }
end

recipe { id = "wanderlands:recipe:planks",
         pattern = { "L" }, keys = { L = "wanderlands:item:log" },
         output = { id = "wanderlands:item:planks", copy = "tree_type" }, count = 4 }
recipe { id = "wanderlands:recipe:stick",
         pattern = { "P", "P" }, keys = { P = planks }, output = stick, count = 4 }
recipe { id = "wanderlands:recipe:scissors",
         pattern = { ".I", "I." }, keys = { I = iron }, output = "wanderlands:item:scissors" }
recipe { id = "wanderlands:recipe:lighter",
         pattern = { "I" }, keys = { I = iron },
         loose = { { item = "wanderlands:item:flint", count = 1 } }, output = "wanderlands:item:lighter" }
recipe { id = "wanderlands:recipe:torch",
         pattern = { "K", "S" },
         keys = { K = { "wanderlands:item:coal", "wanderlands:item:charcoal" }, S = stick },
         output = "wanderlands:item:torch", count = 4 }
recipe { id = "wanderlands:recipe:workbench",
         pattern = { "PP", "PP" }, keys = { P = planks }, output = "wanderlands:item:workbench" }
recipe { id = "wanderlands:recipe:furnace",
         pattern = { "CCC", "C.C", "CCC" }, keys = { C = cobble }, output = "wanderlands:item:furnace" }
recipe { id = "wanderlands:recipe:chest",
         pattern = { "PPP", "P.P", "PPP" }, keys = { P = planks }, output = "wanderlands:item:chest" }
recipe { id = "wanderlands:recipe:wooden_stairs",
         pattern = { "P..", "PP.", "PPP" }, keys = { P = planks },
         output = { id = "wanderlands:item:wooden_stairs", copy = "tree_type" }, count = 4 }
recipe { id = "wanderlands:recipe:stone_stairs",
         pattern = { "C..", "CC.", "CCC" }, keys = { C = cobble },
         output = "wanderlands:item:stone_stairs", count = 4 }
recipe { id = "wanderlands:recipe:fence",
         pattern = { "PSP", "PSP" }, keys = { P = planks, S = stick },
         output = "wanderlands:item:fence", count = 3 }
recipe { id = "wanderlands:recipe:fence_gate",
         pattern = { "SPS", "SPS" }, keys = { P = planks, S = stick },
         output = "wanderlands:item:fence_gate" }
recipe { id = "wanderlands:recipe:wooden_door",
         pattern = { "PP", "PP", "PP" }, keys = { P = planks },
         output = "wanderlands:item:wooden_door", count = 3 }
recipe { id = "wanderlands:recipe:bed",
         pattern = { "WWW", "PPP" }, keys = { W = "wanderlands:item:wool", P = planks },
         output = "wanderlands:item:bed" }
recipe { id = "wanderlands:recipe:bonemeal",
         pattern = { "B" }, keys = { B = "wanderlands:item:bone" }, output = "wanderlands:item:bonemeal" }
recipe { id = "wanderlands:recipe:glass_pane",
         pattern = { "GGG", "GGG" }, keys = { G = "wanderlands:item:glass" },
         output = "wanderlands:item:glass_pane", count = 16 }
recipe { id = "wanderlands:recipe:fishing_rod",
         pattern = { "..S", ".ST", "S.T" }, keys = { S = stick, T = "wanderlands:item:string" },
         output = "wanderlands:item:fishing_rod" }
recipe { id = "wanderlands:recipe:iron_bucket",
         pattern = { "I.I", ".I." }, keys = { I = iron }, output = "wanderlands:item:iron_bucket" }
recipe { id = "wanderlands:recipe:wood_bucket",
         pattern = { "P.P", ".P." }, keys = { P = planks }, output = "wanderlands:item:wood_bucket" }
recipe { id = "wanderlands:recipe:snow_block",
         pattern = { "NNN", "NNN", "NNN" }, keys = { N = "wanderlands:item:snowball" },
         output = "wanderlands:item:snow_block" }
-- Three wheat side by side in one row and a bucket of water in any other slot.
-- The bucket is not used up: it is left empty where it lay.
recipe { id = "wanderlands:recipe:dough",
         pattern = { "WWW" }, keys = { W = "wanderlands:item:wheat" },
         loose = { { item = { "wanderlands:item:wood_water_bucket", "wanderlands:item:iron_water_bucket" },
                     count = 1, leaves = "emptied" } },
         output = "wanderlands:item:dough", count = 3 }

tool("pickaxe", { "MMM", ".S.", ".S." })
tool("axe", { "MM", "MS", ".S" })
tool("shovel", { "M", "S", "S" })
tool("hoe", { "MM", ".S", ".S" })
tool("sword", { "M", "M", "S" })

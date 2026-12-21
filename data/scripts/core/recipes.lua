-- The crafting recipes of the base game (game-mechanics/RECIPES.md, Recipes:
-- grids and counts). A pattern is written row by row, "." is an empty slot;
-- it may lie anywhere in the grid and works mirrored. Loose inputs lie in any
-- slots outside the pattern, `count` of them; with `leaves = "emptied"` each
-- leaves the item it is emptied into (items.lua) in its slot. The first recipe that
-- matches wins, so the order is the order of the table.

local planks, stick, cobble = "wanderlands:planks", "wanderlands:stick", "wanderlands:cobblestone"
local iron = "wanderlands:iron_ingot"

-- A tool material: the item that stands for it in a tool recipe.
local materials = {
  wood = planks, stone = cobble, copper = "wanderlands:copper_ingot",
  iron = iron, gold = "wanderlands:gold_ingot", diamond = "wanderlands:diamond",
}

-- A tool recipe: every M slot holds the same material, and the output is the
-- tool of that material.
local function tool(class, pattern)
  local made = {}
  for material in pairs(materials) do
    made[material] = "wanderlands:" .. material .. "_" .. class
  end
  recipe {
    pattern = pattern,
    keys = { M = { variants = materials }, S = stick },
    output = { variants = made },
  }
end

recipe { pattern = { "L" }, keys = { L = "wanderlands:log" },
         output = { id = "wanderlands:planks", tree = "same" }, count = 4 }
recipe { pattern = { "P", "P" }, keys = { P = planks }, output = stick, count = 4 }
recipe { pattern = { ".I", "I." }, keys = { I = iron }, output = "wanderlands:scissors" }
recipe { pattern = { "K", "S" },
         keys = { K = { "wanderlands:coal", "wanderlands:charcoal" }, S = stick },
         output = "wanderlands:torch", count = 4 }
recipe { pattern = { "PP", "PP" }, keys = { P = planks }, output = "wanderlands:workbench" }
recipe { pattern = { "CCC", "C.C", "CCC" }, keys = { C = cobble }, output = "wanderlands:furnace" }
recipe { pattern = { "P..", "PP.", "PPP" }, keys = { P = planks },
         output = { id = "wanderlands:wooden_stairs", tree = "same" }, count = 4 }
recipe { pattern = { "C..", "CC.", "CCC" }, keys = { C = cobble },
         output = "wanderlands:stone_stairs", count = 4 }
recipe { pattern = { "PSP", "PSP" }, keys = { P = planks, S = stick },
         output = "wanderlands:fence", count = 3 }
recipe { pattern = { "SPS", "SPS" }, keys = { P = planks, S = stick },
         output = "wanderlands:fence_gate" }
recipe { pattern = { "WWW", "PPP" }, keys = { W = "wanderlands:wool", P = planks },
         output = "wanderlands:bed" }
recipe { pattern = { "B" }, keys = { B = "wanderlands:bone" }, output = "wanderlands:bonemeal" }
recipe { pattern = { "GGG", "GGG" }, keys = { G = "wanderlands:glass" },
         output = "wanderlands:glass_pane", count = 16 }
recipe { pattern = { "..S", ".ST", "S.T" }, keys = { S = stick, T = "wanderlands:string" },
         output = "wanderlands:fishing_rod" }
recipe { pattern = { "I.I", ".I." }, keys = { I = iron }, output = "wanderlands:iron_bucket" }
recipe { pattern = { "P.P", ".P." }, keys = { P = planks }, output = "wanderlands:wood_bucket" }
recipe { pattern = { "NNN", "NNN", "NNN" }, keys = { N = "wanderlands:snowball" },
         output = "wanderlands:snow_block" }
-- Three wheat side by side in one row and a bucket of water in any other slot.
-- The bucket is not used up: it is left empty where it lay.
recipe { pattern = { "WWW" }, keys = { W = "wanderlands:wheat" },
         loose = { { item = { "wanderlands:wood_water_bucket", "wanderlands:iron_water_bucket" },
                     count = 1, leaves = "emptied" } },
         output = "wanderlands:dough", count = 3 }

tool("pickaxe", { "MMM", ".S.", ".S." })
tool("axe", { "MM", "MS", ".S" })
tool("shovel", { "M", "S", "S" })
tool("hoe", { "MM", ".S", ".S" })
tool("sword", { "M", "M", "S" })

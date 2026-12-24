-- The ore veins and the pockets of other blocks that world generation hides in
-- the stone (game-mechanics/WORLD.md, Ore). Only the base game says this
-- (specification/WORLD.md, Seeds and generation). Where two would take the same
-- block, the one defined first gets it. Every vein says:
--
-- block   what it is made of; it takes the place of stone only
-- size    the least and the most blocks of one vein
-- tries   the least and the most veins tried in each chunk
-- chance  the chance of each try in percent; left out, every try makes a vein
-- levels  the lowest and the highest level at which its blocks lie
-- spread  "uniform": as common at every level; "triangle": most common in the
--         middle of the levels, thinning out towards both ends

local function ore(name, about)
  about.block = "wanderlands:block:" .. name .. "_ore"
  vein(about)
end
ore("coal", { size = { 3, 8 }, tries = { 1, 2 }, levels = { 0, 192 }, spread = "triangle" })
ore("coal", { size = { 3, 8 }, tries = { 1, 2 }, levels = { 0, 96 }, spread = "uniform" })
ore("copper", { size = { 3, 5 }, tries = { 1, 2 }, levels = { 0, 112 }, spread = "triangle" })
ore("iron", { size = { 3, 8 }, tries = { 1, 2 }, levels = { 0, 72 }, spread = "uniform" })
ore("iron", { size = { 3, 8 }, tries = { 1, 2 }, levels = { 80, 192 }, spread = "uniform" })
ore("gold", { size = { 2, 6 }, tries = { 1, 1 }, chance = 25, levels = { 0, 31 }, spread = "triangle" })
ore("diamond", { size = { 2, 6 }, tries = { 1, 1 }, chance = 15, levels = { 0, 15 }, spread = "triangle" })

-- The pockets. The game spec names no spread for them.
vein { block = "wanderlands:block:dirt", size = { 33, 33 }, tries = { 7, 7 }, levels = { 0, 160 },
       spread = "uniform" }
vein { block = "wanderlands:block:gravel", size = { 33, 33 }, tries = { 14, 14 }, levels = { 0, 192 },
       spread = "uniform" }

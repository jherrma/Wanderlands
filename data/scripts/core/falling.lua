-- What a falling block does to the blocks in its way (specification/FALLING-BLOCKS.md). Which
-- blocks fall is in blocks.lua (`falls`), and how a block that lands on a player hurts is in
-- falls.lua. The game asks this once for each kind of block, when it has loaded the scripts, and
-- keeps the answers.

local WATER = "wanderlands:fluid:water"

-- What happens when a falling block comes to the place of this one?
--
-- "pass"   it falls through, and this block stays
-- "crush"  it falls through, and this block is gone and gives nothing
-- "break"  it breaks above this block into what the hand gets of it
-- "land"   it lands above this block
--
-- A block that can fall stays where it is while the one below it says "break" or "land".
--
-- block.id: nil for a block that no script defines, as one of a mod that is gone. Air is asked
--   about too
-- block.replaceable, block.breaks_falling: what it says in blocks.lua
function meets(block)
  if block.id == WATER then
    return "pass"
  elseif block.replaceable then
    return "crush"
  elseif block.breaks_falling then
    return "break"
  end
  return "land"
end

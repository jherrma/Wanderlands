-- How many items a slot holds, how near a player has to be to pick something up, and how long
-- things lie on the ground (specification/ITEMS.md, Inventory and stacking; game-mechanics/MISC.md,
-- Stacking and inventory, Picking up, Items on the ground). Times are in ticks, 20 to a second,
-- distances in blocks. The game asks this once, when it has loaded the scripts, and keeps the
-- answers. Which items do not stack is said in items.lua.

-- stack: how many items of a kind that stacks one slot holds, no more than 64
-- picks_up_within: how far from the player's body an item or an arrow is picked up at most
-- item_lies: an item that nobody picks up disappears after so long
-- arrow_lies: and an arrow that was shot, once it has come to rest
function rules()
  return {
    stack = 64,
    picks_up_within = 1,
    item_lies = 6000,
    arrow_lies = 2400,
  }
end

-- How creatures shoot with a bow (specification/MOBS.md, Attacking; game-mechanics/CREATURES.md,
-- The archer's shot). Times are in ticks, 20 to a second. How long a kind draws, how often it
-- shoots, how fast its arrows are and what they take is in creatures.lua. It stands still while
-- it has a clear line of flight, as hunting.lua and fighting_back.lua say.

-- Asked in each tick for a creature that has a clear line of flight to whom it is after, or that
-- has begun to draw its bow: what does it do now?
--
-- since: how long ago it began to draw, 1 or more; nil if it holds its bow down
-- draws: how long its kind draws before the arrow leaves
-- every: how long its kind takes from the start of one draw to the start of the next
-- aims: whether it has a clear line of flight now
--
-- "draws": it begins to draw
-- "shoots": the arrow leaves, aimed at where its foe is now
-- "lowers": it lowers the bow, and has to start over
-- nil: it goes on with what it does
function shoot(since, draws, every, aims)
  if since and since > draws and since < every then
    return nil -- it rests between two shots
  end
  if not aims then
    return if since then "lowers" else nil
  end
  if not since or since >= every then
    return "draws"
  end
  return if since == draws then "shoots" else nil
end

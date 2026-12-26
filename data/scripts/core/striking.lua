-- How creatures strike up close (specification/MOBS.md, Attacking, Leaping; game-mechanics/
-- CREATURES.md, Creatures: strikes). One that is near enough to whom it is after begins a
-- strike, which is seen and heard; a moment later the hit lands, unless its foe got away or
-- behind a block. A leap is a strike too, which begins as it jumps and hits as it lands. Times
-- are in ticks, 20 to a second, distances in blocks. How much a strike takes and how often a
-- kind strikes is in creatures.lua.

local REACH = 0.5
local LANDS_AFTER = 8

-- Asked once, when the scripts are loaded, as `begins` is. The game finds out who is in reach,
-- and draws the blow so that it comes down as the hit lands.
--
-- reach: how near its hit box has to be to its foe, with no block between them
-- lands_after: how long after the strike began its hit lands
function rules()
  return { reach = REACH, lands_after = LANDS_AFTER }
end

-- Asked in each tick for a creature that has begun to strike: how does it go on?
--
-- since: how long ago the strike began, 1 or more
-- every: how long its kind takes from the start of one strike to the start of the next
-- leaps: whether the strike is a leap
-- leaping: whether it is still on a leap
-- on_ground: whether it stands on the ground
--
-- "lands": the hit lands now on whoever of its foes is in reach
-- "ready": it may strike again
-- "rests": neither
function goes_on(since, every, leaps, leaping, on_ground)
  if since >= every and not leaping then
    return "ready"
  end
  local lands = since == LANDS_AFTER
  if leaps then
    lands = leaping and on_ground
  end
  return if lands then "lands" else "rests"
end

-- Asked for each case there is: does a creature that is ready begin a strike? The game keeps
-- the answers, as this comes up in each tick for every creature that hunts, fights or leaps.
--
-- sees: whether it sees whom it is after
-- in_reach: whether it could hit them now
-- leaping: whether it has just leapt at them
function begins(sees, in_reach, leaping)
  return leaping or (sees and in_reach)
end

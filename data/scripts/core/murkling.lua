-- The leap of the murkling (specification/MOBS.md, Leaping;
-- game-mechanics/CREATURES.md, Hostile creatures: speeds and sight).
-- Distances are in blocks, times in seconds.

local FARTHEST = 3 -- how far away its target may be
local HIGHEST = 1 -- how much higher or lower it may leap
local EVERY = 3 -- from the start of one leap to the start of the next
-- About 1 block high: a little more, so that it gets onto a block one higher.
local HEIGHT = 1.125

-- Asked for a murkling that stands on the ground, is in the middle of no strike
-- and sees its target: how high does it leap now, and how much higher or lower
-- may it land? Nothing where it does not leap. It then leaps if the way is clear.
--
-- apart: how far away the target stands
-- rise: how much higher it stands; negative where it stands lower
-- can_bite: whether it can bite the target from where it stands
-- since: the time since it last leapt; nil where it has not
function leap(apart, rise, can_bite, since)
  if can_bite or (since and since < EVERY) then
    return nil
  end
  if apart > FARTHEST or math.abs(rise) > HIGHEST then
    return nil
  end
  return HEIGHT, HIGHEST
end

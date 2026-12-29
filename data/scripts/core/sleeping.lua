-- When players sleep in a bed and what that does (specification/PLAYER.md, Sleeping;
-- specification/MULTIPLAYER.md, Playing together; game-mechanics/MISC.md, Sleeping).
-- Times are in ticks, 20 to a second; a time of day is a tick of the day.

local FROM = 12000 -- sunset
local TO = 23000 -- sunrise
local NEAR = 3 -- in blocks
local FADE = 200

-- Can a player sleep who has used a bed? Asked when they use it, and in each tick in
-- which they wait for the others.
--
-- time: the time of day
-- hostile: how far the nearest hostile creature is from the bed, or nil if there is none
function can_sleep(time, hostile)
  return time >= FROM and time < TO and not (hostile and hostile <= NEAR)
end

-- Does the night pass now? Asked in each tick in which somebody waits in a bed.
--
-- living: how many players in the world are alive
-- in_bed: how many of them wait in a bed
function passes(living, in_bed)
  return in_bed == living
end

-- How does it pass? Gives for how long the players sleep, while the picture fades to
-- black and back, and the time of day at which they wake.
function night()
  return FADE, 0
end

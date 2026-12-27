-- The day of a world and the light of the open sky (specification/WORLD.md, Day and night;
-- game-mechanics/LIGHT.md, Sky light and time of day). Times are in ticks, 20 to a second; a time
-- of day is a tick of the day, the first one 0. The game asks this once, when it has loaded the
-- scripts, and keeps the answers.

-- lasts: how long a day is, the night with it. The sun rises at its first tick and is highest
--   after a quarter of it
-- starts_at: the time of day at which a new world starts, a morning
-- dusk_at: until then the open sky is as bright as light can be, 15. From then on it gets darker
-- twilight_lasts: for how long it gets darker, evenly. For as long it gets brighter again before
--   the day ends
-- night: the light level of the open sky between those two
function rules()
  return {
    lasts = 24000,
    starts_at = 0,
    dusk_at = 12000,
    twilight_lasts = 2000,
    night = 4,
  }
end

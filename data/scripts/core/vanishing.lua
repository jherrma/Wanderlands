-- How creatures vanish (specification/MOBS.md, Where creatures vanish; game-mechanics/
-- CREATURES.md, Creatures: appearing and vanishing, Hostile creatures: daylight fade). One that
-- vanishes drops nothing. One that has died does not vanish any more. Times are in ticks, 20 to a
-- second, distances in blocks. The game asks all of this once, when it has loaded the scripts, and
-- keeps the answers. A creature's nature is "friendly", "neutral", "hostile" or "bird"; how birds
-- leave is not said here.

local FAR = 128
local NEAR = 32
local ALONE_FOR = 30 * 20
local ALONE_ONE_IN = 800
local NEAR_RETURN = 24
local WAITS_IN_DAYLIGHT = 16 * 20
local FADES_FOR = 2 * 20
-- It is day while the open is brighter than hostile creatures appear in, as appearing.lua says.
local DARK_ENOUGH = 7

-- What holds for all that vanish.
--
-- far: a creature farther than this from every player is far away
-- near, alone_for: one with no player this near for longer than this time is left alone
-- waits_in_daylight: one that is to fade waits for a random time up to this
-- fades_for: how long it takes to fade away then
function rules()
  return {
    far = FAR,
    near = NEAR,
    alone_for = ALONE_FOR,
    waits_in_daylight = WAITS_IN_DAYLIGHT,
    fades_for = FADES_FOR,
  }
end

-- Asked for each case: can a creature of this nature be in a world of this difficulty? Those that
-- cannot vanish at once when the difficulty is chosen.
--
-- difficulty: "peaceful", "easy", "medium" or "hard"
function lives_on(nature, difficulty)
  return nature ~= "hostile" or difficulty ~= "peaceful"
end

-- Asked for each nature: how near to the place where a player returns after death do they vanish?
-- nil if they stay.
function near_return(nature)
  return if nature == "hostile" then NEAR_RETURN else nil
end

-- Asked for each case: does a creature vanish now? It gives the chance of that in each tick, as
-- one in so many; 1 is certain, and nil is never.
--
-- far, alone: whether it is far away or left alone, as `rules` says
function vanishes(nature, far, alone)
  if nature ~= "hostile" then
    return nil
  end
  if far then
    return 1
  end
  return if alone then ALONE_ONE_IN else nil
end

-- Asked for each case: does a creature fade? One that does waits first, and one that does not any
-- more, as when it gets into shade, is whole again and starts over.
--
-- sky: the light level of the open sky at this time of day, from 0 to 15
-- open: whether there is nothing but air between it and the sky
-- wet: whether any of it is in water
function fades(nature, sky, open, wet)
  return nature == "hostile" and sky > DARK_ENOUGH and open and not wet
end

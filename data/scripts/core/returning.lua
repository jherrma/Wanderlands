-- What a player who dies loses, where they return, and what returning gives them
-- (specification/PLAYER.md, Death and return, and Spawn point; game-mechanics/PLAYER.md, Player:
-- death and return). Times are in ticks, 20 to a second.

local SAFE_GROUND = 10
local SAFE_GROUND_REACH = 16
local FARTHEST_CHUNK = 8
local SAFE_FALL = 3 -- as deep as a fall that does not hurt, see falls.lua
local SAFE = 100

-- What becomes of all that a player carries when they die?
--
-- drops: they drop it where they died. If not, they keep it
-- at_once: when they are back, they can pick it up without having been away from it first
function dies()
  return { drops = true, at_once = true }
end

-- Where does a player return: at their "bed" or at the "world_start"?
--
-- has_bed: their spawn point is a bed that still stands
-- wants_start: they chose the world's original spawn point on the death screen
function returns_at(has_bed, wants_start)
  if has_bed and not wants_start then
    return "bed"
  end
  return "world_start"
end

-- What is a good place to return at near the world's original spawn point? Gives how
-- many blocks of safe ground it has around it at least, how many blocks from it to each
-- side they lie at most (no more than 16), how many chunks from the one of the spawn
-- point to each side it lies at most (no more than 32), and how many blocks deep a step
-- down on the way to safe ground is at most (no more than 16).
function good_place()
  return SAFE_GROUND, SAFE_GROUND_REACH, FARTHEST_CHUNK, SAFE_FALL
end

-- What does a player have who returns now?
--
-- full: full health, a full hunger bar and full air, as numbers
--
-- It answers how much health, hunger, saturation and air they have, and whether they are still
-- poisoned and still burn if they were when they died.
function has(full)
  return {
    health = full.health,
    hunger = full.hunger,
    saturation = 0,
    air = full.air,
    poisoned = false,
    burns = false,
  }
end

-- For how long can nothing hurt a player who returns now (no more than 100 ticks)?
function safe()
  return SAFE
end

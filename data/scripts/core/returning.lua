-- Where a player returns after death, and what returning gives them besides full health,
-- food and air (specification/PLAYER.md, Death and return, and Spawn point;
-- game-mechanics/PLAYER.md, Player: death and return). Times are in ticks, 20 to a second.

local SAFE_GROUND = 10
local SAFE_GROUND_REACH = 16
local FARTHEST_CHUNK = 8
local SAFE = 100

-- What is a good place to return at near the world's original spawn point? Gives how
-- many blocks of safe ground it has around it at least, how many blocks from it to each
-- side they lie at most (no more than 16), and how many chunks from the one of the spawn
-- point to each side it lies at most (no more than 32).
function good_place()
  return SAFE_GROUND, SAFE_GROUND_REACH, FARTHEST_CHUNK
end

-- For how long can nothing hurt a player who returns now (no more than 100 ticks)?
function safe()
  return SAFE
end

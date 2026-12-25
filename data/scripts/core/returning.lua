-- Where a player returns after death (specification/PLAYER.md, Spawn point;
-- game-mechanics/PLAYER.md, Player: death and return).

local SAFE_GROUND = 10
local SAFE_GROUND_REACH = 16
local FARTHEST_CHUNK = 8

-- What is a good place to return at near the world's original spawn point? Gives how
-- many blocks of safe ground it has around it at least, how many blocks from it to each
-- side they lie at most (no more than 16), and how many chunks from the one of the spawn
-- point to each side it lies at most (no more than 32).
function good_place()
  return SAFE_GROUND, SAFE_GROUND_REACH, FARTHEST_CHUNK
end

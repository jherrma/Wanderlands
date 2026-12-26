-- Whom wolves fight (specification/MOBS.md, Neutral creatures, Taming, Attacking;
-- game-mechanics/CREATURES.md, Friendly creatures and wolves, Wolves). A wild wolf
-- leaves the player alone until the player hits it; then it goes for them until
-- they are far enough away or it calms down. A tamed wolf that does not sit fights
-- every creature that attacks its player or that its player hits, one after the
-- other, but no other tamed wolf. It gives up on one that is far from its player or
-- that it does not reach for long. Difficulty and game mode play no part.
--
-- Every kind that says how it defends itself does so. A wild one remembers since,
-- the ticks since it was last hit. A tamed one remembers foes, the numbers of the
-- creatures it is to fight, the first one now, and unreached, the ticks since it
-- last reached that one or turned to it.

local function distance(a, b)
  local x, y, z = a.x - b.x, a.y - b.y, a.z - b.z
  return math.sqrt(x * x + y * y + z * z)
end

-- One tick of a wild wolf: whether it fights a player.
local function fights_player(me)
  local memory, defends = me.memory, me.kind.defends
  local since = memory.since and memory.since + 1
  if me.hit_x then
    since = 0
  end
  if not since or since >= defends.angry then
    return false
  end
  local nearest, least
  for _, player in me:players() do
    -- A dead player waits on the death screen.
    local apart = distance(player, me)
    if not player.dead and apart <= defends.lets_go and (not least or apart < least) then
      nearest, least = player, apart
    end
  end
  if not nearest then
    return false
  end
  memory.since = since
  me:fight(nearest, defends.speed)
  return true
end

-- One tick of a tamed wolf that does not sit: whether it fights a creature.
local function fights_for_player(me)
  local memory, defends = me.memory, me.kind.defends
  if not memory.foes and not me.foes then
    return false
  end
  -- The creatures it is to fight, in the order in which they came.
  local foes, last, unreached = {}, nil, 0
  if memory.foes then
    last, unreached = memory.foes[1], memory.unreached + 1
    foes = memory.foes
    if unreached >= defends.unreached then
      table.remove(foes, 1)
      last = nil
    end
  end
  for _, foe in me.foes or {} do
    if not table.find(foes, foe) then
      table.insert(foes, foe)
    end
  end
  -- Of them those that are alive and near its player, but no other tamed wolf.
  local player = me:owner()
  local left, first = {}, nil
  for _, foe in foes do
    local other = me:creature(foe)
    if other and not other.tamed then
      local near = true
      if player then
        -- Written out: there may be many foes, and a call for each costs.
        local x, y, z = player.x - other.x, player.y - other.y, player.z - other.z
        near = math.sqrt(x * x + y * y + z * z) <= defends.lets_go
      end
      if near then
        table.insert(left, foe)
        first = first or other
      end
    end
  end
  if not first then
    return false
  end
  if left[1] ~= last or me:reaches(first) then
    unreached = 0
  end
  memory.foes, memory.unreached = left, unreached
  me:fight(first, defends.speed)
  return true
end

behaviour("wolves", {
  is_for = function(kind)
    return kind.defends ~= nil
  end,
  before_move = function(me)
    local fights
    if me.tamed then
      fights = not me.sits and fights_for_player(me)
    else
      fights = fights_player(me)
    end
    if not fights and (me.memory.since or me.memory.foes) then
      me.memory = {}
      me:stop()
    end
    return fights
  end,
})

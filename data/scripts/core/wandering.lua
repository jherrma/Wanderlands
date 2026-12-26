-- How creatures wander (specification/MOBS.md, Wandering and fleeing;
-- game-mechanics/CREATURES.md, Creatures: wandering): they stand for a while,
-- walk a little way in some direction, and stand again.
--
-- Every kind that says how fast it wanders does so. One that has an area keeps
-- to it, measured across the ground from its home; one outside it, as after it
-- fled, walks only where it gets nearer to its home. A tamed wolf does not
-- wander: it sits, or is to follow its player.

local SECOND = 20 -- ticks
-- The least and the most ticks between two walks.
local STANDS_LEAST, STANDS_MOST = 2 * SECOND, 8 * SECOND
-- The least and the most blocks of one walk.
local WALKS_LEAST, WALKS_MOST = 2, 8
-- How many directions are tried for one walk. No rule of the game: it ends the
-- choice where there is hardly any room.
local TRIES = 8

local function length(x, z)
  return math.sqrt(x * x + z * z)
end

-- Whether it may go to (x, z): into its area, or nearer to it.
local function may_go(me, x, z)
  local area = me.kind.area
  if not area then
    return true
  end
  local far = length(x - me.home_x, z - me.home_z)
  return far <= area or far < length(me.x - me.home_x, me.z - me.home_z)
end

-- It stands for a while from now on.
local function stand(me)
  me.memory = { stands = me:whole(STANDS_LEAST, STANDS_MOST) }
end

-- It sets off in a random direction, or stands on where there is no way to go.
local function set_off(me)
  local far = me:number(WALKS_LEAST, WALKS_MOST)
  for _ = 1, TRIES do
    local turn = me:number(0, 2 * math.pi)
    local along_x, along_z = math.sin(turn), math.cos(turn)
    if may_go(me, me.x + along_x * far, me.z + along_z * far) then
      -- A block farther than it walks: it stops for the length of the walk, not
      -- for having come near its end.
      local on = far + 1
      local x, y, z = me:place_to_stand(me.x + along_x * on, me.y, me.z + along_z * on)
      if x then
        me:go(x, y, z, me.kind.wanders)
        me.memory = { walks = far }
        return
      end
    end
  end
  stand(me)
end

behaviour("wandering", {
  is_for = function(kind)
    return kind.wanders ~= nil
  end,
  before_move = function(me)
    local memory = me.memory
    if me.tamed then
      me.memory = {}
      return false
    end
    if memory.walks then
      local left = memory.walks - length(me.moved_x, me.moved_z)
      local ended = me.way == "arrived" or me.way == "none"
      -- The way around a block may lead out of its area.
      local goes_on = left > 0 and not ended and may_go(me, me.x + me.moved_x, me.z + me.moved_z)
      if goes_on then
        memory.walks = left
      else
        me:stop()
        stand(me)
      end
    elseif not memory.stands then
      stand(me)
    elseif memory.stands > 1 then
      memory.stands = memory.stands - 1
    else
      set_off(me)
    end
    if me.memory.stands then
      me:stand_at_ease()
    end
    return true
  end,
})

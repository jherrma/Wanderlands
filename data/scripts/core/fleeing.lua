-- How creatures flee (specification/MOBS.md, Wandering and fleeing;
-- game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving): one that
-- is attacked runs away from where that came from for a while, then calms down.
--
-- Every kind that says how fast it flees does so. Only an attack has a place to
-- run away from: a fall, drowning, fire, lava and burning make none flee.

local SECOND = 20 -- ticks
local FLEES = 4 * SECOND -- after it was hurt

-- The ways it tries, one after the other: by how much they turn from straight
-- away, in radians, first for the whole distance, then for less. No rule of the
-- game: they get it past what stands behind it.
local TURNS = { 0, 0.5, -0.5, 1, -1, 1.5, -1.5 }
local SHARES = { 1, 0.5, 0.25, 0 }
-- How much farther each of them leads, in blocks, so that it does not get there
-- before it calms down.
local BEYOND = 1.5

-- The direction straight away from what hurt it. Right above or below that, it
-- runs where it looks.
local function straight_away(me)
  local x, z = me.x - me.memory.from_x, me.z - me.memory.from_z
  local far = math.sqrt(x * x + z * z)
  if far > 0 then
    return x / far, z / far
  end
  return -math.sin(me.yaw), -math.cos(me.yaw)
end

-- It runs to get `far` blocks away, along the first way it can take from the
-- way number `first` on, or stands where there is none left.
local function run(me, far, first)
  local away_x, away_z = straight_away(me)
  for way = first, #SHARES * #TURNS do
    local turn = TURNS[(way - 1) % #TURNS + 1]
    local on = far * SHARES[(way - 1) // #TURNS + 1] + BEYOND
    local sin, cos = math.sin(turn), math.cos(turn)
    local x, y, z = me:place_to_stand(
      me.x + (away_x * cos - away_z * sin) * on,
      me.y,
      me.z + (away_x * sin + away_z * cos) * on
    )
    if x and (math.floor(x) ~= math.floor(me.x) or math.floor(z) ~= math.floor(me.z)) then
      me.memory.way = way
      me:go(x, y, z, me.kind.flees)
      return
    end
  end
  me:stop()
end

behaviour("fleeing", {
  is_for = function(kind)
    return kind.flees ~= nil
  end,
  before_move = function(me)
    if me.hurt_x then
      me.memory = { from_x = me.hurt_x, from_z = me.hurt_z, left = FLEES }
    elseif not me.memory.left then
      return false
    elseif me.memory.left == 0 then
      me.memory = {}
      me:stop()
      return false
    end
    local far = me.kind.flees * me.memory.left / SECOND
    me.memory.left = me.memory.left - 1
    if me.hurt_x or me.way ~= "going" then
      local next_way = 1
      if not me.hurt_x and me.way == "none" then
        next_way = me.memory.way + 1
      end
      run(me, far, next_way)
    end
    return true
  end,
})

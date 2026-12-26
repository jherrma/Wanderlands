-- How hostile creatures fight back against other creatures (specification/MOBS.md,
-- Attacking, Arrows): one that a tamed wolf bites goes for that wolf. It attacks no
-- creature that did not attack it.
--
-- It fights the one that attacked it last, a player included: a hit of a player
-- sends it after them again (hunting.lua). It gives up on a creature that is dead
-- or farther away than it can see. The specs name no other end.
--
-- Every hostile kind that strikes or shoots does so. The cackler does neither: its
-- blast is its only attack, and never meant for a creature. It remembers foe, the
-- number of the creature it fights.

-- The creature `number`, if it is still there and near enough to fight.
local function near(me, number)
  local other = me:creature(number)
  if not other then
    return nil
  end
  local x, y, z = other.x - me.x, other.y - me.y, other.z - me.z
  if math.sqrt(x * x + y * y + z * z) > me.kind.hunts.sees then
    return nil
  end
  return other
end

behaviour("fighting_back", {
  is_for = function(kind)
    return kind.hunts ~= nil and (kind.strikes or kind.shoots)
  end,
  before_move = function(me)
    local memory = me.memory
    local foe = me.attacker or memory.foe
    if not foe then
      return false
    end
    local other = not me.hit_x and near(me, foe)
    if other then
      memory.foe = foe
      me:fight(other, me.kind.hunts.speed, me.kind.shoots)
      return true
    end
    if memory.foe then
      me.memory = {}
      me:stop()
    end
    return false
  end,
})

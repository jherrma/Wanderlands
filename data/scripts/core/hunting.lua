-- How hostile creatures hunt the player (specification/MOBS.md, Attacking, Sight;
-- game-mechanics/CREATURES.md, Hostile creatures: speeds and sight). One that sees
-- a player goes after them. When it loses sight of them it goes to where it last
-- saw them, looks around there, and gives up if it does not see them again. One
-- that is hit by a player it does not see turns towards the hit and looks there.
--
-- Every kind that says how it hunts does so. It remembers x, y and z, the place on
-- the ground where it last knew the player to be, for as long as it hunts; by, the id
-- of the player who hit it last; sees,
-- whether it saw them in the last tick; and looked, the ticks it has looked around
-- there.

local SECOND = 20 -- ticks
local LOOKS = 8 * SECOND -- before it gives up
-- How far it turns in each of them: once around in that time.
local TURNS = 2 * math.pi / LOOKS

-- Hostile creatures ignore players in creative mode. They forget the one they
-- hunt once every player there is plays in it.
local function are_all_ignored(players)
  for _, player in players do
    if not player.creative then
      return false
    end
  end
  return #players > 0
end

-- Whether it takes notice of the player with this id who hit it.
local function heeds(players, id)
  for _, player in players do
    if player.id == id then
      return not player.creative
    end
  end
  return id ~= nil
end

-- The player it goes for: the one who hit it last, if it sees them, or else the
-- nearest it sees. A dead one waits on the death screen.
local function seen(me, players)
  local nearest, least
  for _, player in players do
    if not player.creative and not player.dead then
      local x, y, z = player.x - me.x, player.y - me.y, player.z - me.z
      local apart = x * x + y * y + z * z
      if player.id == me.memory.by then
        apart = -1 -- before all others
      end
      if (not least or apart < least) and me:sees(player, me.kind.hunts.sees) then
        nearest, least = player, apart
      end
    end
  end
  return nearest
end

behaviour("hunting", {
  is_for = function(kind)
    return kind.hunts ~= nil
  end,
  before_move = function(me)
    -- A cackler that laughs stands, and goes on with its hunt if it calms down.
    if me.laughing then
      me:hold()
      return true
    end
    local memory, speed = me.memory, me.kind.hunts.speed
    local players = me:players()
    if are_all_ignored(players) then
      if memory.x then
        me.memory = {}
        me:stop()
      end
      return false
    end
    local by = heeds(players, me.hit_by) and me.hit_by
    memory.by = by or memory.by
    local player = seen(me, players)
    if player and (not by or player.id == by) then
      memory.x, memory.y, memory.z = me:hunt(player, speed, me.kind.shoots)
      memory.sees, memory.looked = true, nil
      return true
    end
    if by then
      memory.x, memory.y, memory.z = me:ground_below(me.hit_x, me.hit_y, me.hit_z)
      memory.sees, memory.looked = false, nil
      me:go(memory.x, memory.y, memory.z, speed)
      me:search()
      me:face(me.hit_x, me.hit_z)
      return true
    end
    if not memory.x then
      return false
    end
    if memory.sees then
      -- It has just lost them, maybe from afar: now it goes there.
      memory.sees = false
      me:go(memory.x, memory.y, memory.z, speed)
      me:search()
    elseif memory.looked then
      memory.looked = memory.looked + 1
      if memory.looked > LOOKS then
        me.memory = {}
        return false
      end
      me:search()
      me:turn(TURNS)
    else
      if me.way == "arrived" or me.way == "none" then
        memory.looked = 0
        me:stop()
      end
      me:search()
    end
    return true
  end,
})

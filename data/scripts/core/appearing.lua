-- Which creatures appear where and when (specification/MOBS.md, Where and when creatures appear;
-- game-mechanics/CREATURES.md, Creatures: appearing and vanishing, Hostile creatures: spawn
-- limits, Friendly creatures and wolves). How birds do is in birds.lua. Times are in ticks, 20 to a
-- second, distances in blocks. In which biomes a kind lives and how large its groups are is `home`
-- and `group` in creatures.lua.
--
-- There can be any number of players, so everything here is said for each of them.
--
-- `land` is what the game finds out for this script and does for it. Random numbers:
--   land:whole(least, most)   a whole number between them, each equally likely
--   land:pick(count)          the same from 1 to count; nil if count is 0
--   land:chunk()              the x and z of the lowest corner of a random chunk that is loaded,
--                             with all around it; nil if there is none
-- What is there:
--   land.kinds                all kinds of creatures, each with id, nature ("friendly", "neutral",
--                             "hostile" or "bird"), swims, home (home.plains is true if it lives
--                             in the plains), least and most (creatures in a group)
--   land:biome(x, z)          the name of the biome
--   land:highest(x, z, below) the highest block there, or the highest below a level: its y, its id
--                             and "leaves", "plant" or "other"; nil if there is none
--   land:water(x, y, z)       how many blocks of water lie on each other from there down
--   land:floor(x, z)          the y of a random place in that column, above or under the ground,
--                             with a block below that `carries_hostile`; nil if there is none
--   land:players()            how many players there are, numbered from 1
--   land:count(player, nature, within)  how many creatures of a nature are that near to a player
-- A place for a creature:
--   land:room(kind, young, x, y, z)  a place for one in that block, turned in a random way, with
--                             no block, fire or lava in its room, and only water around one that
--                             swims and none around others; nil if there is no room
--   land:apart(player, place) how far the place is from a player
--   land:light(place)         how bright it is there at this time of day, from 0 to 15, and how
--                             much of that comes from blocks. A light that a player holds is left
--                             out, so it can only be asked farther than 15 from every player
--   land:appears(place)       the creature appears there; false if another one is in the way

local AROUND = 128
local TOO_NEAR = 24

local CHUNK = 16
local CHUNKS_FOR_A_GROUP = 8
local YOUNG_ONE_IN = 16
local NEW_GROUP_EVERY = 4 * 60 * 20
local ENOUGH_FRIENDLY = 16

-- The most hostile creatures around a player, and the chance that one comes for a player in each
-- second, as one in so many. None come on peaceful.
local MOST_HOSTILE = { easy = 8, medium = 16, hard = 32 }
local HOSTILE_ONE_IN = { easy = 12, medium = 10, hard = 8 }
local DARK_ENOUGH = 7

-- How long a search goes on where hardly any place fits: the columns tried for each creature of
-- a group, the chunks tried for a new group and the columns tried for a hostile creature, the last
-- two one in each tick.
local COLUMNS_TRIED = 16
local CHUNKS_TRIED = 64
local HOSTILE_COLUMNS_TRIED = 64

local GROUNDS = {
  ["wanderlands:block:grass_block"] = true,
  ["wanderlands:block:sand"] = true,
}

-- Asked once: how often is this script asked?
--
-- new_group_every: the time from one new group that may come near a player to the next
-- new_group_tries: in how many ticks `new_group` is asked for it, until it says that one came
-- hostile_tries: in how many ticks `hostile` is asked for one that is due, until it came
-- hostile_around: how near hostile creatures count towards the most a player can have around them
function rules()
  return {
    new_group_every = NEW_GROUP_EVERY,
    new_group_tries = CHUNKS_TRIED,
    hostile_tries = HOSTILE_COLUMNS_TRIED,
    hostile_around = AROUND,
  }
end

-- Asked once for each difficulty ("peaceful", "easy", "medium" or "hard"): how many hostile
-- creatures can be around a player at most, and with which chance does one fall due for a player
-- in a tick, as one in so many? None falls due for a player with that many around them; it spreads
-- the chance of a second over its ticks, so that they come at any moment.
function hostile_most(difficulty)
  local most = MOST_HOSTILE[difficulty]
  if not most then
    return 0
  end
  return most, HOSTILE_ONE_IN[difficulty] * 20
end

-- Asked once for each case: can a hostile creature appear on top of a solid block?
--
-- full: whether it fills its whole square, top included
-- see_through: whether it can be seen through, as glass and leaves
function carries_hostile(full, see_through)
  return full and not see_through
end

-- Whether a hostile creature can appear in this light. The light of blocks keeps them away,
-- however faint it is.
function is_dark(light, from_blocks)
  return from_blocks == 0 and light <= DARK_ENOUGH
end

local function one_in(land, count)
  return land:whole(1, count) == 1
end

-- A random column of the chunk at (x, z).
local function column_in(land, x, z)
  local across = land:whole(0, CHUNK - 1)
  return x + across, z + land:whole(0, CHUNK - 1)
end

-- A place on the surface: on the grass block or sand, with nothing but leaves and plants above.
local function place_on_land(land, kind, young, x, z)
  local y, id, what = land:highest(x, z)
  while what == "leaves" or what == "plant" do
    y, id, what = land:highest(x, z, y)
  end
  if not y or not GROUNDS[id] then
    return nil
  end
  return land:room(kind, young, x, y + 1, z)
end

-- A place at any depth of the water that lies open to the sky.
local function place_in_sea(land, kind, young, x, z)
  local top = land:highest(x, z)
  local depth = top and land:pick(land:water(x, top, z))
  return depth and land:room(kind, young, x, top + 1 - depth, z)
end

-- A place somewhere in the column, above or under the ground, however bright it is there.
local function place_on_full_ground(land, kind, young, x, z)
  local y = land:floor(x, z)
  return y and land:room(kind, young, x, y, z)
end

-- A group of one kind appears in the chunk at (chunk_x, chunk_z), in places that `allowed` lets
-- through. Gives whether any came: fewer than drawn do where there is not enough room.
local function group(land, chunk_x, chunk_z, allowed)
  local here = land:biome(column_in(land, chunk_x, chunk_z))
  local suited = {}
  for _, kind in land.kinds do
    if kind.home[here] then
      table.insert(suited, kind)
    end
  end
  local kind = suited[land:pick(#suited)]
  if not kind then
    return false
  end
  local came = false
  for _ = 1, land:whole(kind.least, kind.most) do
    local young = kind.nature == "friendly" and one_in(land, YOUNG_ONE_IN)
    for _ = 1, COLUMNS_TRIED do
      local x, z = column_in(land, chunk_x, chunk_z)
      local place = nil
      if kind.home[land:biome(x, z)] then
        local find = if kind.swims then place_in_sea else place_on_land
        place = find(land, kind, young, x, z)
      end
      if place and allowed(place) and land:appears(place) then
        came = true
        break
      end
    end
  end
  return came
end

-- Asked once for each chunk of the land, when it is first made: its creatures appear. (x, z) is
-- its lowest corner.
function new_land(land, x, z)
  if one_in(land, CHUNKS_FOR_A_GROUP) then
    group(land, x, z, function()
      return true
    end)
  end
end

-- Asked when a new group is due, so that hunting does not empty the land: did one come near a
-- player with few friendly creatures around them?
function new_group(land)
  local lonely = {}
  for player = 1, land:players() do
    if land:count(player, "friendly", AROUND) < ENOUGH_FRIENDLY then
      table.insert(lonely, player)
    end
  end
  local player = lonely[land:pick(#lonely)]
  local x, z = land:chunk()
  if not player or not x then
    return false
  end
  return group(land, x, z, function(place)
    for other = 1, land:players() do
      if land:apart(other, place) <= TOO_NEAR then
        return false
      end
    end
    return land:apart(player, place) <= AROUND
  end)
end

local hostile_kinds

-- Asked when a hostile creature is due for `player`, who has fewer than `most` around them: did it
-- come? One random column is tried.
function hostile(land, player, most)
  if not hostile_kinds then
    hostile_kinds = {}
    for _, kind in land.kinds do
      if kind.nature == "hostile" then
        table.insert(hostile_kinds, kind)
      end
    end
  end
  local chunk_x, chunk_z = land:chunk()
  local kind = hostile_kinds[land:pick(#hostile_kinds)]
  if not chunk_x or not kind then
    return false
  end
  local x, z = column_in(land, chunk_x, chunk_z)
  local place = place_on_full_ground(land, kind, false, x, z)
  if not place or land:apart(player, place) > AROUND then
    return false
  end
  for other = 1, land:players() do
    local apart = land:apart(other, place)
    if apart <= TOO_NEAR then
      return false
    end
    if apart <= AROUND and other ~= player and land:count(other, "hostile", AROUND) >= most then
      return false
    end
  end
  -- The light last: it takes the longest to work out.
  return is_dark(land:light(place)) and land:appears(place)
end

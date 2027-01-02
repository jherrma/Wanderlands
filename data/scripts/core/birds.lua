-- How the birds in the trees live: when they come and go, how long they sit, what drives them off
-- and where they fly (specification/BIRDS.md; game-mechanics/BIRDS.md). Which kinds there are and
-- how they look is in creatures.lua, when they are heard in calling.lua. Times are in ticks, 20 to
-- a second, distances in blocks, directions in radians.
--
-- There can be any number of players: birds come for each of them.
--
-- `bird` is what the game finds out for this script about one bird, and does for it:
--   bird:whole(least, most)   a random whole number between them, each equally likely
--   bird:direction()          a random direction
--   bird:away()               the direction away from the nearest player who is alive; nil if there
--                             is none
--   bird:seat(within, apart)  looks for another seat that near: a random one, farther than `apart`
--                             from every player who is alive, with a free way to it, straight or
--                             over what stands between. Gives whether there is one
-- `trees` is the same for the trees around one player:
--   trees:whole(least, most), trees:direction()  as above
--   trees:count(by_night, within)  how many birds of the night, or of the day, are that near
--   trees:seat(kind, nearest, farthest)  looks at a random column up to that far away: the number
--                             of the seat there; nil if there is none with room for that kind, or
--                             one that is nearer or farther than that. Kinds are numbered from 1
--   trees:appears(seat, direction, ticks)  a bird appears there and sits for that time

local SECOND = 20

-- The highest block of a column is a seat if it is this one and the air above is free.
local SEATS_ON = "wanderlands:block:leaves"

local SITS = { 5 * SECOND, 20 * SECOND }
local NEXT_SEAT = 16
local SHY = 4

local NEAREST = 16
local FARTHEST = 64
local ENOUGH_BY_DAY = 8
local OWL_ONE_IN = 4
-- How many random columns are tried for a bird that is due: it ends the search where there are
-- hardly any trees.
local COLUMNS_TRIED = 64

-- Asked once: what holds for all birds?
--
-- day: `lasts`, `dusk_at` and `twilight_lasts` as in daylight.lua, and `dawn_at`
--
-- seats_on: the block they sit on
-- shy: a player this near drives a sitting bird off
-- speed: how fast they fly, in blocks per second
-- climbs: how far one that leaves flies up for each block ahead. No spec gives it
-- gone: one that leaves is gone when it is farther than this from every player
-- around, day_birds, day_bird_one_in: while birds of the day come and fewer than so many are that
--   near to a player, one falls due for that player with this chance in each tick, one in so many,
--   so that they come one after another. No spec gives the chance
-- by_day, by_night: when the birds of the day and those of the night are about
--   comes_at, comes_for: they are from this time of the day on, and new ones come for this long
--   goes_at, goes_for: from this time of the day on they leave, each at some moment within this
--     long, as `leaves_in` says. One that is still there after that leaves at once
function rules(day)
  local dawn, dusk, twilight = day.dawn_at, day.dusk_at, day.twilight_lasts
  -- Birds of the day come all day long, so that a player who reaches trees later finds them too.
  local till_dusk = (dusk - dawn) % day.lasts
  return {
    seats_on = SEATS_ON,
    shy = SHY,
    speed = 6,
    climbs = 0.35,
    gone = 32,
    around = FARTHEST,
    day_birds = ENOUGH_BY_DAY,
    day_bird_one_in = SECOND,
    by_day = { comes_at = dawn, comes_for = till_dusk, goes_at = dusk, goes_for = twilight },
    by_night = { comes_at = dusk, comes_for = twilight, goes_at = dawn, goes_for = twilight },
  }
end

-- Asked when a bird begins to sit: for how long does it?
function sits(bird)
  return bird:whole(SITS[1], SITS[2])
end

-- Asked when a bird has to move on: does it fly ("flies", to the seat it found), leave for good
-- ("leaves") or sit on, and then for how long?
--
-- why: "restless"   it sat for its time
--      "hurt"       it is hurt
--      "seat_gone"  the block it sat on is gone
--      "near"       a player is as near as `shy`
--      "lost"       it flew, and a block is in its way or its new seat is gone
function moves_on(bird, why)
  if bird:seat(NEXT_SEAT, SHY) then
    return "flies"
  end
  return if why == "restless" then sits(bird) else "leaves"
end

-- Asked once the time of a bird is over: in how many ticks does it leave? `left` is what is left
-- of `goes_for`, at least 1.
function leaves_in(bird, left)
  return bird:whole(0, left - 1)
end

-- Asked when a bird leaves for good, and again when it can fly neither on nor up (`blocked`):
-- in which direction?
function leaves_to(bird, blocked)
  return not blocked and bird:away() or bird:direction()
end

-- A bird of one of `kinds` kinds appears, each equally likely; gives whether it found a seat.
local function appears(trees, kinds)
  local kind = trees:whole(1, kinds)
  for _ = 1, COLUMNS_TRIED do
    local seat = trees:seat(kind, NEAREST, FARTHEST)
    if seat then
      trees:appears(seat, trees:direction(), sits(trees))
      return true
    end
  end
  return false
end

-- Asked when a bird of the day is due for a player: it appears if it can. `kinds` is how many kinds
-- there are of them.
function day_bird(trees, kinds)
  appears(trees, kinds)
end

-- Asked once for each player while birds of the night come: in how many ticks is one due? nil if
-- none is this time. A player who enters the world later has that share of the chance, so that
-- leaving and entering it again gives no more owls.
--
-- left: how long they still come
-- lasts: how long they come in all
function owl_in(trees, left, lasts)
  if trees:whole(1, OWL_ONE_IN * lasts) > left then
    return nil
  end
  return trees:whole(0, left - 1)
end

-- Asked when a bird of the night is due for a player, and again in each tick while they still come,
-- until this gives true: is it settled?
--
-- kinds: how many kinds there are of them
-- dead: whether the player is dead, for whom none comes until they return
function owl(trees, kinds, dead)
  if trees:count(true, FARTHEST) > 0 then
    return true
  end
  return not dead and appears(trees, kinds)
end

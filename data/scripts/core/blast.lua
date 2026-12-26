-- How creatures laugh and blow themselves up, and what the blast does (specification/MOBS.md,
-- The cackler's blast; game-mechanics/CREATURES.md, The cackler's blast). Times are in ticks, 20
-- to a second, distances in blocks. The numbers of a kind that does so are `blasts` in
-- creatures.lua. Which blocks survive every blast is in blocks.lua, and whom damage hurts and a
-- blast pushes in hits.lua.

-- Asked for each player: does a creature that blows itself up heed them?
function heeds(dead, creative)
  return not dead and not creative
end

-- Asked in each tick for such a creature that hunts: does it stop and laugh?
--
-- sees: whether it sees the player it hunts
-- apart: how far away the nearest player is whom it heeds; math.huge if there is none
-- near: how near they have to be for its kind
function laughs(sees, apart, near)
  return sees and apart <= near
end

-- Asked in each tick for one that laughs.
--
-- since: how long it has laughed, 1 or more
-- lasts: how long its kind laughs
-- apart: as above
-- far: how far away its kind lets them go
--
-- "calms": it stops, and hunts again
-- "explodes": the blast goes off, and it is gone
-- nil: it laughs on
function laughs_on(since, lasts, apart, far)
  if apart > far then
    return "calms"
  end
  return if since >= lasts then "explodes" else nil
end

-- Asked for each block near the first blast of a kind: what becomes of it? The game keeps the
-- answers. Items and arrows that lay where blocks go are gone too.
--
-- x, y, z: how many blocks it is from the one in which the blast goes off
-- destroys: how far the blast destroys blocks
-- leaves_nothing: how far, corners included, they leave nothing
--
-- "stays", "goes" (it leaves nothing) or "drops" (it leaves what the right tool gets of it)
function takes(x, y, z, destroys, leaves_nothing)
  if x * x + y * y + z * z > destroys * destroys then
    return "stays"
  end
  local corners = math.max(math.abs(x), math.abs(y), math.abs(z))
  return if corners <= leaves_nothing then "goes" else "drops"
end

-- Asked for each living thing within the reach of a blast: how much does it take from them, and
-- how far does it push them? Blocks between them and the blast shield nobody.
--
-- near: how near they are: 1 at its centre, 0 where it reaches no farther
-- damage: what it takes at its centre on the current difficulty
-- push: how far it pushes at its centre
function hurts(near, damage, push)
  return damage * near, push * near
end

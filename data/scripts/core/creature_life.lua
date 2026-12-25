-- How creatures heal, and what they leave when they die (specification/MOBS.md,
-- Health and death, What creatures drop; game-mechanics/CREATURES.md, Health and
-- air, Drops and produce, Hostile creatures: drops).

local HEALS_EVERY = 160 -- ticks, 20 to a second

-- Asked in each tick for a creature that is hurt: how many health points does it
-- get back now? ticks: how long it has been hurt, or since it last got some back.
function heal(ticks)
  if ticks >= HEALS_EVERY then
    return 1
  end
  return 0
end

-- What a creature leaves, as a list of { item = , count = }, once it has faded
-- away.
--
-- lines: the drops of its kind, each with item, chance (in percent), least and
--   most, and cooked, the item instead if it died burning
-- young: whether it is young
-- burning: whether it died burning
-- whole(least, most): a random whole number between them, each equally likely
function leaves(lines, young, burning, whole)
  local left = {}
  if young then
    return left
  end
  for _, line in ipairs(lines) do
    -- Each is rolled on its own.
    if whole(1, 100) <= line.chance then
      local item = burning and line.cooked or line.item
      table.insert(left, { item = item, count = whole(line.least, line.most) })
    end
  end
  return left
end

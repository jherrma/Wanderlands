-- How damage hurts, for the player and creatures alike (specification/TOOLS-AND-WEAPONS.md,
-- The damage rule; game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures, Short protection
-- and push back). Times are in ticks, 20 to a second, distances in blocks, hurts in health
-- points. The game asks all of this once, when it has loaded the scripts, and keeps the
-- answers. How much each thing hurts is said where that thing is.

local PROTECTION = 10

-- What holds for every hit.
--
-- hand: what a hit takes with the bare hand, or with an item that says nothing of it
-- push_back: how far a hit pushes its target away from what hit it. A block stops it
function rules()
  return { hand = 1, push_back = 1 }
end

-- Asked for each case there is: what does damage do to a living thing?
--
-- case.source: "hit" (a blow, a bite or an arrow), "blast", "landed_block", "fall", "starving",
--   "drowning", "poisoning", "lava", "fire" or "burning"
-- case.player: it is a player, not a creature
-- case.creative: it is a player in creative mode
-- case.protected: it took damage a moment ago, and the protection from that still lasts
-- case.safe: it is a player who sleeps, or who returned after death a moment ago
-- case.nothing: the damage is 0 points
--
-- It answers:
-- hurts: does it lose the points?
-- protects: for how many ticks is it protected from now on? 0 leaves the protection it has
-- pushes: does a hit or a blast push it away?
function hit(case)
  local poisoning = case.source == "poisoning"
  local hurts = not (case.creative or case.safe or case.nothing)
    and (poisoning or not case.protected)
  return {
    hurts = hurts,
    protects = if hurts and not poisoning then PROTECTION else 0,
    -- In creative mode a blast does not hurt, but still pushes.
    pushes = hurts or (case.creative and case.source == "blast"),
  }
end

-- How leaves without a log decay (specification/BLOCKS.md, Trees: Leaves; game-mechanics/MISC.md,
-- Trees: leaves and saplings). Times are in ticks, 20 to a second. What a `block` can be asked and
-- what `becomes` can answer is explained in TOOLS.md, Scripting: Blocks over time.

-- Asked once: when do leaves decay?
--
-- held_by: the block that keeps leaves from decaying
-- within: how many steps from face to face, through leaves only, it may be away, from 1 to 16.
--   World generation grows crowns for 6 steps: with fewer, new trees would lose leaves
-- chance, out_of: in each tick, leaves that nothing holds decay with a chance of `chance` in
--   `out_of`. Each has a draw of its own, so they go one after another
function decays()
  return { held_by = "wanderlands:block:log", within = 6, chance = 3, out_of = 4096 }
end

-- Asked for leaves that decay now: what becomes of them? They go like leaves broken with the
-- scissors.
function becomes()
  return { take = true, gives = "right_tool" }
end

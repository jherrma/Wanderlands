-- When creatures are heard by themselves (specification/SOUND.md, Creatures; specification/
-- BIRDS.md, What the player hears; game-mechanics/SOUND.md, Reach and timing). How often a kind
-- calls and chitters is `calls` and `chitters` in creatures.lua: in each tick with a chance of one
-- in that many. The game asks all of this once, when it has loaded the scripts, and keeps the
-- answers. The sound of a creature that is hurt, dies, strikes, shoots or laughs comes with that.

-- Asked for each case there is: does a creature call now and then?
--
-- flies: whether it is a bird
-- sits: whether it is a bird that sits
-- dying: whether it has died and is falling over
function calls(flies, sits, dying)
  return not dying and (sits or not flies)
end

-- Asked for each case there is: does a creature whose kind chitters do so now and then?
--
-- hunts: whether it hunts a player
-- dying: as above
function chitters(hunts, dying)
  return hunts and not dying
end

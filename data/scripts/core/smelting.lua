-- How the furnace works (specification/RECIPES.md, The furnace; game-mechanics/FURNACE.md,
-- Furnace). Times are in ticks, 20 to a second. What it makes of what is in furnace.lua, and how
-- long each fuel burns is in items.lua. The game asks all of this once, when it has loaded the
-- scripts, and keeps the answers.

-- What holds for every furnace.
--
-- smelting_time: how long an input takes to become its output
-- takes: what a player can put into each slot: "anything", "fuel" or "nothing". Whatever lies in
--   a slot can always be taken out
-- new_input_starts_over: whether what was done of an input is lost when a player takes it out
function rules()
  return {
    smelting_time = 10 * 20,
    takes = { input = "anything", fuel = "fuel", output = "nothing" },
    new_input_starts_over = true,
  }
end

-- Asked for each case there is: what does a furnace do in one tick?
--
-- furnace.burning: a fuel item burns in it
-- furnace.smeltable: a furnace recipe takes what lies in the input slot
-- furnace.room: the output slot has room for what that becomes; false without such an input
-- furnace.fuel: something that burns lies in the fuel slot
-- furnace.creative: the player is in creative mode
--
-- It answers with yes (true) or no (false) to each of these:
-- lights: does it light the next fuel item, which then burns for its whole time? Only one that
--   has fuel and does not burn yet can
-- burns: does its fire burn down by this tick?
-- smelts: does the input get on by this tick? Only one with room for the output can. Otherwise
--   what was done of it stays as it is
-- uses_fuel: does a fuel item that it lights leave its slot?
-- uses_input: is an input used up when it has become its output?
function work(furnace)
  local can_smelt = furnace.smeltable and furnace.room
  local lights = can_smelt and furnace.fuel and not furnace.burning
  local burns = furnace.burning or lights
  return {
    lights = lights,
    burns = burns,
    smelts = burns and can_smelt,
    uses_fuel = not furnace.creative,
    uses_input = not furnace.creative,
  }
end

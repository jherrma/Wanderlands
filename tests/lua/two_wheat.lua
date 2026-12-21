-- A script recipe of our own: two of "test:wheat" side by side in the top row
-- make three "test:bread".
function craft(grid)
  local a, b = grid.slots[1], grid.slots[2]
  if a and b and a.id == "test:wheat" and b.id == "test:wheat" then
    return "test:bread", 3
  end
end

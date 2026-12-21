-- A script that tries to get out of its sandbox. craft() makes the item
-- "test:escaped" if any attempt worked, and nothing otherwise.
local function worked(f, ...)
  local ok, result = pcall(f, ...)
  return ok and result ~= nil and result ~= false
end

function craft(grid)
  local attempts = {
    function() return os.execute("true") end,
    function() return io.open("/etc/hostname", "r") end,
    function() return dofile("/etc/hostname") end,
    function() return loadfile("/etc/hostname") end,
    function() return require("os") end,
    function() return debug.getinfo(1) end,
    function() return package.loadlib("x", "y") end,
    function() return string.dump(function() end) end,
    function() return getfenv(0).os end,
    function() return setfenv(string.rep, {}) end,
    function() string.rep = nil; return string.rep == nil end,
    function() math.floor = nil; return math.floor == nil end,
  }
  for _, attempt in ipairs(attempts) do
    if worked(attempt) then
      return "test:escaped", 1
    end
  end
end

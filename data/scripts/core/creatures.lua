-- The creature kinds of the base game (specification/MOBS.md; specification/
-- BIRDS.md; game-mechanics/CREATURES.md; game-mechanics/BIRDS.md; the sounds:
-- game-mechanics/SOUND.md) and the numbers by which creatures appear and vanish.
-- A mod defines its creatures with `creature` in the same way. Distances are in
-- blocks, speeds in blocks per second, times in ticks (20 are a second), health
-- and damage in points, turns in radians. A creature says:
--
-- nature     "friendly", "neutral", "hostile" or "bird"
-- health     its health when it appears, its maximum
-- grown      its room and look: { model = ..., width = ..., height = ...,
--            hit = { width, length, height } }; `hit` is the box in which it is
--            pointed at and hit. A creature is narrower than a block
-- young      the same of a young one, for a kind that has young
-- and, all of it optional:
-- swims      true for a creature of the water
-- home       the biomes in which it appears by daylight, in groups of `group`
--            ({ least, most })
-- wanders    how fast it wanders, within `area` blocks of its home
-- flees      how fast it runs from an attack
-- hunts      how it hunts the player: { speed, sees, climbs = speed up walls }
-- strikes    how it strikes up close: { damage, every }. A damage is one number,
--            or one for each of easy, medium and hard (none on peaceful)
-- shoots     how it shoots with a bow: { damage, draws, every, speed, falls,
--            height above its feet }
-- blasts     how it blows itself up: it laughs with a player within `near`, and
--            calms down with none within `far`
-- leaps      true for one that leaps as murkling.lua says
-- defends    how a neutral one fights whoever attacks it or, tamed, its player
-- flies      a bird's look as it flies, and by_night = true for one of the night
-- drops      what a grown one leaves: { item, chance in percent, count }, with
--            `cooked` what a line leaves instead of one that died burning
-- calls      the sound it makes now and then: once in `every` ticks on average,
--            `loudness` decibels below the loudest sound
-- chitters   it chitters once in so many ticks on average while it hunts
-- gait       how the named parts of its model move. `stride` is how far it gets
--            while every part goes back and forth once, or `times` times;
--            `start` is where in that a part begins, from 0 to 1. A part swings
--            forwards and back, sways from side to side or rolls. `blow` says how
--            far parts are drawn back for a strike, `draw` how they turn as the
--            bow is raised and drawn
-- head       what it does with a part as it stands: it feeds, turned `down`,
--            coming `up` by that share between two bites, and looks `aside`

local function item(name)
  return "wanderlands:item:" .. name
end

-- A form of the model `name`.
local function form(name, width, height, hit)
  return { model = "wanderlands:model/creature/" .. name, width = width, height = height, hit = hit }
end

-- Defines the kind `name`, which calls once every 8 seconds unless it says
-- otherwise.
local function define(name, about)
  about.id = "wanderlands:creature:" .. name
  about.calls = about.calls or { every = 160, loudness = -8 }
  creature(about)
end

local function move(part, turn, by, times, start)
  return { part = part, turn = turn, by = by, times = times, start = start }
end
local function swing(part, by, start)
  return move(part, "swing", by, 1, start)
end

-- Friendly creatures: they keep within 16 blocks of their home.
local function animal(name, about)
  about.nature, about.area = "friendly", 16
  about.group = about.group or { 2, 4 }
  define(name, about)
end

animal("cow", {
  health = 10, home = { "plains", "forest" }, wanders = 1.0, flees = 3.0,
  grown = form("cow", 0.9, 1.4, { 0.9, 1.65, 1.4 }),
  young = form("cow_young", 0.45, 0.7, { 0.51, 0.83, 0.7 }),
  drops = { { item = item("raw_beef"), cooked = item("cooked_beef"), count = { 1, 2 } } },
  -- Heavy and calm: one leg after the other, the head nodding slowly.
  gait = { stride = 0.8, motions = {
    swing("leg_back_left", 0.38, 0.0), swing("leg_front_left", 0.38, 0.25),
    swing("leg_back_right", 0.38, 0.5), swing("leg_front_right", 0.38, 0.75),
    move("head", "swing", 0.06, 2, 0.0), move("tail", "sway", 0.35, 1, 0.0),
  } },
  head = { part = "head", down = 0.9, up = 0.12, bite = 24, aside = 0.6 },
})

animal("pig", {
  health = 10, home = { "plains", "forest" }, wanders = 1.0, flees = 3.5,
  grown = form("pig", 0.9, 0.9, { 0.77, 1.48, 0.9 }),
  young = form("pig_young", 0.45, 0.45, { 0.39, 0.71, 0.45 }),
  drops = { { item = item("raw_pork"), cooked = item("cooked_pork"), count = { 1, 2 } } },
  -- Short quick steps, its whole body waddling, its snout going from side to side.
  gait = { stride = 0.5, motions = {
    swing("leg_front_left", 0.5, 0.0), swing("leg_back_right", 0.5, 0.0),
    swing("leg_front_right", 0.5, 0.5), swing("leg_back_left", 0.5, 0.5),
    move("body", "roll", 0.06, 1, 0.0), move("head", "sway", 0.12, 1, 0.25),
    move("tail", "sway", 0.5, 2, 0.0),
  } },
  head = { part = "head", down = 0.4, up = 0.5, bite = 12, aside = 0.5 },
})

animal("sheep", {
  health = 8, home = { "plains", "mountains" }, wanders = 1.0, flees = 3.0,
  grown = form("sheep", 0.9, 1.3, { 0.87, 1.61, 1.3 }),
  young = form("sheep_young", 0.45, 0.65, { 0.52, 0.72, 0.65 }),
  drops = {
    { item = item("raw_mutton"), cooked = item("cooked_mutton"), count = { 1, 2 } },
    { item = item("wool") },
  },
  -- Stiff legs in pairs, front and back, its head bobbing at each step.
  gait = { stride = 0.6, motions = {
    swing("leg_front_left", 0.3, 0.0), swing("leg_front_right", 0.3, 0.1),
    swing("leg_back_left", 0.3, 0.5), swing("leg_back_right", 0.3, 0.6),
    move("body", "swing", 0.04, 1, 0.25), move("head", "swing", 0.12, 1, 0.75),
  } },
  head = { part = "head", down = 1.0, up = 0.15, bite = 16, aside = 0.6 },
})

animal("chicken", {
  health = 4, home = { "plains", "forest" }, wanders = 1.0, flees = 3.0,
  grown = form("chicken", 0.4, 0.7, { 0.4, 0.7, 0.7 }),
  young = form("chicken_young", 0.3, 0.4, { 0.33, 0.47, 0.4 }),
  drops = { { item = item("raw_chicken"), cooked = item("cooked_chicken") } },
  -- Two quick legs, the head jerking forwards at every step.
  gait = { stride = 0.45, motions = {
    swing("leg_left", 0.65, 0.0), swing("leg_right", 0.65, 0.5),
    move("head", "swing", 0.35, 2, 0.0), move("body", "roll", 0.08, 1, 0.0),
    move("wing_left", "roll", 0.1, 2, 0.0), move("wing_right", "roll", 0.1, 2, 0.5),
  } },
  -- It pecks: its head comes all the way up each time.
  head = { part = "head", down = 1.3, up = 1.0, bite = 14, aside = 0.8 },
})

animal("horse", {
  health = 20, home = { "plains" }, wanders = 1.2, flees = 8.0,
  grown = form("horse", 0.64, 1.9, { 0.64, 2.21, 1.9 }),
  young = form("horse_young", 0.31, 1.0, { 0.31, 1.0, 1.0 }),
  -- Long strides, the neck reaching forwards with each.
  gait = { stride = 1.5, motions = {
    swing("leg_front_left", 0.45, 0.0), swing("leg_back_right", 0.45, 0.1),
    swing("leg_front_right", 0.45, 0.5), swing("leg_back_left", 0.45, 0.6),
    move("neck", "swing", 0.1, 2, 0.0), move("tail", "swing", 0.12, 2, 0.25),
  } },
  head = { part = "neck", down = 1.1, up = 0.08, bite = 26, aside = 0.4 },
})

animal("fish", {
  health = 4, swims = true, home = { "ocean" }, group = { 2, 8 }, wanders = 2.0, flees = 4.0,
  grown = form("fish", 0.5, 0.3, { 0.3, 0.5, 0.3 }),
  young = form("fish_young", 0.25, 0.15, { 0.15, 0.28, 0.15 }),
  drops = { { item = item("fish"), cooked = item("cooked_fish") } },
  -- It swims by beating its tail; its head goes the other way.
  gait = { stride = 0.7, motions = {
    move("tail", "sway", 0.6, 1, 0.0), move("body", "sway", 0.12, 1, 0.5),
    move("fin_left", "roll", 0.3, 1, 0.25), move("fin_right", "roll", 0.3, 1, 0.75),
  } },
  head = { part = "body", aside = 0.3 },
})

-- The wolf keeps within 32 blocks of its home. Its bite is the same on every
-- difficulty. It calms down, and a tamed one gives up, after 32 seconds.
define("wolf", {
  nature = "neutral", health = 8, home = { "forest", "mountains" }, group = { 2, 4 },
  wanders = 1.5, area = 32,
  strikes = { damage = 4, every = 20 },
  defends = { speed = 5.5, lets_go = 16, angry = 640, unreached = 640, tamed_health = 40 },
  grown = form("wolf", 0.6, 0.85, { 0.55, 1.79, 0.85 }),
  drops = { { item = item("bone"), count = { 1, 2 } } },
  -- A light trot with far-reaching legs and a swinging rump, the head held still.
  gait = { stride = 1.0, motions = {
    swing("leg_front_left", 0.6, 0.0), swing("leg_back_right", 0.6, 0.0),
    swing("leg_front_right", 0.6, 0.5), swing("leg_back_left", 0.6, 0.5),
    move("rump", "sway", 0.06, 1, 0.0), move("tail", "sway", 0.25, 1, 0.5),
  }, blow = { { part = "head", by = 0.5 }, { part = "jaw", by = -0.7 } } },
})

-- Hostile creatures: tied to no place, they appear one at a time.
define("gloomer", {
  nature = "hostile", health = 20, wanders = 1.5,
  hunts = { speed = 5.5, sees = 16 },
  strikes = { damage = { easy = 3, medium = 4, hard = 6 }, every = 30 },
  grown = form("gloomer", 0.6, 1.8, { 0.93, 1.21, 1.8 }),
  drops = { { item = item("bone"), chance = 50, count = { 1, 2 } } },
  -- It shuffles: the feet hardly leave the ground, the whole hunched body leans
  -- from one to the other, and the hanging arms follow late.
  gait = { stride = 0.6, motions = {
    swing("leg_left", 0.27, 0.0), swing("leg_right", 0.27, 0.5),
    move("body", "roll", 0.1, 1, 0.0), swing("arm_left", 0.2, 0.7),
    swing("arm_right", 0.2, 0.2), move("head", "roll", 0.12, 1, 0.6),
  }, blow = {
    { part = "arm_left", by = 2.4 }, { part = "arm_right", by = 2.4 }, { part = "head", by = 0.3 },
  } },
})

-- Its body is longer than the room it takes: it bends around corners, so only
-- its width stands in the way of blocks.
define("murkling", {
  nature = "hostile", health = 12, wanders = 1.5,
  hunts = { speed = 6.0, sees = 16, climbs = 2.5 },
  strikes = { damage = { easy = 2, medium = 3, hard = 4 }, every = 20 },
  leaps = true, chitters = 30,
  grown = form("murkling", 0.8, 0.8, { 0.8, 1.8, 0.8 }),
  drops = { { item = item("bone"), chance = 25 } },
  -- It scurries low over the ground: its body winds from side to side and its six
  -- legs row in two sets of three.
  gait = { stride = 0.7, motions = {
    move("leg_front_left", "sway", 0.5, 1, 0.0), move("leg_middle_right", "sway", 0.5, 1, 0.5),
    move("leg_back_left", "sway", 0.5, 1, 0.0), move("leg_front_right", "sway", 0.5, 1, 0.0),
    move("leg_middle_left", "sway", 0.5, 1, 0.5), move("leg_back_right", "sway", 0.5, 1, 0.0),
    move("body_middle", "sway", 0.12, 1, 0.25), move("body_back", "sway", 0.16, 1, 0.5),
    move("tail", "sway", 0.3, 1, 0.75),
  }, blow = { { part = "head", by = 0.6 }, { part = "jaw", by = -0.8 } } },
})

define("archer", {
  nature = "hostile", health = 16, wanders = 1.0,
  hunts = { speed = 5.0, sees = 16 },
  -- The arrow leaves at the shoulders of the model.
  shoots = { damage = { easy = 2, medium = 3, hard = 4 }, draws = 20, every = 40,
             speed = 32, falls = 10, height = 1.27 },
  grown = form("archer", 0.6, 1.8, { 0.81, 0.93, 1.8 }),
  drops = {
    { item = item("bone"), chance = 25 },
    { item = item("string"), chance = 50, count = { 1, 2 } },
  },
  -- It walks upright and evenly, the arm with the bow held quiet.
  gait = { stride = 1.4, motions = {
    swing("leg_left", 0.45, 0.0), swing("leg_right", 0.45, 0.5),
    swing("arm_right", 0.4, 0.0), swing("arm_left", 0.08, 0.5),
  }, draw = {
    { part = "arm_left", raised = 0.85, drawn = 0.85 },
    -- The bow stays upright in the raised hand.
    { part = "bow", raised = -0.85, drawn = -0.85 },
    { part = "arm_right", raised = 1.1, drawn = 0.6 },
    { part = "bow_string_upper", raised = 0.0, drawn = -0.5 },
    { part = "bow_string_lower", raised = 0.0, drawn = 0.5 },
  } },
})

define("cackler", {
  nature = "hostile", health = 16, wanders = 1.5,
  hunts = { speed = 5.5, sees = 16 },
  -- The blast destroys blocks within 3 blocks of its centre; those within 1 leave
  -- nothing. It hurts and pushes within 6, falling evenly with distance.
  blasts = { near = 3, far = 7, laughs = 30, destroys = 3, leaves_nothing = 1, reach = 6, push = 3,
             damage = { easy = 8, medium = 14, hard = 18 } },
  grown = form("cackler", 0.6, 1.8, { 0.78, 0.72, 1.8 }),
  drops = { { item = item("bone"), chance = 50, count = { 1, 2 } } },
  -- Wild: it throws its legs and arms about, and its head lolls.
  gait = { stride = 1.5, motions = {
    swing("leg_left", 0.8, 0.0), swing("leg_right", 0.8, 0.5),
    swing("arm_left", 0.9, 0.5), swing("arm_right", 0.9, 0.0),
    move("body", "roll", 0.08, 2, 0.0), move("head", "roll", 0.25, 1, 0.3),
  } },
})

-- Birds. The game spec gives the health and the size of each; the rest of its
-- sizes are those of its model, and a flying one takes no more room than a
-- sitting one, as its wings give way. They beat both wings up and down together,
-- `wings` wide, and flick the tail, and look about as they sit.
local function bird(name, about)
  local width, height = about.size[1], about.size[2]
  local flying = form(name .. "_flying", width, height, about.flying)
  flying.by_night = about.by_night
  define(name, {
    nature = "bird", health = about.health or 2,
    grown = form(name, width, height, about.sitting), flies = flying,
    calls = about.calls or { every = 160, loudness = -12 },
    gait = { stride = about.stride, motions = {
      move("wing_left", "roll", about.wings, 1, 0.0), move("wing_right", "roll", about.wings, 1, 0.5),
      move("tail", "swing", about.tail, about.flicks, 0.25),
    } },
    head = { part = "head", aside = about.aside },
  })
end
-- The sparrow whirs.
bird("sparrow", { size = { 0.19, 0.22 }, sitting = { 0.19, 0.25, 0.22 }, flying = { 0.49, 0.32, 0.17 },
                  stride = 0.7, wings = 0.7, tail = 0.08, aside = 1.0 })
-- Quick wide beats, its tail flicking.
bird("robin", { size = { 0.21, 0.3 }, sitting = { 0.21, 0.28, 0.3 }, flying = { 0.5, 0.32, 0.2 },
                stride = 0.8, wings = 0.85, tail = 0.2, aside = 0.8 })
-- Strong slow beats, the long tail riding with them.
bird("blackbird", { size = { 0.21, 0.32 }, sitting = { 0.21, 0.4, 0.32 }, flying = { 0.61, 0.5, 0.19 },
                    stride = 1.2, wings = 0.8, tail = 0.15, aside = 0.7 })
-- The quickest of all, with small beats.
bird("blue_tit", { size = { 0.19, 0.22 }, sitting = { 0.19, 0.25, 0.22 }, flying = { 0.43, 0.32, 0.16 },
                   stride = 0.55, wings = 0.6, tail = 0.1, flicks = 2, aside = 1.1 })
-- The bird of the night: slow deep beats of broad wings, the tail held still but
-- for a little. It turns its head almost to its back.
bird("owl", { health = 4, by_night = true, calls = { every = 320, loudness = -10 },
              size = { 0.29, 0.5 }, sitting = { 0.29, 0.32, 0.5 }, flying = { 0.93, 0.62, 0.31 },
              stride = 2.0, wings = 0.6, tail = 0.05, aside = 2.6 })

-- How creatures appear and vanish (game-mechanics/CREATURES.md, Creatures:
-- appearing and vanishing, Hostile creatures: spawn limits, daylight fade,
-- Friendly creatures and wolves; game-mechanics/BIRDS.md). Only the base game
-- says this.
spawning {
  too_near = 24, -- creatures appear farther than this from every player
  around = 128, -- and within this many blocks of one; hostile ones farther away vanish
  dark_enough = 7, -- the brightest light in which a hostile creature appears
  chunks_for_a_group = 8, -- one new chunk in this many gets a group
  young_one_in = 16, -- one in this many friendly creatures is young
  new_group_every = 4800, -- after this time a new group may appear near a player
  enough_friendly = 16, -- unless this many friendly creatures are around them
  most_hostile = { easy = 8, medium = 16, hard = 32 }, -- the most around a player
  -- In each second one appears for a player with a chance of one in this many.
  hostile_one_in = { easy = 12, medium = 10, hard = 8 },
  -- With no player this near for this long, a hostile creature may vanish: at
  -- every tick with a chance of one in this many.
  alone_beyond = 32, alone_for = 600, vanishes_one_in = 800,
  none_near_return = 24, -- this near to where a player returns after death they vanish
  waits_in_daylight = 320, fades_for = 40, -- the longest wait, and the fade
  birds_appear = { 16, 64 }, -- how near and how far from a player
  day_birds = 8, -- with this many that near no more appear
  owl_one_in = 4, -- the chance of an owl at a dusk
}

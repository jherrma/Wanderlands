-- The grass, high grass and flowers of new land (specification/BIOMES.md, The MVP biomes;
-- game-mechanics/BIOMES.md, Grass per biome; game-mechanics/FLOWERS.md, Where flowers grow). As with
-- `land.lua`, only the base game says this, the game asks for it once, and any change changes the
-- plants of every seed. The game finds the places: the top of a grass block on dry land that no cave
-- has opened, each drawn on its own.

function rules()
  return {
    -- On how many places in eight grass and high grass grow, and whether flowers grow. A biome that
    -- is not named has no plants.
    biomes = {
      plains = { grass = 2, high_grass = 1, flowers = true },
      forest = { grass = 1 },
    },

    -- Flowers grow in round patches of one kind, and take the place of grass there.
    flowers = {
      -- One in `patch_one_in` squares of `square` columns a side holds a patch that reaches `radius`
      -- columns from its middle. It lies inside its square.
      square = 8,
      radius = 3,
      patch_one_in = 2,
      -- One in so many places of a patch has a flower.
      flower_one_in = 4,
      -- One in `rare_one_in` patches is of the rare kinds, each as likely as the others.
      rare_one_in = 8,
      common = {
        "wanderlands:block:dandelion",
        "wanderlands:block:poppy",
        "wanderlands:block:azure_bluet",
        "wanderlands:block:oxeye_daisy",
        "wanderlands:block:cornflower",
      },
      rare = {
        "wanderlands:block:red_tulip",
        "wanderlands:block:orange_tulip",
        "wanderlands:block:white_tulip",
        "wanderlands:block:pink_tulip",
      },
    },

    -- One in so many places of the green ring of an oasis has grass.
    oasis_grass_one_in = 4,
  }
end

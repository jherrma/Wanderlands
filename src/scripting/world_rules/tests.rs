use super::*;
use crate::scripting::content::{core, core_errors, world_rules};
use crate::scripting::tests::memory_of;

fn is_block(id: &str) -> bool {
    core().block_data(id).is_some()
}

fn asked(scripts: &WorldScripts) -> (WorldRules, Vec<ScriptError>) {
    WorldRules::ask(&memory_of(64), scripts, &is_block)
}

#[test]
fn every_script_of_world_generation_loads() {
    assert_eq!(core_errors(), []);
    let rules = world_rules();
    assert_ne!(rules.land, LandRules::flat());
    assert!(rules.waters.is_some() && rules.caves.is_some());
    assert!(rules.plants.is_some() && rules.trees.is_some());
}

/// A script of the game, by its place in [`WorldScripts`].
type Slot = fn(&mut WorldScripts) -> &mut (&'static str, &'static str);

const LAND: Slot = |scripts| &mut scripts.land;
const WATERS: Slot = |scripts| &mut scripts.waters;
const CAVES: Slot = |scripts| &mut scripts.caves;
const PLANTS: Slot = |scripts| &mut scripts.plants;
const TREES: Slot = |scripts| &mut scripts.trees;

/// The game's scripts with `right` in the one at `slot` replaced by `wrong`.
fn with(slot: Slot, right: &str, wrong: &str) -> WorldScripts {
    let mut scripts = BuiltIn::WORLD_SCRIPTS;
    let (_, source) = slot(&mut scripts);
    assert!(source.contains(right), "`{right}` is not in the script");
    *source = String::leak(source.replacen(right, wrong, 1));
    scripts
}

// AGENTS.md rule 28: what a script says is checked before the game counts with it, so each of these
// is an error of that script alone, and none a crash. Among them are those that would divide by 0,
// draw one of no kinds, look at too many places or run on for ever.
#[test]
fn a_script_that_makes_no_sense_is_left_out_with_an_error_that_names_it() {
    for (slot, right, wrong) in [
        (LAND, "function rules()", "function rules("),
        (LAND, "function rules()", "function rule()"),
        (
            LAND,
            "return {\n    -- The level",
            "return 5, {\n    -- The level",
        ),
        (LAND, "sea_level = 62", "sea_level = 0/0"),
        (LAND, "sea_level = 62", "sea_level = 62.5"),
        (LAND, "sea_level = 62", "sea_level = 1e9"),
        // With its comma, so that the script has no other error.
        (LAND, "{ biome = \"conifer_forest\" },", ""),
        (LAND, "biome = \"plains\"", "biome = \"meadow\""),
        (LAND, "biomes = BIOMES", "biomes = {}"),
        (LAND, "{ -0.455, 40 }", "{ -1, 40 }"),
        (LAND, "{ -0.455, 40 }", "{ -0.455 }"),
        (LAND, "{ SEA_BELOW, 0.03 }", "{ 0.03, 0.03 }"),
        (LAND, "spurs = 224", "spurs = 0"),
        (LAND, "desert = 116", "dessert = 116"),
        (LAND, "reach = 0.45", "reach = 0"),
        (LAND, "block:gravel", "block:no_such_block"),
        (LAND, "forest = { top = GRASS", "wood = { top = GRASS"),
        (WATERS, "square = 192", "square = 0"),
        (WATERS, "points_above = { 1, 4 }", "points_above = { 4, 4 }"),
        (WATERS, "end_lake = { 14, 40 }", "end_lake = { 40, 14 }"),
        (WATERS, "valley = 160", "valley = 1000"),
        (WATERS, "places = 24", "places = 1e6"),
        (WATERS, "from_river = 16", "from_river = 0"),
        (WATERS, "radius = { 13, 48 }", "radius = 13"),
        (CAVES, "one_in_chunks = 256", "one_in_chunks = 0"),
        (CAVES, "length = { 85, 112 }", "length = { 85, 1000 }"),
        (
            CAVES,
            "wide_half_width = { 4, 19 }",
            "wide_half_width = { 4, 60 }",
        ),
        (CAVES, "wide = 64", "wide = \"far\""),
        (
            CAVES,
            "path_levels = { 1.5, 180 }",
            "path_levels = { 180, 1.5 }",
        ),
        (CAVES, "tries = 32", "tries = 1e9"),
        (PLANTS, "square = 8", "square = 0"),
        (PLANTS, "radius = 3", "radius = 4"),
        (PLANTS, "grass = 2,", "grass = 8,"),
        (PLANTS, "block:poppy", "block:stone"),
        (PLANTS, "rare = {", "rare = {}, others = {"),
        (TREES, "{ trunk = 5, crown = 2 },", ""),
        (TREES, "trunk = 13", "trunk = 1000"),
        (TREES, "pine = 8", "pine = 7"),
        (TREES, "pine = 8", "palm = 8"),
        (TREES, "thin_from = 80", "thin_from = 112"),
        (TREES, "grow = \"wood\"", "grow = \"jungle\""),
        (
            TREES,
            "missing_one_in = { 3, 8 }",
            "missing_one_in = { 0, 8 }",
        ),
        (
            TREES,
            "return CROWNS[tree]",
            "while true do end return CROWNS[tree]",
        ),
        (TREES, "return CROWNS[tree]", "return CROWNS.palm"),
        (TREES, "level = level", "level = 1000"),
    ] {
        let mut scripts = with(slot, right, wrong);
        let (rules, errors) = asked(&scripts);
        let of_script: Vec<&str> = errors.iter().map(|error| error.script.as_str()).collect();
        let (name, _) = *slot(&mut scripts);
        assert_eq!(of_script, [name], "`{wrong}` for `{right}`");
        let left = [
            rules.land != LandRules::flat(),
            rules.waters.is_some(),
            rules.caves.is_some(),
            rules.plants.is_some(),
            rules.trees.is_some(),
        ];
        let others = left.iter().filter(|&&is_there| is_there).count();
        assert_eq!(others, 4, "`{wrong}` for `{right}`: the others stay");
    }
}

// The same scripts with one number changed give other rules, so nothing here is held in the code
// besides.
#[test]
fn a_number_changed_in_a_script_changes_the_rules() {
    for (slot, right, wrong) in [
        (LAND, "from = 0.55", "from = 0.5"),
        (LAND, "desert = 116", "desert = 100"),
        (WATERS, "depth = 4", "depth = 5"),
        (CAVES, "lava_up_to = 10", "lava_up_to = 12"),
        (PLANTS, "grass = 1", "grass = 3"),
        (TREES, "crown <= 2", "crown <= 1"),
    ] {
        let (rules, errors) = asked(&with(slot, right, wrong));
        assert_eq!(errors, []);
        assert_ne!(&rules, world_rules(), "`{wrong}` for `{right}`");
    }
}

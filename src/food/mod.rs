//! Food: the food items and what eating each does
//! (`specification/FOOD-AND-HUNGER.md`, `specification/ITEMS.md`, Food;
//! `game-mechanics/FOOD.md`).
//!
//! Here are the food kinds: their ids, how much each fills the hunger bar
//! and whether it can poison, and which food the furnace cooks into which.
//! Eating is [`crate::player::eating`]; poisoning itself is not written yet.

/// What eating a food does to the hunger bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hunger {
    /// It fills the bar by this many hunger points (`game-mechanics/FOOD.md`).
    Fills(u32),
    /// It cannot be eaten: the raw egg (`specification/FOOD-AND-HUNGER.md`,
    /// Boiled egg).
    NotEdible,
}

/// One food kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoodKind {
    /// The full id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// What eating it does to the hunger bar.
    pub hunger: Hunger,
    /// Whether eating it has a chance to poison the player
    /// (`specification/FOOD-AND-HUNGER.md`, Poisoning).
    pub can_poison: bool,
}

pub const RAW_BEEF_ID: &str = "wanderlands:raw_beef";
pub const RAW_PORK_ID: &str = "wanderlands:raw_pork";
pub const RAW_CHICKEN_ID: &str = "wanderlands:raw_chicken";
pub const RAW_MUTTON_ID: &str = "wanderlands:raw_mutton";
pub const FISH_ID: &str = "wanderlands:fish";
pub const EGG_ID: &str = "wanderlands:egg";
pub const POTATO_ID: &str = "wanderlands:potato";
pub const CARROT_ID: &str = "wanderlands:carrot";
pub const COOKED_BEEF_ID: &str = "wanderlands:cooked_beef";
pub const COOKED_PORK_ID: &str = "wanderlands:cooked_pork";
pub const COOKED_CHICKEN_ID: &str = "wanderlands:cooked_chicken";
pub const COOKED_MUTTON_ID: &str = "wanderlands:cooked_mutton";
pub const COOKED_FISH_ID: &str = "wanderlands:cooked_fish";
pub const BOILED_EGG_ID: &str = "wanderlands:boiled_egg";
pub const BAKED_POTATO_ID: &str = "wanderlands:baked_potato";
pub const BREAD_ID: &str = "wanderlands:bread";
/// Dough: not a food, but the material the furnace bakes into bread
/// (`specification/ITEMS.md`, Materials).
pub const DOUGH_ID: &str = "wanderlands:dough";

/// The raw foods: the meats the farm animals drop, the fish, the egg a
/// chicken lays, and the potato and the carrot harvested from their crops
/// (`specification/ITEMS.md`, Food). None of them is crafted.
pub const RAW_FOODS: &[FoodKind] = &[
    food(RAW_BEEF_ID, Hunger::Fills(3), false),
    food(RAW_PORK_ID, Hunger::Fills(3), true),
    food(RAW_CHICKEN_ID, Hunger::Fills(2), true),
    food(RAW_MUTTON_ID, Hunger::Fills(2), true),
    food(FISH_ID, Hunger::Fills(2), true),
    food(EGG_ID, Hunger::NotEdible, false),
    food(POTATO_ID, Hunger::Fills(1), false),
    food(CARROT_ID, Hunger::Fills(3), false),
];

/// A food kind; the hunger points are from `game-mechanics/FOOD.md`.
const fn food(id: &'static str, hunger: Hunger, can_poison: bool) -> FoodKind {
    FoodKind {
        id,
        hunger,
        can_poison,
    }
}

/// The cooked foods: what the furnace makes of the raw meats, the fish, the
/// egg, the potato and the dough (`specification/ITEMS.md`, Food). Cooked
/// food never poisons (`specification/FOOD-AND-HUNGER.md`, Poisoning).
pub const COOKED_FOODS: &[FoodKind] = &[
    food(COOKED_BEEF_ID, Hunger::Fills(8), false),
    food(COOKED_PORK_ID, Hunger::Fills(8), false),
    food(COOKED_CHICKEN_ID, Hunger::Fills(6), false),
    food(COOKED_MUTTON_ID, Hunger::Fills(6), false),
    food(COOKED_FISH_ID, Hunger::Fills(5), false),
    food(BOILED_EGG_ID, Hunger::Fills(4), false),
    food(BAKED_POTATO_ID, Hunger::Fills(5), false),
    food(BREAD_ID, Hunger::Fills(5), false),
];

/// What the furnace cooks each input into (`game-mechanics/RECIPES.md`,
/// furnace rows; `specification/RECIPES.md`): the input id and the output id.
pub const COOKING: &[(&str, &str)] = &[
    (RAW_BEEF_ID, COOKED_BEEF_ID),
    (RAW_PORK_ID, COOKED_PORK_ID),
    (RAW_CHICKEN_ID, COOKED_CHICKEN_ID),
    (RAW_MUTTON_ID, COOKED_MUTTON_ID),
    (FISH_ID, COOKED_FISH_ID),
    (EGG_ID, BOILED_EGG_ID),
    (POTATO_ID, BAKED_POTATO_ID),
    (DOUGH_ID, BREAD_ID),
];

/// Every food kind of the base game.
pub fn kinds() -> impl Iterator<Item = &'static FoodKind> {
    RAW_FOODS.iter().chain(COOKED_FOODS)
}

/// What the furnace cooks one `input` into, if it is a cooking input.
pub fn cooked(input: &str) -> Option<&'static str> {
    COOKING
        .iter()
        .find(|(from, _)| *from == input)
        .map(|(_, to)| *to)
}

/// The food kind with this full id, if it is a food.
pub fn kind(id: &str) -> Option<&'static FoodKind> {
    kinds().find(|food| food.id == id)
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::is_valid_id;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The raw foods the spec names (`specification/ITEMS.md`, Food).
    const SPEC_RAW_FOODS: [&str; 8] = [
        RAW_BEEF_ID,
        RAW_PORK_ID,
        RAW_CHICKEN_ID,
        RAW_MUTTON_ID,
        FISH_ID,
        EGG_ID,
        POTATO_ID,
        CARROT_ID,
    ];

    #[test]
    fn every_raw_food_of_the_spec_is_a_food_kind() {
        for id in SPEC_RAW_FOODS {
            assert!(kind(id).is_some(), "{id} is not a food kind");
        }
    }

    /// The cooked foods the spec names, each beside the input it is cooked
    /// from (`specification/ITEMS.md`, Food; `game-mechanics/RECIPES.md`).
    const SPEC_COOKING: [(&str, &str); 8] = [
        (RAW_BEEF_ID, COOKED_BEEF_ID),
        (RAW_PORK_ID, COOKED_PORK_ID),
        (RAW_CHICKEN_ID, COOKED_CHICKEN_ID),
        (RAW_MUTTON_ID, COOKED_MUTTON_ID),
        (FISH_ID, COOKED_FISH_ID),
        (EGG_ID, BOILED_EGG_ID),
        (POTATO_ID, BAKED_POTATO_ID),
        (DOUGH_ID, BREAD_ID),
    ];

    #[test]
    fn every_cooked_food_of_the_spec_is_a_food_kind() {
        for (_, id) in SPEC_COOKING {
            assert!(kind(id).is_some(), "{id} is not a food kind");
        }
    }

    #[test]
    fn the_furnace_cooks_each_input_into_its_cooked_food() {
        for (input, output) in SPEC_COOKING {
            assert_eq!(cooked(input), Some(output), "{input}");
        }
    }

    #[test]
    fn dough_is_not_a_food_and_cooked_food_does_not_cook_again() {
        // specification/ITEMS.md: dough is a material, baked into bread.
        assert_eq!(kind(DOUGH_ID), None);
        for (_, output) in SPEC_COOKING {
            assert_eq!(cooked(output), None, "{output}");
        }
    }

    #[test]
    fn cooked_food_never_poisons_and_can_be_eaten() {
        // specification/FOOD-AND-HUNGER.md, Poisoning and Boiled egg.
        for (_, id) in SPEC_COOKING {
            let food = kind(id);
            assert!(food.is_some_and(|food| !food.can_poison), "{id}");
            assert!(
                food.is_some_and(|food| food.hunger != Hunger::NotEdible),
                "{id}"
            );
        }
    }

    #[test]
    fn each_cooked_meat_fills_more_than_its_raw_form() {
        // specification/FOOD-AND-HUNGER.md, Meat: each cooked meat fills the
        // bar far more than its raw form.
        for (raw, cooked) in &SPEC_COOKING[..4] {
            let points = |id| match kind(id).map(|food| food.hunger) {
                Some(Hunger::Fills(points)) => Some(points),
                _ => None,
            };
            assert!(points(raw).is_some(), "{raw} has hunger points");
            assert!(points(cooked) > points(raw), "{cooked} against {raw}");
        }
    }

    #[test]
    fn food_ids_follow_the_id_rules_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for food in kinds() {
            assert!(is_valid_id(food.id), "{} breaks the id rules", food.id);
            assert!(seen.insert(food.id), "{} is listed twice", food.id);
        }
    }

    #[test]
    fn raw_pork_chicken_mutton_and_fish_can_poison_and_raw_beef_cannot() {
        // specification/FOOD-AND-HUNGER.md, Poisoning.
        for id in [RAW_PORK_ID, RAW_CHICKEN_ID, RAW_MUTTON_ID, FISH_ID] {
            assert!(kind(id).is_some_and(|food| food.can_poison), "{id}");
        }
        assert!(kind(RAW_BEEF_ID).is_some_and(|food| !food.can_poison));
    }

    #[test]
    fn the_raw_egg_cannot_be_eaten_and_every_other_raw_food_can() {
        // specification/FOOD-AND-HUNGER.md, Boiled egg: a raw egg cannot be
        // eaten; the raw meats, the fish, potatoes and carrots can.
        assert_eq!(
            kind(EGG_ID).map(|food| food.hunger),
            Some(Hunger::NotEdible)
        );
        for id in SPEC_RAW_FOODS.into_iter().filter(|id| *id != EGG_ID) {
            let hunger = kind(id).map(|food| food.hunger);
            assert!(
                hunger.is_some_and(|hunger| hunger != Hunger::NotEdible),
                "{id} must be edible"
            );
        }
    }

    #[test]
    fn each_food_fills_the_bar_by_its_hunger_points() {
        // game-mechanics/FOOD.md, Food: values: the hunger points of each food.
        let table = [
            (COOKED_BEEF_ID, 8),
            (COOKED_PORK_ID, 8),
            (COOKED_CHICKEN_ID, 6),
            (COOKED_MUTTON_ID, 6),
            (RAW_BEEF_ID, 3),
            (RAW_PORK_ID, 3),
            (RAW_CHICKEN_ID, 2),
            (RAW_MUTTON_ID, 2),
            (BREAD_ID, 5),
            (CARROT_ID, 3),
            (COOKED_FISH_ID, 5),
            (BAKED_POTATO_ID, 5),
            (FISH_ID, 2),
            (BOILED_EGG_ID, 4),
            (POTATO_ID, 1),
        ];
        for (id, points) in table {
            assert_eq!(
                kind(id).map(|food| food.hunger),
                Some(Hunger::Fills(points)),
                "{id}"
            );
        }
    }
}

//! Food: the food items and what eating each does
//! (`specification/FOOD-AND-HUNGER.md`, `specification/ITEMS.md`, Food;
//! `game-mechanics/FOOD.md`).
//!
//! How much each fills the hunger bar and whether it can poison is in the item
//! definitions (`data/scripts/core/items.lua`).
//! Eating is [`crate::player::eating`], and what poisoning does to the player
//! is [`crate::player::poisoning`].

use crate::scripting::content::active;
pub use crate::scripting::defs::Food;

pub const RAW_BEEF_ID: &str = "wanderlands:item:raw_beef";
pub const RAW_PORK_ID: &str = "wanderlands:item:raw_pork";
pub const RAW_CHICKEN_ID: &str = "wanderlands:item:raw_chicken";
pub const RAW_MUTTON_ID: &str = "wanderlands:item:raw_mutton";
pub const FISH_ID: &str = "wanderlands:item:fish";
pub const EGG_ID: &str = "wanderlands:item:egg";
pub const POTATO_ID: &str = "wanderlands:item:potato";
pub const CARROT_ID: &str = "wanderlands:item:carrot";
pub const COOKED_BEEF_ID: &str = "wanderlands:item:cooked_beef";
pub const COOKED_PORK_ID: &str = "wanderlands:item:cooked_pork";
pub const COOKED_CHICKEN_ID: &str = "wanderlands:item:cooked_chicken";
pub const COOKED_MUTTON_ID: &str = "wanderlands:item:cooked_mutton";
pub const COOKED_FISH_ID: &str = "wanderlands:item:cooked_fish";
pub const BOILED_EGG_ID: &str = "wanderlands:item:boiled_egg";
pub const BAKED_POTATO_ID: &str = "wanderlands:item:baked_potato";
pub const BREAD_ID: &str = "wanderlands:item:bread";
/// Dough: not a food, but the material the furnace bakes into bread
/// (`specification/ITEMS.md`, Materials).
pub const DOUGH_ID: &str = "wanderlands:item:dough";

/// What eating the item with this full id does, if it can be eaten.
pub fn food(id: &str) -> Option<Food> {
    active().item(id)?.food
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// What the furnace cooks one `input` into (the base game's furnace recipes,
    /// `data/scripts/core/furnace.lua`).
    fn cooked(input: &str) -> Option<&'static str> {
        crate::scripting::content::core().smelted(input)
    }

    #[test]
    fn dough_is_not_a_food_and_cooked_food_does_not_cook_again() {
        // specification/ITEMS.md: dough is a material, baked into bread.
        assert_eq!(food(DOUGH_ID), None);
        for (_, output) in SPEC_COOKING {
            assert_eq!(cooked(output), None, "{output}");
        }
    }

    #[test]
    fn cooked_food_never_poisons_and_can_be_eaten() {
        // specification/FOOD-AND-HUNGER.md, Poisoning and Boiled egg.
        for (_, id) in SPEC_COOKING {
            assert!(food(id).is_some_and(|food| !food.can_poison), "{id}");
        }
    }

    #[test]
    fn each_cooked_meat_fills_more_than_its_raw_form() {
        // specification/FOOD-AND-HUNGER.md, Meat: each cooked meat fills the
        // bar far more than its raw form.
        for (raw, cooked) in &SPEC_COOKING[..4] {
            let points = |id| food(id).map(|food| food.hunger);
            assert!(points(raw).is_some(), "{raw} has hunger points");
            assert!(points(cooked) > points(raw), "{cooked} against {raw}");
        }
    }

    #[test]
    fn raw_pork_chicken_mutton_and_fish_can_poison_and_raw_beef_cannot() {
        // specification/FOOD-AND-HUNGER.md, Poisoning.
        for id in [RAW_PORK_ID, RAW_CHICKEN_ID, RAW_MUTTON_ID, FISH_ID] {
            assert!(food(id).is_some_and(|food| food.can_poison), "{id}");
        }
        assert!(food(RAW_BEEF_ID).is_some_and(|food| !food.can_poison));
    }

    #[test]
    fn the_raw_egg_cannot_be_eaten_and_every_other_raw_food_can() {
        // specification/FOOD-AND-HUNGER.md, Boiled egg: a raw egg cannot be
        // eaten; the raw meats, the fish, potatoes and carrots can.
        assert_eq!(food(EGG_ID), None);
        for id in SPEC_RAW_FOODS.into_iter().filter(|id| *id != EGG_ID) {
            assert!(food(id).is_some(), "{id} must be edible");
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
            assert_eq!(food(id).map(|food| food.hunger), Some(points), "{id}");
        }
    }
}

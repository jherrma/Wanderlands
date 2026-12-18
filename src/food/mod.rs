//! Food: the food items and what eating each does
//! (`specification/FOOD-AND-HUNGER.md`, `specification/ITEMS.md`, Food;
//! `game-mechanics/FOOD.md`).
//!
//! So far only the food kinds are here: their ids, how much each fills the
//! hunger bar and whether it can poison. Eating, the hunger bar falling and
//! poisoning itself are not written yet.

/// What eating a food does to the hunger bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hunger {
    /// It fills the bar by this many hunger points (`game-mechanics/FOOD.md`).
    Fills(u32),
    /// It can be eaten, but how much it fills is not decided yet
    /// (`game-mechanics/FOOD.md`, an open number).
    Open,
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

/// The raw foods: the meats the farm animals drop, the fish, the egg a
/// chicken lays, and the potato and the carrot harvested from their crops
/// (`specification/ITEMS.md`, Food). None of them is crafted.
pub const RAW_FOODS: &[FoodKind] = &[
    raw(RAW_BEEF_ID, Hunger::Fills(3), false),
    raw(RAW_PORK_ID, Hunger::Fills(3), true),
    raw(RAW_CHICKEN_ID, Hunger::Fills(2), true),
    raw(RAW_MUTTON_ID, Hunger::Fills(2), true),
    raw(FISH_ID, Hunger::Open, true),
    raw(EGG_ID, Hunger::NotEdible, false),
    raw(POTATO_ID, Hunger::Fills(1), false),
    raw(CARROT_ID, Hunger::Fills(3), false),
];

/// A food kind; the hunger points are from `game-mechanics/FOOD.md`.
const fn raw(id: &'static str, hunger: Hunger, can_poison: bool) -> FoodKind {
    FoodKind {
        id,
        hunger,
        can_poison,
    }
}

/// Every food kind of the base game.
pub fn kinds() -> impl Iterator<Item = &'static FoodKind> {
    RAW_FOODS.iter()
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
}

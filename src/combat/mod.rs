//! Combat: how much a hit hurts, by the item in hand
//! (`game-mechanics/TOOLS-AND-WEAPONS.md`, Hitting creatures).

pub mod burning;
pub mod damage;
pub mod push_back;

use crate::scripting::content::active;

/// The damage of a hit by the bare hand, in health points.
pub const HAND_DAMAGE: f32 = 1.0;

/// The damage of one hit, in health points, with the item `held` in hand:
/// `None` is the bare hand. A tool or sword deals the damage of its kind and
/// material, as the scripts define it, and an item that says nothing of it the
/// hand's.
pub fn hit_damage(held: Option<&str>) -> f32 {
    held.and_then(|id| active().damage(id))
        .unwrap_or(HAND_DAMAGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::tools::{Material, Tool, ToolClass};

    fn damage(class: ToolClass, material: Material) -> f32 {
        hit_damage(Tool { class, material }.id())
    }

    #[test]
    fn the_bare_hand_deals_one_point() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures.
        assert_eq!(hit_damage(None), 1.0);
    }

    #[test]
    fn a_sword_item_in_hand_deals_the_damage_of_its_material() {
        assert_eq!(hit_damage(Some("wanderlands:item:diamond_sword")), 7.0);
    }

    #[test]
    fn the_scissors_the_lighter_and_an_item_that_is_no_tool_deal_the_hands_damage() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures: 1 HP
        // for the scissors and for any other item; specification/ITEMS.md,
        // Lighter: it works like the hand.
        for id in [
            crate::crafting::recipes::SCISSORS_ID,
            crate::crafting::recipes::LIGHTER_ID,
            "wanderlands:block:dirt",
        ] {
            assert_eq!(hit_damage(Some(id)), 1.0, "{id}");
        }
    }

    #[test]
    fn each_sword_deals_the_damage_of_its_material() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures, Sword damage.
        let table = [
            (Material::Wood, 4.0),
            (Material::Gold, 4.0),
            (Material::Stone, 5.0),
            (Material::Copper, 5.0),
            (Material::Iron, 6.0),
            (Material::Diamond, 7.0),
        ];
        for (material, expected) in table {
            assert_eq!(damage(ToolClass::Sword, material), expected, "{material:?}");
        }
    }

    #[test]
    fn each_tool_deals_the_damage_of_its_kind_and_material() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures, Tool damage:
        // axe, pickaxe, shovel and hoe per material.
        let table = [
            (Material::Wood, [7.0, 2.0, 2.5, 1.0]),
            (Material::Gold, [7.0, 2.0, 2.5, 1.0]),
            (Material::Stone, [9.0, 3.0, 3.5, 1.0]),
            (Material::Copper, [9.0, 3.0, 3.5, 1.0]),
            (Material::Iron, [9.0, 4.0, 4.5, 1.0]),
            (Material::Diamond, [9.0, 5.0, 5.5, 1.0]),
        ];
        let classes = [
            ToolClass::Axe,
            ToolClass::Pickaxe,
            ToolClass::Shovel,
            ToolClass::Hoe,
        ];
        for (material, row) in table {
            for (class, expected) in classes.into_iter().zip(row) {
                assert_eq!(damage(class, material), expected, "{class:?} {material:?}");
            }
        }
    }

    #[test]
    fn for_one_material_the_kinds_hurt_from_axe_to_sword_shovel_pickaxe_and_hoe() {
        // specification/TOOLS-AND-WEAPONS.md, Hit damage: from the most hurt
        // to the least, for one material: the axe, the sword, the shovel, the
        // pickaxe, the hoe.
        let order = [
            ToolClass::Axe,
            ToolClass::Sword,
            ToolClass::Shovel,
            ToolClass::Pickaxe,
            ToolClass::Hoe,
        ];
        for material in Material::ALL {
            for pair in order.windows(2) {
                assert!(
                    damage(pair[0], material) > damage(pair[1], material),
                    "{material:?}: {:?} hurts more than {:?}",
                    pair[0],
                    pair[1]
                );
            }
        }
    }

    #[test]
    fn a_better_material_never_hurts_less() {
        // specification/TOOLS-AND-WEAPONS.md, Sword tiers and Hit damage:
        // from weakest to strongest wood, stone, iron, diamond; gold is level
        // with wood and copper with stone.
        let tiers: [&[Material]; 4] = [
            &[Material::Wood, Material::Gold],
            &[Material::Stone, Material::Copper],
            &[Material::Iron],
            &[Material::Diamond],
        ];
        let classes = [
            ToolClass::Axe,
            ToolClass::Sword,
            ToolClass::Shovel,
            ToolClass::Pickaxe,
            ToolClass::Hoe,
        ];
        for class in classes {
            for pair in tiers.windows(2) {
                for &worse in pair[0] {
                    for &better in pair[1] {
                        assert!(
                            damage(class, better) >= damage(class, worse),
                            "{class:?}: {better:?} hurts no less than {worse:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_tool_or_sword_hurts_less_than_the_bare_hand() {
        // specification/TOOLS-AND-WEAPONS.md, Hit damage: the bare hand deals
        // the least.
        let classes = [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
            ToolClass::Lighter,
        ];
        for class in classes {
            for material in Material::ALL {
                assert!(
                    damage(class, material) >= HAND_DAMAGE,
                    "{class:?} {material:?}"
                );
            }
        }
    }
}

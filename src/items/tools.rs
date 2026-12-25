//! Tools: the tool classes, the tool materials, a tool in the hand and the
//! ids of the tool and sword items (`specification/ITEMS.md`, Basic tools;
//! `specification/TOOLS-AND-WEAPONS.md`, Sword).

use crate::scripting::content::active;

/// A tool class (`specification/ITEMS.md`, Tools).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Scissors,
    Lighter,
}

impl ToolClass {
    /// Every tool class.
    pub const ALL: [ToolClass; 7] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
        ToolClass::Lighter,
    ];

    /// The class as a script writes it.
    pub fn name(self) -> &'static str {
        match self {
            ToolClass::Pickaxe => "pickaxe",
            ToolClass::Axe => "axe",
            ToolClass::Shovel => "shovel",
            ToolClass::Hoe => "hoe",
            ToolClass::Sword => "sword",
            ToolClass::Scissors => "scissors",
            ToolClass::Lighter => "lighter",
        }
    }
}

/// A tool material, in the column order of the Breaking times table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Wood,
    Stone,
    Copper,
    Iron,
    Gold,
    Diamond,
}

impl Material {
    /// Every material, in the column order of the Breaking times table.
    pub const ALL: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];

    /// The material as a script writes it.
    pub fn name(self) -> &'static str {
        match self {
            Material::Wood => "wood",
            Material::Stone => "stone",
            Material::Copper => "copper",
            Material::Iron => "iron",
            Material::Gold => "gold",
            Material::Diamond => "diamond",
        }
    }
}

/// A tool in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub class: ToolClass,
    pub material: Material,
}

impl Tool {
    /// The id of this tool's item, or `None` for a tool that has no item yet. Tool items are
    /// defined by scripts (`data/scripts/core/items.lua`).
    pub fn id(self) -> Option<&'static str> {
        active().tool_id(self)
    }

    /// The tool whose item has the id `id`, or `None` for an item that is
    /// not a tool.
    pub fn from_id(id: &str) -> Option<Tool> {
        active().tool_of(id)
    }
}

/// How many uses the tool or sword `id` lasts (`game-mechanics/TOOLS-AND-WEAPONS.md`, Wear);
/// `None` for an item that is no tool.
pub fn uses_of(id: &str) -> Option<u32> {
    active().uses(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crafting::recipes::{LIGHTER_ID, SCISSORS_ID};
    use crate::ids::{BASE_NAMESPACE, is_valid_id};

    /// The tools and swords that are items: the pickaxe, the axe, the shovel
    /// (issue #205), the hoe (issue #645) and the sword (issue #181), each in
    /// every material.
    fn tools_and_swords() -> impl Iterator<Item = Tool> {
        [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
        ]
        .into_iter()
        .flat_map(|class| {
            Material::ALL
                .into_iter()
                .map(move |material| Tool { class, material })
        })
    }

    #[test]
    fn each_tool_and_sword_is_an_item_of_its_own() {
        // specification/ITEMS.md, Basic tools: the pickaxe, the shovel, the
        // axe and the hoe, each in six materials; specification/TOOLS-AND-WEAPONS.md,
        // Sword: six swords, one per material.
        let mut ids = Vec::new();
        for tool in tools_and_swords() {
            let id = tool.id();
            assert!(
                id.is_some_and(|id| is_valid_id(id) && id.starts_with(BASE_NAMESPACE)),
                "{tool:?} has a base-game id: {id:?}"
            );
            assert!(!ids.contains(&id), "{tool:?} shares its id {id:?}");
            ids.push(id);
        }
    }

    #[test]
    fn the_item_of_each_tool_is_that_tool() {
        for tool in tools_and_swords() {
            assert_eq!(tool.id().and_then(Tool::from_id), Some(tool));
        }
    }

    #[test]
    fn the_scissors_item_is_the_iron_scissors() {
        // specification/ITEMS.md, Scissors: made in iron only. Issue #608:
        // held, the scissors count as the scissors, not as the hand.
        assert_eq!(
            Tool::from_id(SCISSORS_ID),
            Some(Tool {
                class: ToolClass::Scissors,
                material: Material::Iron,
            })
        );
    }

    #[test]
    fn an_item_that_is_no_tool_is_no_tool() {
        for id in [
            "wanderlands:block:stone",
            "wanderlands:item:stick",
            "",
            "wood_pickaxe",
        ] {
            assert_eq!(Tool::from_id(id), None, "{id:?}");
        }
    }

    #[test]
    fn a_tool_or_sword_lasts_the_uses_of_its_material_and_scissors_and_lighter_their_own() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Wear.
        for tool in tools_and_swords() {
            let uses = match tool.material {
                Material::Wood => 59,
                Material::Gold => 32,
                Material::Stone => 131,
                Material::Copper => 190,
                Material::Iron => 250,
                Material::Diamond => 1561,
            };
            assert_eq!(tool.id().and_then(uses_of), Some(uses), "{tool:?}");
        }
        assert_eq!(uses_of(SCISSORS_ID), Some(238));
        assert_eq!(uses_of(LIGHTER_ID), Some(64));
    }
}

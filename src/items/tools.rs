//! Tools: the tool classes, the tool materials, a tool in the hand and the
//! ids of the tool and sword items (`specification/ITEMS.md`, Basic tools;
//! `specification/TOOLS-AND-WEAPONS.md`, Sword).

/// A tool class (`specification/ITEMS.md`, Tools).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Scissors,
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

    pub(crate) const fn column(self) -> usize {
        match self {
            Material::Wood => 0,
            Material::Stone => 1,
            Material::Copper => 2,
            Material::Iron => 3,
            Material::Gold => 4,
            Material::Diamond => 5,
        }
    }
}

/// A tool in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub class: ToolClass,
    pub material: Material,
}

/// The ids of the tool and sword items of each class, one per material in
/// the column order of [`Material::column`]: material plus tool, as in
/// "copper pickaxe" or "iron sword" (`FEATURE-NAMES.md`).
const TOOL_IDS: [(ToolClass, [&str; 6]); 4] = [
    (
        ToolClass::Pickaxe,
        [
            "wanderlands:wood_pickaxe",
            "wanderlands:stone_pickaxe",
            "wanderlands:copper_pickaxe",
            "wanderlands:iron_pickaxe",
            "wanderlands:gold_pickaxe",
            "wanderlands:diamond_pickaxe",
        ],
    ),
    (
        ToolClass::Axe,
        [
            "wanderlands:wood_axe",
            "wanderlands:stone_axe",
            "wanderlands:copper_axe",
            "wanderlands:iron_axe",
            "wanderlands:gold_axe",
            "wanderlands:diamond_axe",
        ],
    ),
    (
        ToolClass::Shovel,
        [
            "wanderlands:wood_shovel",
            "wanderlands:stone_shovel",
            "wanderlands:copper_shovel",
            "wanderlands:iron_shovel",
            "wanderlands:gold_shovel",
            "wanderlands:diamond_shovel",
        ],
    ),
    (
        ToolClass::Sword,
        [
            "wanderlands:wood_sword",
            "wanderlands:stone_sword",
            "wanderlands:copper_sword",
            "wanderlands:iron_sword",
            "wanderlands:gold_sword",
            "wanderlands:diamond_sword",
        ],
    ),
];

impl Tool {
    /// The id of this tool's item, or `None` for a tool that has no item yet.
    pub fn id(self) -> Option<&'static str> {
        TOOL_IDS
            .iter()
            .find(|(class, _)| *class == self.class)
            .and_then(|(_, ids)| ids.get(self.material.column()).copied())
    }

    /// The tool whose item has the id `id`, or `None` for an item that is
    /// not a tool.
    pub fn from_id(id: &str) -> Option<Tool> {
        TOOL_IDS.iter().find_map(|&(class, ids)| {
            Material::ALL
                .into_iter()
                .find(|material| ids.get(material.column()) == Some(&id))
                .map(|material| Tool { class, material })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The tools and swords that are items: the pickaxe, the axe, the shovel
    /// (issue #205) and the sword (issue #181), each in every material.
    fn tools_and_swords() -> impl Iterator<Item = Tool> {
        [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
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
        // specification/ITEMS.md, Basic tools: the pickaxe, the shovel and
        // the axe, each in six materials; specification/TOOLS-AND-WEAPONS.md,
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
    fn an_item_that_is_no_tool_is_no_tool() {
        for id in ["wanderlands:stone", "wanderlands:stick", "", "wood_pickaxe"] {
            assert_eq!(Tool::from_id(id), None, "{id:?}");
        }
    }
}

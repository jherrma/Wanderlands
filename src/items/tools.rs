//! Tools: the tool classes, the tool materials and a tool in the hand.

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

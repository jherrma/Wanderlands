//! Which block sounds like which material (`game-mechanics/SOUND.md`, Block
//! materials).

use crate::blocks::kinds::plants::Plant;

/// What a block sounds like when it is walked on, dug, broken or placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Material {
    Earth,
    Grass,
    Sand,
    Gravel,
    Snow,
    Stone,
    Log,
    Planks,
    Plant,
    Glass,
    Cloth,
}

impl Material {
    /// Every material that makes a sound.
    pub const ALL: [Material; 11] = [
        Material::Earth,
        Material::Grass,
        Material::Sand,
        Material::Gravel,
        Material::Snow,
        Material::Stone,
        Material::Log,
        Material::Planks,
        Material::Plant,
        Material::Glass,
        Material::Cloth,
    ];

    /// The name part of its sounds' names.
    pub fn key(self) -> &'static str {
        match self {
            Material::Earth => "earth",
            Material::Grass => "grass",
            Material::Sand => "sand",
            Material::Gravel => "gravel",
            Material::Snow => "snow",
            Material::Stone => "stone",
            Material::Log => "log",
            Material::Planks => "planks",
            Material::Plant => "plant",
            Material::Glass => "glass",
            Material::Cloth => "cloth",
        }
    }
}

/// The material of the block kind with this full id, `None` for a block of
/// the material None (air, fire, water, lava and cloud), which makes no
/// sound, and for an id the table does not name, such as a block of a
/// feature pack.
pub fn material(id: &str) -> Option<Material> {
    // Grass, high grass, every flower kind, the crops and the sapling.
    if Plant::from_id(id).is_some() {
        return Some(Material::Plant);
    }
    let name = id.strip_prefix("wanderlands:block:")?;
    Some(match name {
        "dirt" | "tilled_dirt" => Material::Earth,
        "grass_block" => Material::Grass,
        "sand" => Material::Sand,
        "gravel" => Material::Gravel,
        "snow" | "snow_block" => Material::Snow,
        "stone" | "cobblestone" | "bedrock" | "coal_ore" | "copper_ore" | "iron_ore"
        | "gold_ore" | "diamond_ore" | "obsidian" | "stone_stairs" | "furnace" => Material::Stone,
        "log" => Material::Log,
        "planks" | "wooden_stairs" | "workbench" | "chest" | "fence" | "fence_gate"
        | "wooden_door" | "torch" => Material::Planks,
        "leaves" => Material::Plant,
        "glass" | "glass_pane" => Material::Glass,
        "bed" => Material::Cloth,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::plants::Flower;

    #[test]
    fn every_flower_kind_sounds_like_a_plant() {
        for flower in Flower::ALL {
            let id = crate::blocks::kinds::plants::Plant::Flower(flower).id();
            assert_eq!(material(id), Some(Material::Plant), "{id}");
        }
    }

    #[test]
    fn a_chest_sounds_like_planks() {
        // specification/BLOCKS.md, Chest: a wooden box.
        assert_eq!(material("wanderlands:block:chest"), Some(Material::Planks));
    }

    #[test]
    fn a_block_of_another_namespace_makes_no_sound() {
        assert_eq!(material("somepack:stone"), None);
        assert_eq!(material("stone"), None, "an id without its namespace");
    }
}

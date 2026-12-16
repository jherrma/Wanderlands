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
    Wood,
    Plant,
    Glass,
    Cloth,
}

impl Material {
    /// Every material that makes a sound.
    pub const ALL: [Material; 10] = [
        Material::Earth,
        Material::Grass,
        Material::Sand,
        Material::Gravel,
        Material::Snow,
        Material::Stone,
        Material::Wood,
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
            Material::Wood => "wood",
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
    // Grass, high grass and every flower kind.
    if Plant::from_id(id).is_some() {
        return Some(Material::Plant);
    }
    let name = id.strip_prefix("wanderlands:")?;
    Some(match name {
        "dirt" | "tilled_dirt" => Material::Earth,
        "grass_block" => Material::Grass,
        "sand" => Material::Sand,
        "gravel" => Material::Gravel,
        "snow" | "snow_block" => Material::Snow,
        "stone" | "cobblestone" | "bedrock" | "coal_ore" | "copper_ore" | "iron_ore"
        | "gold_ore" | "diamond_ore" | "obsidian" | "stone_stairs" | "furnace" => Material::Stone,
        "log" | "planks" | "wooden_stairs" | "workbench" | "fence" | "fence_gate" | "torch" => {
            Material::Wood
        }
        "leaves" | "sapling" | "potato_crop" | "carrot_crop" | "wheat_crop" => Material::Plant,
        "glass" | "glass_pane" => Material::Glass,
        "bed" => Material::Cloth,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::plants::Flower;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn every_flower_kind_sounds_like_a_plant() {
        for flower in Flower::ALL {
            let id = crate::blocks::kinds::plants::Plant::Flower(flower).id();
            assert_eq!(material(id), Some(Material::Plant), "{id}");
        }
    }

    #[test]
    fn a_block_of_another_namespace_makes_no_sound() {
        assert_eq!(material("somepack:stone"), None);
        assert_eq!(material("stone"), None, "an id without its namespace");
    }

    #[test]
    fn every_material_has_its_own_sound_names() {
        let mut keys: Vec<_> = Material::ALL.iter().map(|m| m.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Material::ALL.len());
    }
}

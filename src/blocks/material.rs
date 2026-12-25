//! Which block sounds like which material (`game-mechanics/SOUND.md`, Block
//! materials).

use crate::scripting::content::active;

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

/// The material of the block kind with this full id, as the scripts define it,
/// `None` for a block that makes no sound, such as air, fire, water, lava and
/// cloud, and for an id no script defines.
pub fn material(id: &str) -> Option<Material> {
    active().block_data(id)?.sound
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

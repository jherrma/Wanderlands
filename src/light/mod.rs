//! Light from blocks (issue #219): the blocks that give light, the blocks
//! light passes through, and how the light of blocks spreads to the places
//! around them.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Light,
//! Glass block, Obsidian, Furnace, Torch), `specification/FIRE.md`,
//! `specification/FLUIDS.md` (Lava) and `game-mechanics/LIGHT.md` (Light,
//! Light sources). Light levels run from 0, dark, to 15, the brightest. The
//! light of a block is highest in its own place and drops by 1 for each
//! block of distance, counted along the three axes and added up; it passes
//! only through places that let light through.
//!
//! Light passing through a wooden door, open or closed, drops by
//! [`DOOR_DIMMING`] more levels than through air (`game-mechanics/LIGHT.md`,
//! Light).
//!
//! Left open by the game spec, and so not here: how much water and leaves,
//! which let light pass in part, dim it beyond its drop with distance
//! (issue #109; here they dim it no more than air), whether snow, lava, fire,
//! the bed, the fence, the fence gate, stairs and tilled dirt let it pass
//! (`game-mechanics/BLOCKS.md`, Blocks: properties, open questions; here they
//! do not), and whether saplings and crops do (the same questions; here they
//! do, as grass and flowers). Light from the sky is issue #189.

use bevy::math::IVec3;

use crate::blocks::family::{Family, family};
use crate::blocks::kinds::furnace;
use crate::blocks::state::BlockStates;

/// The brightest light level (`game-mechanics/LIGHT.md`, Light).
pub const BRIGHTEST: u8 = 15;

/// The light level a torch gives (`game-mechanics/LIGHT.md`, Light sources).
pub const TORCH_LIGHT: u8 = 14;

/// The light level lava gives, still and flowing
/// (`game-mechanics/LIGHT.md`, Light sources).
pub const LAVA_LIGHT: u8 = 15;

/// The light level fire gives (`game-mechanics/LIGHT.md`, Light sources).
pub const FIRE_LIGHT: u8 = 15;

/// How many more levels light drops passing through a wooden door than
/// through air (`game-mechanics/LIGHT.md`, Light).
pub const DOOR_DIMMING: u8 = 4;

/// What light a block kind gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    /// None: light level 0.
    Nothing,
    /// This light level, whatever its state.
    Always(u8),
    /// The light level of its state: the furnace, which gives light only
    /// while it burns.
    ByState,
}

/// What light a block of the kind `id` gives. The torch, the furnace while
/// it burns, lava and fire are the only blocks of the game that give light
/// (`specification/BLOCKS.md`, Light); a kind a feature pack defines gives
/// the light its definition names.
pub fn gives(id: &str) -> Gives {
    match family(id) {
        Family::Torch => Gives::Always(TORCH_LIGHT),
        Family::Lava => Gives::Always(LAVA_LIGHT),
        Family::Fire => Gives::Always(FIRE_LIGHT),
        Family::Furnace => Gives::ByState,
        Family::Table(block) if block.light > 0 => Gives::Always(block.light.min(BRIGHTEST)),
        _ => Gives::Nothing,
    }
}

/// The light level a block of the kind `id` in the states `states` gives.
pub fn given(id: &str, states: &BlockStates) -> u8 {
    match gives(id) {
        Gives::Nothing => 0,
        Gives::Always(level) => level,
        Gives::ByState if id == furnace::FURNACE_ID => furnace::light_of(states),
        Gives::ByState => 0,
    }
}

/// Whether light passes through a place that holds a block of the kind
/// `id`: through the transparent blocks (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, column "Transparent"), the glass block with no loss of light;
/// never through an opaque block, such as obsidian. Water and leaves let it
/// pass in part.
pub fn lets_light_through(id: &str) -> bool {
    match family(id) {
        Family::Air
        | Family::Glass
        | Family::Plant(_)
        | Family::Torch
        | Family::Water
        | Family::Leaves
        | Family::Door => true,
        Family::Table(block) => !block.opaque,
        Family::Stone(block) => !block.opaque,
        _ => false,
    }
}

/// How many more levels light drops passing through a place that holds a
/// block of the kind `id` than through air: [`DOOR_DIMMING`] for a wooden
/// door, open or closed, and none for every other block light passes. The
/// spec gives sky light the same drop through a door; light levels from the
/// sky are not worked out yet (issue #189), so only block light uses this.
pub fn dimming(id: &str) -> u8 {
    match family(id) {
        Family::Door => DOOR_DIMMING,
        _ => 0,
    }
}

/// The light level of a place lit by the sky with `sky` and by blocks with
/// `blocks`: the higher of the two (`specification/BLOCKS.md`, Light).
pub fn light_level(sky: u8, blocks: u8) -> u8 {
    sky.max(blocks).min(BRIGHTEST)
}

/// What the spreading of light needs of one place: the light level its
/// block gives, whether light passes through it, and how many more levels
/// light drops coming into it than into air.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LightPlace {
    pub gives: u8,
    pub passes: bool,
    pub dims: u8,
}

impl LightPlace {
    /// A place of air: it gives no light and lets light through.
    pub const AIR: Self = Self {
        gives: 0,
        passes: true,
        dims: 0,
    };
}

/// The light from blocks at every place of a box of the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockLight {
    /// The lowest corner of the box.
    min: IVec3,
    /// The size of the box.
    size: IVec3,
    /// The light level of each place, x fastest, then z, then y.
    levels: Vec<u8>,
}

impl BlockLight {
    /// The light from blocks in the box from `min` of `size` places, whose
    /// places are `places`, x fastest, then z, then y. Light from a block
    /// outside the box is not counted, so a box that is to be right at a
    /// place holds every block within [`BRIGHTEST`] - 1 blocks of it.
    /// `None` when `places` does not fill the box.
    pub fn spread(min: IVec3, size: IVec3, places: &[LightPlace]) -> Option<Self> {
        let (sx, sy, sz) = (
            usize::try_from(size.x).ok()?,
            usize::try_from(size.y).ok()?,
            usize::try_from(size.z).ok()?,
        );
        let count = sx.checked_mul(sy)?.checked_mul(sz)?;
        if places.len() != count {
            return None;
        }
        let layer = sx * sz;
        let mut levels = vec![0u8; count];
        // The places still to spread from, by their light level: each
        // spreads once, from the brightest down, so every place takes the
        // light of its nearest source the first time it is reached.
        let mut waiting: [Vec<usize>; BRIGHTEST as usize + 1] = Default::default();
        for (at, place) in places.iter().enumerate() {
            let level = place.gives.min(BRIGHTEST);
            if level > 0 {
                levels[at] = level;
                waiting[usize::from(level)].push(at);
            }
        }
        for level in (2..=usize::from(BRIGHTEST)).rev() {
            let next_level = (level - 1) as u8;
            let spreading = std::mem::take(&mut waiting[level]);
            for at in spreading {
                if usize::from(levels[at]) != level {
                    continue;
                }
                let (y, column) = (at / layer, at % layer);
                let (z, x) = (column / sx, column % sx);
                let beside = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < sx).then(|| at + 1),
                    (z > 0).then(|| at - sx),
                    (z + 1 < sz).then(|| at + sx),
                    (y > 0).then(|| at - layer),
                    (y + 1 < sy).then(|| at + layer),
                ];
                for next in beside.into_iter().flatten() {
                    let reached = next_level.saturating_sub(places[next].dims);
                    if places[next].passes && reached > 0 && levels[next] < reached {
                        levels[next] = reached;
                        waiting[usize::from(reached)].push(next);
                    }
                }
            }
        }
        Some(Self { min, size, levels })
    }

    /// The light in the part of the box from `min` to `max`, both included.
    pub fn within(&self, min: IVec3, max: IVec3) -> Self {
        let mut levels = Vec::new();
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                levels.extend((min.x..=max.x).map(|x| self.at(IVec3::new(x, y, z))));
            }
        }
        Self {
            min,
            size: (max - min + IVec3::ONE).max(IVec3::ZERO),
            levels,
        }
    }

    /// The light from blocks at `pos`; 0 outside the box.
    pub fn at(&self, pos: IVec3) -> u8 {
        let at = pos.as_i64vec3() - self.min.as_i64vec3();
        let size = self.size.as_i64vec3();
        if at.cmplt(bevy::math::I64Vec3::ZERO).any() || at.cmpge(size).any() {
            return 0;
        }
        usize::try_from((at.y * size.z + at.z) * size.x + at.x)
            .ok()
            .and_then(|index| self.levels.get(index))
            .copied()
            .unwrap_or(0)
    }

    /// Whether any place of the box is lit by a block.
    pub fn any(&self) -> bool {
        self.levels.iter().any(|level| *level > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::{door, glass, torch};
    use crate::fire::FIRE_ID;

    /// The light from blocks in a box at the origin of `size` places,
    /// `places`; dark everywhere where they do not fill it.
    fn spread(size: IVec3, places: &[LightPlace]) -> BlockLight {
        BlockLight::spread(IVec3::ZERO, size, places).unwrap_or(BlockLight {
            min: IVec3::ZERO,
            size: IVec3::ZERO,
            levels: Vec::new(),
        })
    }

    /// A box of 32 by 3 by 3 places of stone with a tunnel of air along x
    /// at y = 1, z = 1, and the block `id` at the start of the tunnel and
    /// the blocks of `along` at their places in it.
    fn tunnel(id: &str, states: &BlockStates, along: &[(i32, &str)]) -> BlockLight {
        let size = IVec3::new(32, 3, 3);
        let mut places = Vec::new();
        for y in 0..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    let in_tunnel = y == 1 && z == 1;
                    let block = match along.iter().find(|(at, _)| *at == x) {
                        _ if !in_tunnel => Some("wanderlands:block:stone"),
                        _ if x == 0 => Some(id),
                        Some((_, block)) => Some(*block),
                        None => None,
                    };
                    places.push(block.map_or(LightPlace::AIR, |block| LightPlace {
                        gives: given(block, states),
                        passes: lets_light_through(block),
                        dims: dimming(block),
                    }));
                }
            }
        }
        spread(size, &places)
    }

    /// The light in the tunnel of [`tunnel`], `blocks` from its start.
    fn in_tunnel(light: &BlockLight, blocks: i32) -> u8 {
        light.at(IVec3::new(blocks, 1, 1))
    }

    #[test]
    fn a_torch_in_the_dark_lights_a_place_three_blocks_away_three_levels_below_its_own() {
        // game-mechanics/LIGHT.md, Light sources: a torch gives 14, and
        // block light drops by 1 for each block of distance, counted along
        // the three axes; it reaches 13 blocks and no farther.
        let light = tunnel(torch::ID, &BlockStates::new(), &[]);
        assert_eq!(in_tunnel(&light, 0), 14, "a torch's own place");
        assert_eq!(in_tunnel(&light, 3), 11, "three blocks along the tunnel");
        assert!(
            in_tunnel(&light, 1) > in_tunnel(&light, 3),
            "brighter close by"
        );
        assert_eq!(in_tunnel(&light, 13), 1, "the end of a torch's reach");
        assert_eq!(in_tunnel(&light, 14), 0, "beyond a torch's reach");
        // In the open, a place one along and one up from the torch is 2
        // blocks away, counted along the axes.
        let mut places = vec![LightPlace::AIR; 9];
        places[0].gives = given(torch::ID, &BlockStates::new());
        let open = spread(IVec3::new(3, 3, 1), &places);
        assert_eq!(open.at(IVec3::new(1, 1, 0)), 12, "one along and one up");
    }

    #[test]
    fn lava_and_fire_light_more_than_a_torch_and_a_torch_more_than_a_burning_furnace() {
        // specification/BLOCKS.md, Light; game-mechanics/LIGHT.md, Light
        // sources: lava and fire 15, the torch 14, the burning furnace 13,
        // a cold furnace and every other block nothing.
        let burning = furnace::with_lit(&BlockStates::new(), true);
        let cold = BlockStates::new();
        let at_four = |id: &str, states: &BlockStates| in_tunnel(&tunnel(id, states, &[]), 4);
        let (lava, fire) = (at_four(LAVA_ID, &cold), at_four(FIRE_ID, &cold));
        let torch_light = at_four(torch::ID, &cold);
        let furnace_light = at_four(furnace::FURNACE_ID, &burning);
        assert_eq!(lava, fire, "lava and fire are equally bright");
        assert!(lava > torch_light, "lava lights more than a torch");
        assert!(torch_light > furnace_light, "a torch more than a furnace");
        assert!(furnace_light > 0, "a burning furnace gives light");
        for id in [
            furnace::FURNACE_ID,
            "wanderlands:block:stone",
            glass::ID,
            OBSIDIAN_ID,
            WATER_ID,
        ] {
            assert_eq!(at_four(id, &cold), 0, "{id} gives no light");
        }
    }

    #[test]
    fn light_passes_glass_unchanged_and_not_obsidian() {
        // specification/BLOCKS.md, Glass block and Obsidian: light passes
        // through glass with no loss and is blocked by obsidian.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        let glass = tunnel(torch::ID, &BlockStates::new(), &[(2, glass::ID)]);
        let obsidian = tunnel(torch::ID, &BlockStates::new(), &[(2, OBSIDIAN_ID)]);
        assert_eq!(in_tunnel(&glass, 5), in_tunnel(&open, 5), "behind glass");
        assert_eq!(in_tunnel(&obsidian, 5), 0, "behind obsidian");
    }

    #[test]
    fn light_passing_a_door_drops_four_levels_more_than_through_air() {
        // game-mechanics/LIGHT.md, Light: light passing through a wooden
        // door, open or closed, drops by 4 more levels than through air. The
        // door's states do not change its block kind, so one tunnel shows it.
        let open = tunnel(torch::ID, &BlockStates::new(), &[]);
        let door = tunnel(torch::ID, &BlockStates::new(), &[(2, door::ID)]);
        assert_eq!(in_tunnel(&door, 1), in_tunnel(&open, 1), "before the door");
        for at in [2, 5] {
            assert_eq!(
                in_tunnel(&door, at) + 4,
                in_tunnel(&open, at),
                "{at} blocks from the torch"
            );
        }
    }

    #[test]
    fn a_place_lit_by_the_sky_and_a_torch_has_the_higher_level() {
        // specification/BLOCKS.md, Light.
        assert_eq!(light_level(15, 11), 15);
        assert_eq!(light_level(4, 11), 11);
    }
}

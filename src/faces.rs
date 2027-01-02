//! The six face directions of a block, and a number for its place: pure geometry
//! that every area may use.

use bevy::math::IVec3;

/// The six directions out of a place, one for each face: the six places that
/// share a face with it.
pub const FACES: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

/// A number mixed from a block's place, the same for the same place on
/// every target: integer arithmetic only, no generator and no clock.
pub fn place_hash(pos: IVec3) -> u32 {
    let mut h = (pos.x as u32).wrapping_mul(0x8DA6_B343)
        ^ (pos.y as u32).wrapping_mul(0xD816_3841)
        ^ (pos.z as u32).wrapping_mul(0xCB1A_B31F);
    // Mix the bits (a common integer finaliser), so that neighbouring
    // places give unrelated numbers.
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h
}

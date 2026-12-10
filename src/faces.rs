//! The six face directions of a block: pure geometry that every area may use.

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

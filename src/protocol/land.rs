//! The land of one chunk as a message carries it: its blocks with their states
//! and the levels of its fluids, compressed (`PROTOCOL.md`, Land).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::parts::List;
use super::server::FluidLevel;
use super::values::Look;
use super::wire::{BadMessage, TooLarge, record};
use crate::world::block_world::CHUNK_PLACES;

/// The most bytes the land of one chunk unpacks to.
const MOST_UNPACKED: usize = 1024 * 1024;
/// The compression level: the library's own default.
const LEVEL: i32 = 0;

record! {
    /// The level of the fluid at a place of a chunk.
    FluidAt {
        /// Counted as in [`Land::places`].
        place: u16,
        level: FluidLevel,
    }
}

/// The land of one chunk. Reading its bytes does not tell whether it is whole;
/// [`PackedLand::unpack`] checks that.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Land {
    /// The different blocks of the chunk.
    palette: List<Look, CHUNK_PLACES>,
    /// For each place of the chunk which block of the palette is there: x
    /// first, then z, then the level.
    places: List<u16, CHUNK_PLACES>,
    /// The levels of its fluids, in the order of their places.
    fluids: List<FluidAt, CHUNK_PLACES>,
}

impl Land {
    /// The land of a chunk, if there is a block of the palette for each place
    /// and no fluid is given twice or out of order.
    pub fn new(palette: Vec<Look>, places: Vec<u16>, fluids: Vec<FluidAt>) -> Option<Self> {
        let land = Self {
            palette: List::new(palette)?,
            places: List::new(places)?,
            fluids: List::new(fluids)?,
        };
        land.is_whole().then_some(land)
    }

    fn is_whole(&self) -> bool {
        self.places.len() == CHUNK_PLACES
            && (self.places.iter()).all(|at| usize::from(*at) < self.palette.len())
            && self.fluids.is_sorted_by(|a, b| a.place < b.place)
    }

    pub fn palette(&self) -> &[Look] {
        &self.palette
    }

    pub fn places(&self) -> &[u16] {
        &self.places
    }

    pub fn fluids(&self) -> &[FluidAt] {
        &self.fluids
    }

    /// The land compressed for a message.
    pub fn pack(&self) -> Result<PackedLand, TooLarge> {
        let too_large = TooLarge("Chunk");
        let bytes = postcard::to_allocvec(self).map_err(|_| too_large)?;
        if bytes.len() > MOST_UNPACKED {
            return Err(too_large);
        }
        let packed = zstd::bulk::compress(&bytes, LEVEL).map_err(|_| too_large)?;
        Ok(PackedLand(packed))
    }
}

/// The compressed land of one chunk. Nothing is known of it until it is
/// unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedLand(Vec<u8>);

impl PackedLand {
    /// Unpacks the land. It stops at the most a chunk can have, and land that
    /// is damaged or not one whole chunk is refused.
    pub fn unpack(&self) -> Result<Land, BadMessage> {
        let bytes = zstd::bulk::decompress(&self.0, MOST_UNPACKED);
        let bytes = bytes.map_err(|_| BadMessage::Damaged)?;
        match postcard::take_from_bytes::<Land>(&bytes) {
            Ok((land, [])) if land.is_whole() => Ok(land),
            _ => Err(BadMessage::Damaged),
        }
    }

    /// Any bytes in the place of packed land.
    #[cfg(test)]
    pub(crate) fn of(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl Serialize for PackedLand {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_bytes(&self.0)
    }
}

impl<'de> Deserialize<'de> for PackedLand {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        // The bytes are those of the message, which is within its limit.
        <&[u8]>::deserialize(from).map(|bytes| Self(bytes.to_vec()))
    }
}

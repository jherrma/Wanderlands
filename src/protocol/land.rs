//! The land of one chunk as a message carries it: its blocks with their states
//! and the levels of its fluids, compressed (`PROTOCOL.md`, Land).

use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::parts::List;
use super::server::FluidLevel;
use super::values::Look;
use super::wire::{BadMessage, SERVER_LIMIT, TooLarge, record};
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

    /// What is written of the land, before it is compressed.
    Written {
        palette: List<Look, CHUNK_PLACES>,
        places: List<u16, CHUNK_PLACES>,
        fluids: List<FluidAt, CHUNK_PLACES>,
    }
}

/// The land of one chunk.
#[derive(Debug, Clone, PartialEq)]
pub struct Land {
    /// The different blocks of the chunk.
    palette: Vec<Look>,
    /// For each place of the chunk which block of the palette is there: x
    /// first, then z, then the level.
    places: Vec<u16>,
    /// The levels of its fluids, in the order of their places.
    fluids: Vec<FluidAt>,
}

impl Land {
    /// The land of a chunk, if there is a block of the palette for each place
    /// and no fluid is given twice or out of order.
    pub fn new(palette: Vec<Look>, places: Vec<u16>, fluids: Vec<FluidAt>) -> Option<Self> {
        let whole = places.len() == CHUNK_PLACES
            && palette.len() <= CHUNK_PLACES
            && places.iter().all(|at| usize::from(*at) < palette.len())
            && fluids.is_sorted_by(|a, b| a.place < b.place);
        whole.then_some(Self {
            palette,
            places,
            fluids,
        })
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
    pub fn pack(self) -> Result<PackedLand, TooLarge> {
        let too_large = || TooLarge("Chunk");
        let written = Written {
            palette: List::new(self.palette).ok_or_else(too_large)?,
            places: List::new(self.places).ok_or_else(too_large)?,
            fluids: List::new(self.fluids).ok_or_else(too_large)?,
        };
        let bytes = postcard::to_allocvec(&written).map_err(|_| too_large())?;
        if bytes.len() > MOST_UNPACKED {
            return Err(too_large());
        }
        let packed = zstd::bulk::compress(&bytes, LEVEL).map_err(|_| too_large())?;
        if packed.len() > SERVER_LIMIT {
            return Err(too_large());
        }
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
        match postcard::take_from_bytes::<Written>(&bytes) {
            Ok((written, [])) => Land::new(
                written.palette.into_vec(),
                written.places.into_vec(),
                written.fluids.into_vec(),
            )
            .ok_or(BadMessage::Damaged),
            _ => Err(BadMessage::Damaged),
        }
    }

    /// Any bytes in the place of packed land.
    #[cfg(test)]
    pub(super) fn of(bytes: Vec<u8>) -> Self {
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
        struct Packed;

        impl Visitor<'_> for Packed {
            type Value = PackedLand;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("the packed land of a chunk")
            }

            // The bytes are those of the message, which is within its limit.
            fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<PackedLand, E> {
                Ok(PackedLand(bytes.to_vec()))
            }
        }

        from.deserialize_bytes(Packed)
    }
}

//! The wood bucket and the iron bucket (issue #714; `specification/ITEMS.md`,
//! Containers): each is one item when empty and another when it holds a
//! fluid. The wood bucket holds water only; the iron bucket holds water or
//! lava.
//!
//! Filling a bucket from still water or lava and pouring it out are in
//! [`crate::player::buckets`]; here are the items. Which empty bucket a filled one leaves
//! when a recipe takes its fluid is in the item definitions
//! (`data/scripts/core/items.lua`).

use crate::blocks::breaking::{LAVA_ID, WATER_ID};

/// The material of a bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BucketMaterial {
    Wood,
    Iron,
}

/// What a bucket holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Contents {
    Empty,
    Water,
    Lava,
}

/// One bucket item: its material and what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bucket {
    pub material: BucketMaterial,
    pub contents: Contents,
}

impl Bucket {
    /// Every bucket item there is: the wood bucket has no lava form.
    pub const ALL: [Bucket; 5] = [
        Bucket::new(BucketMaterial::Wood, Contents::Empty),
        Bucket::new(BucketMaterial::Wood, Contents::Water),
        Bucket::new(BucketMaterial::Iron, Contents::Empty),
        Bucket::new(BucketMaterial::Iron, Contents::Water),
        Bucket::new(BucketMaterial::Iron, Contents::Lava),
    ];

    const fn new(material: BucketMaterial, contents: Contents) -> Bucket {
        Bucket { material, contents }
    }

    /// The full id of the item.
    pub const fn id(self) -> &'static str {
        match (self.material, self.contents) {
            (BucketMaterial::Wood, Contents::Empty) => "wanderlands:item:wood_bucket",
            (BucketMaterial::Wood, Contents::Water) => "wanderlands:item:wood_water_bucket",
            // The wood bucket can never hold lava; this id is never made.
            (BucketMaterial::Wood, Contents::Lava) => "wanderlands:item:wood_bucket",
            (BucketMaterial::Iron, Contents::Empty) => "wanderlands:item:iron_bucket",
            (BucketMaterial::Iron, Contents::Water) => "wanderlands:item:iron_water_bucket",
            (BucketMaterial::Iron, Contents::Lava) => "wanderlands:item:iron_lava_bucket",
        }
    }

    /// The bucket item with this full id, if it is one.
    pub fn from_id(id: &str) -> Option<Bucket> {
        Bucket::ALL.into_iter().find(|bucket| bucket.id() == id)
    }

    /// The full id of the fluid it holds; `None` for an empty bucket.
    pub const fn fluid(self) -> Option<&'static str> {
        match self.contents {
            Contents::Empty => None,
            Contents::Water => Some(WATER_ID),
            Contents::Lava => Some(LAVA_ID),
        }
    }

    /// The bucket of the same material that holds the fluid with the full id
    /// `fluid`; `None` if there is none, as for lava in a wood bucket.
    pub fn filled_with(self, fluid: &str) -> Option<Bucket> {
        Bucket::ALL
            .into_iter()
            .find(|bucket| bucket.material == self.material && bucket.fluid() == Some(fluid))
    }

    /// The same bucket, empty.
    pub const fn emptied(self) -> Bucket {
        Bucket::new(self.material, Contents::Empty)
    }
}

/// The id of the empty wood bucket.
pub const WOOD_BUCKET_ID: &str = Bucket::new(BucketMaterial::Wood, Contents::Empty).id();
/// The id of the empty iron bucket.
pub const IRON_BUCKET_ID: &str = Bucket::new(BucketMaterial::Iron, Contents::Empty).id();
/// The id of the wood bucket of water.
pub const WOOD_WATER_BUCKET_ID: &str = Bucket::new(BucketMaterial::Wood, Contents::Water).id();
/// The id of the iron bucket of water.
pub const IRON_WATER_BUCKET_ID: &str = Bucket::new(BucketMaterial::Iron, Contents::Water).id();
/// The id of the iron bucket of lava.
pub const IRON_LAVA_BUCKET_ID: &str = Bucket::new(BucketMaterial::Iron, Contents::Lava).id();

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::content::core;

    #[test]
    fn the_wood_bucket_has_no_lava_form() {
        // specification/ITEMS.md, Containers.
        assert!(
            Bucket::ALL
                .iter()
                .all(|b| !(b.material == BucketMaterial::Wood && b.contents == Contents::Lava))
        );
        assert!(Bucket::ALL.contains(&Bucket {
            material: BucketMaterial::Iron,
            contents: Contents::Lava
        }));
    }

    #[test]
    fn a_bucket_of_water_leaves_the_empty_bucket_of_its_own_material() {
        // specification/ITEMS.md, Containers; issue #209. The item definitions say what a
        // recipe that uses an item up leaves of it.
        let left_after_recipe = |id: &str| core().emptied(id);
        assert_eq!(
            left_after_recipe(WOOD_WATER_BUCKET_ID),
            Some(WOOD_BUCKET_ID)
        );
        assert_eq!(
            left_after_recipe(IRON_WATER_BUCKET_ID),
            Some(IRON_BUCKET_ID)
        );
        assert_eq!(left_after_recipe(WOOD_BUCKET_ID), None);
        assert_eq!(left_after_recipe("wanderlands:item:iron_lava_bucket"), None);
        assert_eq!(left_after_recipe("wanderlands:item:wheat"), None);
    }
}

//! The wood bucket and the iron bucket (issue #714; `specification/ITEMS.md`,
//! Containers): each is one item when empty and another when it holds a
//! fluid. The wood bucket holds water only; the iron bucket holds water or
//! lava. The names of the filled buckets are open in the spec, so their ids
//! are proposed here: `wanderlands:wood_water_bucket` and so on.
//!
//! Filling a bucket from still water or lava and pouring it out are in the
//! fluid issues; here are the items, and which empty bucket a filled one
//! leaves when a recipe takes its fluid.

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
            (BucketMaterial::Wood, Contents::Empty) => "wanderlands:wood_bucket",
            (BucketMaterial::Wood, Contents::Water) => "wanderlands:wood_water_bucket",
            // The wood bucket can never hold lava; this id is never made.
            (BucketMaterial::Wood, Contents::Lava) => "wanderlands:wood_bucket",
            (BucketMaterial::Iron, Contents::Empty) => "wanderlands:iron_bucket",
            (BucketMaterial::Iron, Contents::Water) => "wanderlands:iron_water_bucket",
            (BucketMaterial::Iron, Contents::Lava) => "wanderlands:iron_lava_bucket",
        }
    }

    /// The bucket item with this full id, if it is one.
    pub fn from_id(id: &str) -> Option<Bucket> {
        Bucket::ALL.into_iter().find(|bucket| bucket.id() == id)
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

/// The empty bucket a bucket of water leaves when a recipe takes its water
/// (`specification/ITEMS.md`, Containers: the dough recipe leaves the bucket
/// empty); `None` for every other item.
pub fn left_after_recipe(id: &str) -> Option<&'static str> {
    Bucket::from_id(id)
        .filter(|bucket| bucket.contents == Contents::Water)
        .map(|bucket| bucket.emptied().id())
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::is_valid_id;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn every_bucket_has_a_valid_id_of_its_own() {
        let mut seen = std::collections::BTreeSet::new();
        for bucket in Bucket::ALL {
            assert!(is_valid_id(bucket.id()), "{bucket:?}");
            assert!(seen.insert(bucket.id()), "{bucket:?} shares its id");
            assert_eq!(Bucket::from_id(bucket.id()), Some(bucket));
        }
    }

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
        // specification/ITEMS.md, Containers; issue #209.
        assert_eq!(
            left_after_recipe(WOOD_WATER_BUCKET_ID),
            Some(WOOD_BUCKET_ID)
        );
        assert_eq!(
            left_after_recipe(IRON_WATER_BUCKET_ID),
            Some(IRON_BUCKET_ID)
        );
        assert_eq!(left_after_recipe(WOOD_BUCKET_ID), None);
        assert_eq!(left_after_recipe("wanderlands:iron_lava_bucket"), None);
        assert_eq!(left_after_recipe("wanderlands:wheat"), None);
    }
}

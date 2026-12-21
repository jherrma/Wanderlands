//! The id rules of blocks, items, fluids, recipes and creatures (`game-mechanics/BLOCKS.md`, Ids):
//! every id is `namespace:kind:descriptor`, of any length. This is the one place that knows the
//! kinds, that reads, checks and changes the kind of an id, and that reads an id of the earlier
//! form `namespace:name`.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The namespace of the base game (`game-mechanics/BLOCKS.md`, Ids).
pub const BASE_NAMESPACE: &str = "wanderlands";

/// What an id names: its second part (`game-mechanics/BLOCKS.md`, Ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdKind {
    /// A block in the world.
    Block,
    /// An item in a slot, held or dropped.
    Item,
    /// A fluid in the world.
    Fluid,
    /// A crafting or furnace recipe.
    Recipe,
    /// A creature kind.
    Creature,
}

impl IdKind {
    /// Every kind.
    pub const ALL: [IdKind; 5] = [
        IdKind::Block,
        IdKind::Item,
        IdKind::Fluid,
        IdKind::Recipe,
        IdKind::Creature,
    ];

    /// The kind as an id writes it.
    pub fn name(self) -> &'static str {
        match self {
            IdKind::Block => "block",
            IdKind::Item => "item",
            IdKind::Fluid => "fluid",
            IdKind::Recipe => "recipe",
            IdKind::Creature => "creature",
        }
    }

    fn from_name(name: &str) -> Option<IdKind> {
        IdKind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// An id read into its three parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id<'a> {
    pub namespace: &'a str,
    pub kind: IdKind,
    pub descriptor: &'a str,
}

/// Whether `part` is a namespace or a descriptor: lower-case letters, digits and `_`, at least one.
fn part_ok(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The parts of `id`, if it follows the id rules (`game-mechanics/BLOCKS.md`, Ids).
pub fn parse_id(id: &str) -> Option<Id<'_>> {
    let mut parts = id.split(':');
    let (namespace, kind, descriptor) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !part_ok(namespace) || !part_ok(descriptor) {
        return None;
    }
    Some(Id {
        namespace,
        kind: IdKind::from_name(kind)?,
        descriptor,
    })
}

/// Whether `id` follows the id rules (`game-mechanics/BLOCKS.md`, Ids).
pub fn is_valid_id(id: &str) -> bool {
    parse_id(id).is_some()
}

/// The kind of `id`, if it is a valid id.
pub fn kind_of(id: &str) -> Option<IdKind> {
    parse_id(id).map(|id| id.kind)
}

/// Whether `id` is a valid id of the kind `kind`.
pub fn is_id_of(id: &str, kind: IdKind) -> bool {
    kind_of(id) == Some(kind)
}

/// Whether `id` is of the earlier form `namespace:name` (`game-mechanics/BLOCKS.md`, Ids), which
/// a save written before may hold.
pub fn is_earlier_form_id(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(namespace, name)| part_ok(namespace) && part_ok(name))
}

/// The namespace of `id`, of any form: the text before the first `:`.
pub fn namespace_of(id: &str) -> &str {
    id.split_once(':').map_or("", |(namespace, _)| namespace)
}

/// The id with the namespace and descriptor of `id` and the kind `kind`; `None` if `id` is not a
/// valid id.
pub fn with_kind(id: &str, kind: IdKind) -> Option<String> {
    let id = parse_id(id)?;
    Some(format!(
        "{}:{}:{}",
        id.namespace,
        kind.name(),
        id.descriptor
    ))
}

/// The id of the item that stands for the block `block`: the same namespace and descriptor with
/// the kind `item`. `None` if `block` is not a block id.
pub fn item_of_block(block: &str) -> Option<String> {
    is_id_of(block, IdKind::Block)
        .then(|| with_kind(block, IdKind::Item))
        .flatten()
}

/// The id of the block the item `item` is placed as, if it is one: the same namespace and
/// descriptor with the kind `block`. `None` if `item` is not an item id.
pub fn block_of_item(item: &str) -> Option<String> {
    is_id_of(item, IdKind::Item)
        .then(|| with_kind(item, IdKind::Block))
        .flatten()
}

/// Keeps one copy of every text it is given for as long as the program runs. Only ids and names
/// the game or its content defines are given, so the pool stays as small as the content.
pub fn intern(text: &str) -> &'static str {
    static POOL: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut pool = POOL
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = pool.get(text) {
        return known;
    }
    let kept: &'static str = Box::leak(text.to_owned().into_boxed_str());
    pool.insert(kept);
    kept
}

/// The item of the defined block `block`, kept for as long as the program runs; `block` itself if
/// it is no block id. Use it only for blocks the game or its content defines (see [`intern`]).
pub fn item_of_defined_block(block: &'static str) -> &'static str {
    item_of_block(block).map_or(block, |item| intern(&item))
}

/// The block of the defined item `item`, kept for as long as the program runs; `None` if `item`
/// is no item id. Use it only for items the game or its content defines (see [`intern`]).
pub fn block_of_defined_item(item: &str) -> Option<&'static str> {
    block_of_item(item).map(|block| intern(&block))
}

/// The prefix of the earlier fluid names: `namespace:fluid_water` was water.
const EARLIER_FLUID_PREFIX: &str = "fluid_";

/// The current id of `id` in a block position: a valid block or fluid id is kept, and an id of
/// the earlier form `namespace:name` is read as the block `namespace:block:name`, or as the fluid
/// `namespace:fluid:x` where its name is `fluid_x` (`game-mechanics/BLOCKS.md`, Ids). `None` for
/// any other text.
pub fn current_block_id(id: &str) -> Option<String> {
    match kind_of(id) {
        Some(IdKind::Block | IdKind::Fluid) => return Some(id.to_owned()),
        Some(_) => return None,
        None => {}
    }
    if !is_earlier_form_id(id) {
        return None;
    }
    let (namespace, name) = id.split_once(':')?;
    let current = match name.strip_prefix(EARLIER_FLUID_PREFIX) {
        Some(fluid) if part_ok(fluid) => format!("{namespace}:fluid:{fluid}"),
        _ => format!("{namespace}:block:{name}"),
    };
    is_valid_id(&current).then_some(current)
}

/// The current id of `id` in an item position: a valid item id is kept, and an id of the earlier
/// form `namespace:name` is read as the item `namespace:item:name` (`game-mechanics/BLOCKS.md`,
/// Ids). `None` for any other text.
pub fn current_item_id(id: &str) -> Option<String> {
    match kind_of(id) {
        Some(IdKind::Item) => return Some(id.to_owned()),
        Some(_) => return None,
        None => {}
    }
    if !is_earlier_form_id(id) {
        return None;
    }
    let (namespace, name) = id.split_once(':')?;
    let current = format!("{namespace}:item:{name}");
    is_valid_id(&current).then_some(current)
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn id_rules_accept_and_reject() {
        // game-mechanics/BLOCKS.md, Ids.
        assert!(is_valid_id("wanderlands:block:grass_block"));
        assert!(is_valid_id("wanderlands:item:dirt"));
        assert!(is_valid_id("wanderlands:fluid:water"));
        assert!(is_valid_id("wanderlands:recipe:planks"));
        assert!(is_valid_id("wanderlands:creature:placeholder_cube"));
        assert!(is_valid_id("pack_2:item:x9"));
        for bad in [
            "",
            "dirt",
            "wanderlands:dirt",
            "wanderlands:fluid_water",
            ":block:dirt",
            "wanderlands:block:",
            "wanderlands::dirt",
            "wanderlands:stone:dirt",
            "wanderlands:Block:dirt",
            "wanderlands:block:dirt:x",
            "Wanderlands:block:dirt",
            "wanderlands:block:grass-block",
            "wanderlands:block:grass block",
            "wanderlands:block:dïrt",
        ] {
            assert!(!is_valid_id(bad), "{bad:?} breaks the id rules");
        }
        assert!(
            is_valid_id(&format!("a:item:{}", "b".repeat(1000))),
            "an id has no upper limit on its length"
        );
    }

    // A save written before keeps its blocks and items (game-mechanics/BLOCKS.md, Ids).
    #[test]
    fn an_earlier_id_is_read_as_the_kind_its_place_names() {
        let cases = [
            (
                "wanderlands:dirt",
                "wanderlands:block:dirt",
                "wanderlands:item:dirt",
            ),
            ("ruby_mod:ruby", "ruby_mod:block:ruby", "ruby_mod:item:ruby"),
        ];
        for (earlier, block, item) in cases {
            assert_eq!(current_block_id(earlier).as_deref(), Some(block));
            assert_eq!(current_item_id(earlier).as_deref(), Some(item));
        }
        assert_eq!(
            current_block_id("wanderlands:fluid_water").as_deref(),
            Some("wanderlands:fluid:water"),
            "an earlier fluid name is the fluid"
        );
        assert_eq!(
            current_block_id("wanderlands:block:stone").as_deref(),
            Some("wanderlands:block:stone"),
            "a current id is kept"
        );
        for bad in [
            "",
            "dirt",
            "wanderlands:",
            "Wanderlands:dirt",
            "a:b:c:d",
            "wanderlands:item:dirt",
        ] {
            assert_eq!(current_block_id(bad), None, "{bad:?} names no block");
        }
        assert_eq!(
            current_item_id("wanderlands:block:dirt"),
            None,
            "a block id is no item"
        );
    }
}

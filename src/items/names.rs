//! The name of an item as the player sees it (`specification/ITEMS.md`, What
//! an item is; the names are in `FEATURE-NAMES.md`). Most names are the
//! descriptor of the item's id in plain writing; an item whose name differs says
//! so in its definition (`data/scripts/core/items.lua`).

use crate::ids::parse_id;
use crate::items::stack::ItemStack;
use crate::scripting::content::active;

/// The name of the items of `stack`, with a capital first letter.
pub fn item_name(stack: &ItemStack) -> String {
    let named = active()
        .item(&stack.id)
        .and_then(|item| item.name?.of(&stack.states));
    let name = named.map_or_else(
        || {
            // An id that breaks the id rules is shown as it is.
            let id = stack.id.as_str();
            parse_id(id)
                .map_or(id, |id| id.descriptor)
                .replace('_', " ")
        },
        str::to_owned,
    );
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::state::tree_states;
    use crate::items::buckets::{IRON_LAVA_BUCKET_ID, IRON_WATER_BUCKET_ID, WOOD_WATER_BUCKET_ID};

    #[test]
    fn an_item_has_its_recorded_name() {
        // FEATURE-NAMES.md, Terrain and resources, and Crafting and tools; the
        // capital first letter is that of the approved mockups.
        for (id, tree, name) in [
            ("wanderlands:item:wood_pickaxe", None, "Wood pickaxe"),
            ("wanderlands:item:glass", None, "Glass block"),
            (WOOD_WATER_BUCKET_ID, None, "Wood bucket of water"),
            (IRON_WATER_BUCKET_ID, None, "Iron bucket of water"),
            (IRON_LAVA_BUCKET_ID, None, "Iron bucket of lava"),
            ("wanderlands:item:log", Some("birch"), "Birch log"),
            ("wanderlands:item:planks", Some("oak"), "Oak planks"),
            ("wanderlands:item:leaves", Some("beech"), "Beech leaves"),
            ("wanderlands:item:leaves", Some("pine"), "Pine needles"),
            ("wanderlands:item:sapling", Some("pine"), "Pine sapling"),
            ("wanderlands:item:wooden_stairs", Some("oak"), "Oak stairs"),
        ] {
            let stack = ItemStack::new(id, 2);
            let stack = match tree {
                Some(tree) => stack.with_states(tree_states(tree)),
                None => stack,
            };
            assert_eq!(item_name(&stack), name, "{id} {tree:?}");
        }
    }

    #[test]
    fn an_item_of_an_unknown_kind_or_a_broken_id_still_has_a_name() {
        // No spec names such items; AGENTS.md rule 28: a save may hold them.
        for id in ["some_mod:item:odd_thing", "no id at all", "é"] {
            assert!(!item_name(&ItemStack::new(id, 1)).is_empty(), "{id}");
        }
    }
}

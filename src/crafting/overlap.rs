//! Whether two crafting recipes would make something from the same grid
//! (`specification/RECIPES.md`, Recipes of mods): such a pair is a load error, and neither
//! recipe is used.
//!
//! Every grid a recipe matches in the workbench grid is described by its arrangements: for each
//! variant, each place its pattern fits, as it is and mirrored, and each way to lay its loose
//! inputs in the other slots, the set of items each slot may hold. Two recipes overlap when some
//! arrangement of the first can be filled so that the second matches it too. A grid of the
//! inventory lies inside the workbench grid in the same arrangement, so the workbench grid is
//! the only one to try. What the recipes make is not compared. A tree type a key asks for is
//! compared; that the output copies one tree type from all the items is not, so such a recipe
//! overlaps with one that takes the same items in mixed tree types.

use super::recipes::{Key, Recipe};
use crate::blocks::tree_type::TreeType;

/// An item a slot may hold: its id and, if it must have one, its tree type.
type Wanted = (&'static str, Option<TreeType>);

/// Whether one item can be both `a` and `b`.
fn same(a: &Wanted, b: &Wanted) -> bool {
    a.0 == b.0 && (a.1.is_none() || b.1.is_none() || a.1 == b.1)
}

/// The items a loose input may be.
fn loose_items(ids: &[&'static str]) -> Vec<Wanted> {
    ids.iter().map(|id| (*id, None)).collect()
}

/// The width and height of the largest grid.
const SIDE: usize = 3;
/// The slots of the largest grid.
const SLOTS: usize = SIDE * SIDE;

/// The items each slot of an arrangement may hold, row by row from the top left; `None` for a
/// slot that stays empty.
type Arrangement = Vec<Option<Vec<Wanted>>>;

/// The most arrangements of one recipe that are tried; a recipe with more, which only a recipe
/// with many different loose inputs has, is taken to overlap with every recipe it shares an item
/// with.
pub const MAX_ARRANGEMENTS: usize = 20_000;

/// Whether some grid would match both `a` and `b`.
pub fn overlap(a: &Recipe, b: &Recipe) -> bool {
    if items_per_craft(a) != items_per_craft(b) {
        return false;
    }
    let shares_an_item = a.taken_ids().iter().any(|id| b.taken_ids().contains(id));
    if !shares_an_item {
        return false;
    }
    match arrangements(a) {
        Some(all) => all.iter().any(|arrangement| fits(b, arrangement)),
        None => true,
    }
}

/// How many items one craft of `recipe` takes: one for each filled slot.
fn items_per_craft(recipe: &Recipe) -> usize {
    let pattern = recipe
        .pattern
        .iter()
        .flat_map(|row| row.bytes())
        .filter(|letter| *letter != b'.')
        .count();
    pattern
        + recipe
            .loose
            .iter()
            .map(|input| input.count as usize)
            .sum::<usize>()
}

/// The variants a recipe's slots by variant may hold, or one `None` for a recipe without them.
fn variants(recipe: &Recipe) -> Vec<Option<&'static str>> {
    let mut names: Vec<Option<&'static str>> = Vec::new();
    for (_, key) in &recipe.keys {
        if let Key::Variants(pairs) = key {
            for (name, _) in pairs {
                if !names.contains(&Some(*name)) {
                    names.push(Some(*name));
                }
            }
        }
    }
    if names.is_empty() {
        names.push(None);
    }
    names
}

/// The items a slot with the key `letter` may hold in the variant `variant`; `None` for an empty
/// slot ("."), and an empty list for a slot no item can fill in that variant.
fn wanted(recipe: &Recipe, letter: u8, variant: Option<&str>) -> Option<Vec<Wanted>> {
    let key = recipe
        .keys
        .iter()
        .find(|(key, _)| *key == letter)
        .map(|(_, key)| key)?;
    Some(match key {
        Key::Ids(ids) => loose_items(ids),
        Key::Tree(ids, tree) => ids.iter().map(|id| (*id, Some(*tree))).collect(),
        Key::Variants(pairs) => pairs
            .iter()
            .filter(|(name, _)| Some(*name) == variant)
            .map(|(_, id)| (*id, None))
            .collect(),
    })
}

/// Each place `recipe`'s pattern lies in the largest grid: its top left corner and whether it is
/// mirrored. A recipe without a pattern has one place, of no slots.
fn places(recipe: &Recipe) -> Vec<(usize, usize, bool)> {
    let height = recipe.pattern.len();
    let width = recipe.pattern.first().map_or(0, String::len);
    if width == 0 || height == 0 {
        return vec![(0, 0, false)];
    }
    if width > SIDE || height > SIDE {
        return Vec::new();
    }
    let mut all = Vec::new();
    for row in 0..=SIDE - height {
        for column in 0..=SIDE - width {
            all.push((column, row, false));
            all.push((column, row, true));
        }
    }
    all
}

/// What the pattern of `recipe` wants in the slot `slot` when it lies at `place`: `Ok(None)` for
/// a slot outside the pattern, `Ok(Some(None))` for an empty slot of the pattern and
/// `Ok(Some(Some(items)))` for a slot it fills.
#[allow(
    clippy::type_complexity,
    reason = "the three cases are spelled out in the comment"
)]
fn pattern_slot(
    recipe: &Recipe,
    place: (usize, usize, bool),
    variant: Option<&str>,
    slot: usize,
) -> Option<Option<Vec<Wanted>>> {
    let (column, row) = (slot % SIDE, slot / SIDE);
    let height = recipe.pattern.len();
    let width = recipe.pattern.first().map_or(0, String::len);
    let (left, top, mirrored) = place;
    if !(left..left + width).contains(&column) || !(top..top + height).contains(&row) {
        return None;
    }
    let c = column - left;
    let letter_column = if mirrored { width - 1 - c } else { c };
    let letter = recipe
        .pattern
        .get(row - top)
        .and_then(|line| line.as_bytes().get(letter_column))
        .copied()
        .unwrap_or(b'.');
    Some(wanted(recipe, letter, variant))
}

/// Every arrangement of `recipe` in the largest grid, or `None` when there are more than
/// [`MAX_ARRANGEMENTS`].
fn arrangements(recipe: &Recipe) -> Option<Vec<Arrangement>> {
    let mut all = Vec::new();
    for variant in variants(recipe) {
        for place in places(recipe) {
            let mut arrangement: Arrangement = vec![None; SLOTS];
            let mut outside = Vec::new();
            let mut possible = true;
            for (slot, cell) in arrangement.iter_mut().enumerate() {
                match pattern_slot(recipe, place, variant, slot) {
                    None => outside.push(slot),
                    Some(None) => {}
                    Some(Some(items)) => {
                        possible &= !items.is_empty();
                        *cell = Some(items);
                    }
                }
            }
            if possible {
                let mut left: Vec<u32> = recipe.loose.iter().map(|input| input.count).collect();
                lay_loose(recipe, &outside, &mut left, &mut arrangement, &mut all)?;
            }
        }
    }
    Some(all)
}

/// Adds to `all` every way to lay the loose inputs still to place, `left` of each, in the slots
/// `outside`. `None` when there would be more than [`MAX_ARRANGEMENTS`].
fn lay_loose(
    recipe: &Recipe,
    outside: &[usize],
    left: &mut Vec<u32>,
    arrangement: &mut Arrangement,
    all: &mut Vec<Arrangement>,
) -> Option<()> {
    let Some((&slot, rest)) = outside.split_first() else {
        if left.iter().all(|count| *count == 0) {
            if all.len() >= MAX_ARRANGEMENTS {
                return None;
            }
            all.push(arrangement.clone());
        }
        return Some(());
    };
    let still_to_place: u32 = left.iter().sum();
    if still_to_place as usize > outside.len() {
        return Some(());
    }
    // The slot stays empty, or holds one of the loose inputs still to place.
    lay_loose(recipe, rest, left, arrangement, all)?;
    for (index, input) in recipe.loose.iter().enumerate() {
        if left.get(index).is_some_and(|count| *count > 0) {
            if let Some(count) = left.get_mut(index) {
                *count -= 1;
            }
            if let Some(cell) = arrangement.get_mut(slot) {
                *cell = Some(loose_items(&input.ids));
            }
            lay_loose(recipe, rest, left, arrangement, all)?;
            if let Some(cell) = arrangement.get_mut(slot) {
                *cell = None;
            }
            if let Some(count) = left.get_mut(index) {
                *count += 1;
            }
        }
    }
    Some(())
}

/// Whether some grid filled from `arrangement` matches `recipe`.
fn fits(recipe: &Recipe, arrangement: &Arrangement) -> bool {
    variants(recipe).into_iter().any(|variant| {
        places(recipe).into_iter().any(|place| {
            let mut outside: Vec<&Vec<Wanted>> = Vec::new();
            for (slot, cell) in arrangement.iter().enumerate() {
                match (pattern_slot(recipe, place, variant, slot), cell) {
                    (None, None) | (Some(None), None) => {}
                    (None, Some(items)) => outside.push(items),
                    (Some(Some(wanted)), Some(items)) => {
                        if !wanted.iter().any(|a| items.iter().any(|b| same(a, b))) {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
            let mut left: Vec<u32> = recipe.loose.iter().map(|input| input.count).collect();
            assign_loose(recipe, &outside, &mut left)
        })
    })
}

/// Whether the slots `outside`, each of which may hold the items it names, can be the loose
/// inputs of `recipe`, `left` of each, exactly.
fn assign_loose(recipe: &Recipe, outside: &[&Vec<Wanted>], left: &mut Vec<u32>) -> bool {
    let Some((items, rest)) = outside.split_first() else {
        return left.iter().all(|count| *count == 0);
    };
    for (index, input) in recipe.loose.iter().enumerate() {
        let room = left.get(index).is_some_and(|count| *count > 0);
        if room && items.iter().any(|(id, _)| input.ids.contains(id)) {
            if let Some(count) = left.get_mut(index) {
                *count -= 1;
            }
            let found = assign_loose(recipe, rest, left);
            if let Some(count) = left.get_mut(index) {
                *count += 1;
            }
            if found {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crafting::recipes::{Loose, Out};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A recipe of `pattern` whose letters each stand for the item of the same name.
    fn shaped(pattern: &[&str], loose: Vec<Loose>) -> Recipe {
        let mut keys: Vec<(u8, Key)> = Vec::new();
        for letter in pattern.iter().flat_map(|row| row.bytes()) {
            if letter != b'.' && !keys.iter().any(|(key, _)| *key == letter) {
                let id: &'static str = match letter {
                    b'A' => "test:a",
                    b'B' => "test:b",
                    _ => "test:c",
                };
                keys.push((letter, Key::Ids(vec![id])));
            }
        }
        Recipe {
            id: None,
            replaces: None,
            from: String::new(),
            pattern: pattern.iter().map(|row| (*row).to_owned()).collect(),
            keys,
            loose,
            output: Out::Id("test:out"),
            count: 1,
        }
    }

    fn loose(ids: &[&'static str], count: u32) -> Loose {
        Loose {
            ids: ids.to_vec(),
            count,
            leaves: false,
        }
    }

    #[test]
    fn a_pattern_and_its_mirror_image_overlap() {
        // specification/RECIPES.md, What a recipe is: a pattern also matches mirrored.
        assert!(overlap(&shaped(&["AB"], vec![]), &shaped(&["BA"], vec![])));
    }

    #[test]
    fn patterns_of_other_items_or_shapes_do_not_overlap() {
        assert!(!overlap(&shaped(&["AB"], vec![]), &shaped(&["AA"], vec![])));
        assert!(!overlap(
            &shaped(&["A", "B"], vec![]),
            &shaped(&["AB"], vec![])
        ));
        assert!(!overlap(
            &shaped(&["A.", ".B"], vec![]),
            &shaped(&["AB"], vec![])
        ));
    }

    #[test]
    fn loose_inputs_overlap_with_a_pattern_that_holds_them_where_they_lie() {
        // A beside B, the B loose, is also the pattern AB.
        let a_and_loose_b = shaped(&["A"], vec![loose(&["test:b"], 1)]);
        assert!(overlap(&a_and_loose_b, &shaped(&["AB"], vec![])));
        assert!(overlap(&shaped(&["AB"], vec![]), &a_and_loose_b));
        assert!(
            !overlap(&a_and_loose_b, &shaped(&["A", "A"], vec![])),
            "no B"
        );
        let only_loose = shaped(&[], vec![loose(&["test:a", "test:b"], 2)]);
        assert!(overlap(&only_loose, &shaped(&["A", "B"], vec![])));
        assert!(!overlap(&only_loose, &shaped(&["ABA"], vec![])), "3 items");
    }

    /// A recipe whose two slots side by side hold the same variant: two A or two B.
    fn two_of_one_variant() -> Recipe {
        let mut recipe = shaped(&["VV"], vec![]);
        recipe.keys = vec![(b'V', Key::Variants(vec![("x", "test:a"), ("y", "test:b")]))];
        recipe.output = Out::Variants(vec![("x", "test:out"), ("y", "test:out")]);
        recipe
    }

    #[test]
    fn overlap_agrees_with_trying_every_grid() {
        // A differential test (AGENTS.md rule 53): two recipes overlap exactly when some grid of
        // the workbench, filled with A, B or nothing, is matched by both.
        let content = crate::scripting::content::Content::empty();
        let recipes = [
            shaped(&["AB"], vec![]),
            shaped(&["BA"], vec![]),
            shaped(&["AA"], vec![]),
            shaped(&["A", "B"], vec![]),
            shaped(&["A.", ".B"], vec![]),
            shaped(&["A"], vec![loose(&["test:b"], 1)]),
            shaped(&["AB"], vec![loose(&["test:a"], 1)]),
            shaped(&[], vec![loose(&["test:a", "test:b"], 2)]),
            shaped(&[], vec![loose(&["test:a"], 1), loose(&["test:b"], 1)]),
            shaped(&["A.A", ".A."], vec![]),
            shaped(&["AAA"], vec![]),
            shaped(&["B"], vec![loose(&["test:a"], 2)]),
            two_of_one_variant(),
        ];
        let items = [None, Some("test:a"), Some("test:b")];
        let grids: Vec<crate::crafting::recipes::Grid> = (0..3usize.pow(9))
            .map(|mut n| {
                let mut grid = crate::crafting::recipes::Grid::workbench();
                for slot in 0..9 {
                    let item = items[n % 3].map(crate::crafting::recipes::Item::plain);
                    assert!(grid.put(slot % 3, slot / 3, item));
                    n /= 3;
                }
                grid
            })
            .collect();
        let matched: Vec<Vec<bool>> = recipes
            .iter()
            .map(|recipe| {
                grids
                    .iter()
                    .map(|grid| crate::crafting::recipes::matches(&content, recipe, grid))
                    .collect()
            })
            .collect();
        for (i, a) in recipes.iter().enumerate() {
            for (j, b) in recipes.iter().enumerate() {
                let by_grids = matched[i].iter().zip(&matched[j]).any(|(x, y)| *x && *y);
                assert_eq!(overlap(a, b), by_grids, "recipes {i} and {j}");
            }
        }
    }
}

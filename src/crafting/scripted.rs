//! Crafting that scripts add (issue 777, a spike). The built-in recipes come first: a script can
//! add a recipe but never replace one. A script that fails is reported with its name and counts
//! as making nothing.

use bevy::log::warn;

use super::recipes::{Grid, Item, craft};
use crate::scripting::Script;
use crate::scripting::craft::GridView;

/// What the grid makes: the built-in recipes first, then each of `scripts` in order. `known` is
/// every item id a script may make.
pub fn craft_with_scripts(
    grid: &Grid,
    scripts: &[Script],
    known: &[&'static str],
) -> Option<(Item, u32)> {
    if let Some(made) = craft(grid) {
        return Some(made);
    }
    let view = view_of(grid);
    scripts
        .iter()
        .find_map(|script| match script.craft(&view, known) {
            Ok(made) => made.map(|(id, count)| (Item::plain(id), count)),
            Err(error) => {
                warn!("{error}");
                None
            }
        })
}

fn view_of(grid: &Grid) -> GridView {
    let mut view = GridView::empty(grid.width(), grid.height());
    for row in 0..grid.height() {
        for column in 0..grid.width() {
            if let Some(item) = grid.get(column, row) {
                view.put(
                    column,
                    row,
                    item.id,
                    item.tree.map(|tree| tree.state_value()),
                );
            }
        }
    }
    view
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]

    use super::*;
    use crate::blocks::tree_type::TreeType;
    use crate::scripting::tests::fixture;
    use bevy::prelude::*;

    fn script_making_test_item() -> Script {
        Script::load("always", "function craft(grid) return 'test:made', 2 end").expect("loads")
    }

    #[test]
    fn a_script_recipe_fills_in_when_no_built_in_recipe_matches() {
        let mut grid = Grid::workbench();
        grid.put(1, 1, Some(Item::plain("test:something_no_recipe_takes")));
        let made = craft_with_scripts(&grid, &[script_making_test_item()], &["test:made"]);
        assert_eq!(made, Some((Item::plain("test:made"), 2)));
    }

    #[test]
    fn a_script_cannot_replace_a_built_in_recipe() {
        let mut grid = Grid::inventory();
        grid.put(0, 0, Some(Item::log(TreeType::Oak)));
        let built_in = craft(&grid);
        assert!(
            built_in.is_some(),
            "a log makes planks (specification/RECIPES.md)"
        );
        let made = craft_with_scripts(&grid, &[script_making_test_item()], &["test:made"]);
        assert_eq!(made, built_in);
    }

    #[test]
    fn a_failing_script_makes_nothing_and_the_next_script_still_runs() {
        let mut grid = Grid::workbench();
        grid.put(1, 1, Some(Item::plain("test:something_no_recipe_takes")));
        let looping = Script::load("loop", &fixture("loop")).expect("loads");
        let made = craft_with_scripts(&grid, &[looping, script_making_test_item()], &["test:made"]);
        assert_eq!(made, Some((Item::plain("test:made"), 2)));
    }

    #[test]
    fn the_game_keeps_running_after_a_script_that_never_stops() {
        #[derive(Resource, Default)]
        struct Updates(u32);
        fn run_script_and_count(mut updates: ResMut<Updates>) {
            let looping = Script::load("loop", &fixture("loop")).expect("loads");
            let mut grid = Grid::workbench();
            grid.put(0, 0, Some(Item::plain("test:something_no_recipe_takes")));
            assert_eq!(craft_with_scripts(&grid, &[looping], &[]), None);
            updates.0 += 1;
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Updates>()
            .add_systems(Update, run_script_and_count);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Updates>().0, 2);
    }
}

//! The heads-up display.

pub mod air_bar;
pub mod block_highlight;
pub mod character;
mod creature_outline;
pub mod crosshair;
pub mod debug_overlay;
pub mod eating_view;
pub mod hotbar;
pub mod inventory_screen;
pub mod item_list;
pub mod messages;
mod shape_outline;
mod sleep_view;
pub mod slot_focus;
pub mod slots;
pub(crate) mod status_bar;
pub mod tool_breaks;
pub mod tooltip;
mod usernames;
pub mod vitals;

use bevy::prelude::*;

use crate::app_state::{InGameOverlay, PauseState};

/// The root of a part of the display that shows over the world during play. It
/// makes way for the in-game menu and the death screen, whose approved mockups
/// show the bare world. Its
/// `Visibility` stays the part's own.
#[derive(Component, Debug, Clone, Copy, Default)]
#[require(Node)]
pub struct HudPart;

/// Adds the crosshair, the hotbar, the health, hunger and air bars, the view
/// of eating, the pieces of a tool that breaks and the inventory screen. The outline of the pointed block and
/// the debug overlay need the world they show, so the start adds them
/// (`block_highlight::BlockHighlightPlugin`,
/// `debug_overlay::DebugOverlayPlugin`).
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            air_bar::AirBarPlugin,
            crosshair::CrosshairPlugin,
            eating_view::EatingViewPlugin,
            hotbar::HotbarPlugin,
            inventory_screen::InventoryScreenPlugin,
            sleep_view::SleepViewPlugin,
            tool_breaks::ToolBreaksPlugin,
            usernames::UsernamesPlugin,
            vitals::VitalsPlugin,
            HudPartsPlugin,
        ));
    }
}

/// Shows the parts of the display exactly while no screen they make way for
/// is open.
struct HudPartsPlugin;

impl Plugin for HudPartsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(PauseState::Paused),
            show_parts::<HudPart>(Display::None),
        )
        .add_systems(
            OnExit(PauseState::Paused),
            show_parts::<HudPart>(Display::Flex),
        )
        .add_systems(
            OnEnter(InGameOverlay::Death),
            show_parts::<HudPart>(Display::None),
        )
        .add_systems(
            OnExit(InGameOverlay::Death),
            show_parts::<HudPart>(Display::Flex),
        );
    }
}

/// Shows or hides the parts with `P`. Where one screen takes the place of
/// another, the engine leaves the old one before it enters the new one, so the
/// new one decides.
fn show_parts<P: Component>(wanted: Display) -> impl Fn(Query<&mut Node, With<P>>) {
    move |mut parts| {
        for mut node in &mut parts {
            node.display = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::app_state::AppState;

    #[test]
    fn the_display_makes_way_for_the_in_game_menu_and_the_death_screen_only() {
        // No spec says it; the approved mockups of the two screens show the
        // bare world.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins(HudPartsPlugin);
        let part = app.world_mut().spawn(HudPart).id();
        let shown = |app: &mut App| {
            app.update();
            app.world()
                .get::<Node>(part)
                .is_some_and(|node| node.display != Display::None)
        };
        app.insert_resource(NextState::Pending(AppState::InGame));
        assert!(shown(&mut app), "during play");
        app.insert_resource(NextState::Pending(PauseState::Paused));
        assert!(!shown(&mut app), "behind the in-game menu");
        app.insert_resource(NextState::Pending(PauseState::Playing));
        assert!(shown(&mut app), "after Resume");
        app.insert_resource(NextState::Pending(InGameOverlay::Death));
        assert!(!shown(&mut app), "behind the death screen");
        app.insert_resource(NextState::Pending(InGameOverlay::None));
        assert!(shown(&mut app), "back in the world");
        for screen in InGameOverlay::WITH_SLOTS {
            app.insert_resource(NextState::Pending(screen));
            assert!(shown(&mut app), "below {screen:?}");
        }
    }

    #[test]
    fn the_hotbar_stays_away_when_a_screen_with_slots_gives_way_to_death_or_the_menu() {
        // specification/INTERFACE.md, Hotbar and status bars, for the screens
        // with slots; the mockups for the other two, as above.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .add_plugins((HudPartsPlugin, hotbar::HotbarPlugin));
        app.insert_resource(NextState::Pending(AppState::InGame));
        let shown = |app: &mut App| {
            app.update();
            let mut roots = app
                .world_mut()
                .query_filtered::<&Node, With<hotbar::HotbarGroup>>();
            let node = roots.single(app.world());
            node.is_ok_and(|node| node.display != Display::None)
        };
        assert!(shown(&mut app), "during play");
        for screen in InGameOverlay::WITH_SLOTS {
            app.insert_resource(NextState::Pending(screen));
            assert!(!shown(&mut app), "{screen:?}");
            app.insert_resource(NextState::Pending(InGameOverlay::Death));
            assert!(!shown(&mut app), "death on {screen:?}");
            app.insert_resource(NextState::Pending(InGameOverlay::None));
            assert!(shown(&mut app), "back in the world");
            // Escape closes the screen and opens the menu in one step.
            app.insert_resource(NextState::Pending(screen));
            assert!(!shown(&mut app), "{screen:?}");
            app.insert_resource(NextState::Pending(InGameOverlay::None))
                .insert_resource(NextState::Pending(PauseState::Paused));
            assert!(!shown(&mut app), "the menu after {screen:?}");
            app.insert_resource(NextState::Pending(PauseState::Playing));
            assert!(shown(&mut app), "after Resume");
        }
    }
}

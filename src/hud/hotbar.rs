//! The hotbar of the heads-up display: the 9 hotbar slots in a row at the
//! bottom middle of the screen, always on screen during play, with the slot
//! in hand marked (`specification/ITEMS.md`, Inventory and stacking;
//! `game-mechanics/MISC.md`, Stacking and inventory).

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::inventory::{HOTBAR_SLOTS, Slot};

use super::slots::{ItemIcons, SLOT_GAP, SLOT_SIZE, show_slots, slot_view};
use crate::theme::{EDGE_WIDTH, corners, framed};

/// The space between the hotbar and the bottom of the screen, in logical
/// pixels. Placeholder: no spec gives it.
const BOTTOM_MARGIN: f32 = 12.0;
/// The space between the hotbar's panel and its slots.
const PANEL_PADDING: f32 = 4.0;
/// The width of the hotbar's panel: its slots, the gaps between them, the
/// padding and the edge.
pub const HOTBAR_WIDTH: f32 = HOTBAR_SLOTS as f32 * SLOT_SIZE
    + (HOTBAR_SLOTS - 1) as f32 * SLOT_GAP
    + 2.0 * (PANEL_PADDING + EDGE_WIDTH);
/// How far the top of the hotbar's panel is above the bottom of the screen:
/// what the bars that sit just above the hotbar count from.
pub const HOTBAR_TOP: f32 = BOTTOM_MARGIN + SLOT_SIZE + 2.0 * (PANEL_PADDING + EDGE_WIDTH);
/// The panel behind the hotbar's slots, which keeps them readable over any
/// part of the world. Placeholder art.
const PANEL_BACKGROUND: Color = Color::srgba(0.1, 0.1, 0.12, 0.7);

/// The panel behind the slots of the hotbar of the heads-up display.
#[derive(Component, Debug)]
pub struct HotbarPanel;

/// The row of hotbar slots on the heads-up display.
#[derive(Component, Debug)]
pub struct HudHotbar;

/// The hotbar of the heads-up display, and the system that shows what every
/// slot on screen holds, also those of the inventory screen.
pub struct HotbarPlugin;

impl Plugin for HotbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemIcons>()
            .add_systems(OnEnter(AppState::InGame), spawn_hotbar)
            .add_systems(Update, show_slots.run_if(in_state(AppState::InGame)));
    }
}

/// The hotbar row: across the whole width at the bottom, its slots centred.
pub fn hotbar_row() -> impl Bundle {
    Node {
        flex_direction: FlexDirection::Row,
        column_gap: px(SLOT_GAP),
        ..default()
    }
}

/// Spawns the 9 hotbar slots of the heads-up display. They go when the
/// player leaves the world.
fn spawn_hotbar(mut commands: Commands) {
    commands
        .spawn((
            HudHotbar,
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(BOTTOM_MARGIN),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn((
                HotbarPanel,
                Node {
                    padding: UiRect::all(px(PANEL_PADDING)),
                    border: UiRect::all(px(EDGE_WIDTH)),
                    border_radius: corners(),
                    ..default()
                },
                framed(),
                BackgroundColor(PANEL_BACKGROUND),
            ))
            .with_children(|panel| {
                panel.spawn(hotbar_row()).with_children(|row| {
                    for slot in 0..HOTBAR_SLOTS {
                        row.spawn(slot_view(Slot::Hotbar(slot)));
                    }
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::slots::{SlotLabel, SlotView};
    use crate::inventory::Inventory;
    use crate::items::stack::ItemStack;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(HotbarPlugin)
            .insert_resource(Inventory::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    #[test]
    fn the_hotbar_shows_9_slots_during_play() {
        // specification/ITEMS.md: the hotbar is always on screen during play.
        let mut app = app_in_the_world();
        let mut views = app.world_mut().query::<&SlotView>();
        let mut slots: Vec<Slot> = views.iter(app.world()).map(|v| v.0).collect();
        slots.sort_by_key(|slot| match slot {
            Slot::Hotbar(i) | Slot::Grid(i) | Slot::Craft(i) => *i,
            Slot::Output => 0,
        });
        assert_eq!(slots, (0..9).map(Slot::Hotbar).collect::<Vec<_>>());
    }

    #[test]
    fn the_hotbar_sits_at_the_bottom_middle_in_one_panel() {
        let mut app = app_in_the_world();
        let mut bars = app.world_mut().query_filtered::<&Node, With<HudHotbar>>();
        let bar: Vec<Node> = bars.iter(app.world()).cloned().collect();
        assert_eq!(bar.len(), 1, "one hotbar");
        assert_eq!(bar[0].position_type, PositionType::Absolute);
        assert!(bar[0].bottom != Val::Auto, "it is pinned to the bottom");
        assert_eq!(bar[0].justify_content, JustifyContent::Center);
        let mut panels = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<HotbarPanel>>();
        let panel: Vec<f32> = panels.iter(app.world()).map(|c| c.0.alpha()).collect();
        assert_eq!(panel.len(), 1, "one panel behind the slots");
        assert!(
            panel[0] > 0.0 && panel[0] < 1.0,
            "the world shows through it"
        );
    }

    #[test]
    fn the_hotbar_follows_the_inventory() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<Inventory>()
            .add(&ItemStack::new("wanderlands:stick", 7));
        app.update();
        let mut labels = app.world_mut().query_filtered::<&Text, With<SlotLabel>>();
        let texts: Vec<String> = labels
            .iter(app.world())
            .map(|t| t.0.clone())
            .filter(|t| !t.is_empty())
            .collect();
        assert_eq!(texts, vec!["stick 7".to_owned()]);
    }

    #[test]
    fn the_hotbar_goes_when_the_player_leaves_the_world() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        let mut views = app.world_mut().query::<&SlotView>();
        assert_eq!(views.iter(app.world()).count(), 0);
    }
}

//! The hotbar of the heads-up display: the 9 hotbar slots in a row at the
//! bottom middle of the screen, always on screen during play, with the slot
//! in hand marked (`specification/ITEMS.md`, Inventory and stacking;
//! `game-mechanics/MISC.md`, Stacking and inventory). It also serves the
//! screens with slots, which have no hotbar of their own.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use crate::app_state::{AppState, InGameOverlay, slots_open};
use crate::inventory::{HOTBAR_SLOTS, Slot};

use super::HudPart;
use super::slots::{
    ItemIcons, SLOT_GAP, SLOT_SIZE, key_number, light_slots, show_slots, slot_view,
};
use crate::glass::{GLASS_EDGE, Glass, GlassKind};
use crate::theme::{PANEL_CORNER, Paint};

/// The space between the slots of the hotbar and the bottom of the screen
/// (`game-mechanics/INTERFACE.md`, Interface: HUD). The approved mockup
/// (`assets-src/ui-mockups/`) counts it from the slots: the glass around them
/// reaches [`PANEL_PADDING`] further down.
const BELOW_SLOTS: f32 = 28.0;
/// The space between the outside of the hotbar's glass and its slots.
const PANEL_PADDING: f32 = 10.0;
/// The width of the hotbar's glass: its slots, the gaps between them and the
/// padding.
pub const HOTBAR_WIDTH: f32 =
    HOTBAR_SLOTS as f32 * SLOT_SIZE + (HOTBAR_SLOTS - 1) as f32 * SLOT_GAP + 2.0 * PANEL_PADDING;
/// How far the top of the hotbar's glass is above the bottom of the screen:
/// what the bars that sit just above the hotbar count from.
pub const HOTBAR_TOP: f32 = BELOW_SLOTS + SLOT_SIZE + PANEL_PADDING;

/// Above the colour that a screen with slots lays over the world, and below the
/// stack on the pointer.
pub const HOTBAR_LAYER: GlobalZIndex = GlobalZIndex(6);

/// The root of the hotbar and of each row of status bars above it, which stay
/// on screen together.
#[derive(Component, Debug)]
pub struct HotbarGroup;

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
            .add_systems(
                Update,
                (
                    (show_slots, light_slots).run_if(in_state(AppState::InGame)),
                    serve_screens.run_if(state_changed::<InGameOverlay>),
                ),
            );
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
            HudPart,
            HudHotbar,
            HotbarGroup,
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(BELOW_SLOTS - PANEL_PADDING),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn((
                HotbarPanel,
                RelativeCursorPosition::default(),
                Node {
                    padding: UiRect::all(px(PANEL_PADDING - GLASS_EDGE)),
                    border: UiRect::all(px(GLASS_EDGE)),
                    border_radius: BorderRadius::all(px(PANEL_CORNER)),
                    ..default()
                },
                Glass::new(GlassKind::Panel),
            ))
            .with_children(|panel| {
                panel.spawn(hotbar_row()).with_children(|row| {
                    for slot in 0..HOTBAR_SLOTS {
                        row.spawn((
                            slot_view(Slot::Hotbar(slot)),
                            RelativeCursorPosition::default(),
                        ))
                        .with_child(key_number(slot));
                    }
                });
            });
        });
}

/// Lifts the hotbar and the status bars over the colour of a screen with slots
/// while one is open: they serve the screen beside its panel
/// (`specification/INTERFACE.md`, Hotbar and status bars).
fn serve_screens(
    mut commands: Commands,
    overlay: Option<Res<State<InGameOverlay>>>,
    group: Query<Entity, With<HotbarGroup>>,
    children: Query<&Children>,
    mut sheets: Query<&mut Glass>,
) {
    let open = slots_open(overlay);
    let behind = if open {
        Paint::BehindSlots
    } else {
        Paint::Clear
    };
    for root in &group {
        if open {
            commands.entity(root).insert(HOTBAR_LAYER);
        } else {
            commands.entity(root).remove::<GlobalZIndex>();
        }
        for part in children.iter_descendants(root) {
            if let Ok(mut glass) = sheets.get_mut(part) {
                glass.behind = behind;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::slots::{KeyNumber, SlotLabel, SlotView};
    use crate::inventory::Inventory;
    use crate::items::stack::ItemStack;
    use bevy::state::app::StatesPlugin;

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
    fn the_hotbar_follows_the_inventory() {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<Inventory>()
            .add(&ItemStack::new("wanderlands:item:stick", 7));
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

    #[test]
    fn each_slot_shows_the_number_of_the_key_that_chooses_it() {
        // specification/INTERFACE.md, Hotbar and status bars;
        // specification/CONTROLS.md: the keys 1 to 9 each choose one slot.
        let mut app = app_in_the_world();
        let mut keys = app
            .world_mut()
            .query_filtered::<(&Text, &ChildOf), With<KeyNumber>>();
        let mut shown: Vec<(String, Option<Slot>)> = keys
            .iter(app.world())
            .map(|(text, slot)| {
                let view = app.world().get::<SlotView>(slot.parent());
                (text.0.clone(), view.map(|view| view.0))
            })
            .collect();
        shown.sort_by(|one, other| one.0.cmp(&other.0));
        let wanted: Vec<_> = (0..9)
            .map(|slot| ((slot + 1).to_string(), Some(Slot::Hotbar(slot))))
            .collect();
        assert_eq!(shown, wanted);
    }
}

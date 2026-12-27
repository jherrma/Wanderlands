//! What the player sees when a tool or sword in hand wears out and breaks
//! (`specification/TOOLS-AND-WEAPONS.md`, Wear): pieces of it fly up from its
//! hotbar slot, which is empty now, and fall. They fly as the crumbs of a bite
//! do ([`super::eating_view`]).
//!
//! The look of it, and how many pieces there are, is our own: no spec gives it.

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::inventory::HOTBAR_SLOTS;
use crate::player::local::LocalPlayer;
use crate::player::wear::ToolBroke;

use super::HudPart;
use super::eating_view::{CrumbLuck, flying_crumb};
use super::hotbar::{HOTBAR_TOP, HOTBAR_WIDTH};
use super::slots::{ItemIcons, SLOT_GAP, SLOT_SIZE};

/// How many pieces a tool breaks into. Placeholder: no spec gives it.
const PIECES: usize = 16;

/// The strip over the hotbar in which the pieces fly.
#[derive(Component, Debug)]
pub struct PiecesStage;

/// The pieces of a tool that breaks, on the heads-up display. The view of
/// eating moves them on and removes them.
pub struct ToolBreaksPlugin;

impl Plugin for ToolBreaksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemIcons>()
            .init_resource::<CrumbLuck>()
            .add_message::<ToolBroke>()
            .add_systems(OnEnter(AppState::InGame), spawn_stage)
            .add_systems(Update, spawn_pieces.run_if(in_state(AppState::InGame)));
    }
}

fn spawn_stage(mut commands: Commands) {
    commands
        .spawn((
            HudPart,
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(0),
                width: percent(100),
                height: px(HOTBAR_TOP),
                justify_content: JustifyContent::Center,
                ..default()
            },
            // Over the glass of the hotbar.
            ZIndex(1),
        ))
        .with_child((
            PiecesStage,
            Node {
                width: px(HOTBAR_WIDTH),
                height: percent(100),
                ..default()
            },
        ));
}

/// The middle of the top side of the hotbar slot `slot` in the stage.
fn above_slot(slot: usize) -> Vec2 {
    let from_middle = slot as f32 - (HOTBAR_SLOTS - 1) as f32 / 2.0;
    Vec2::new(
        HOTBAR_WIDTH / 2.0 + from_middle * (SLOT_SIZE + SLOT_GAP),
        0.0,
    )
}

/// Sends the pieces of each tool that broke in the hand of the player at this
/// computer flying from its slot, in the
/// colours of its picture.
fn spawn_pieces(
    mut broke: MessageReader<ToolBroke>,
    own: Query<(), With<LocalPlayer>>,
    icons: Res<ItemIcons>,
    mut luck: ResMut<CrumbLuck>,
    stage: Query<Entity, With<PiecesStage>>,
    mut commands: Commands,
) {
    let Ok(stage) = stage.single() else {
        return;
    };
    for ToolBroke { player, item, slot } in broke.read() {
        if !own.contains(*player) {
            continue;
        }
        for _ in 0..PIECES {
            commands.entity(stage).with_child(flying_crumb(
                &mut luck,
                icons.colors(item),
                above_slot(*slot),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::hud::eating_view::Crumb;
    use crate::items::stack::ItemStack;

    #[test]
    fn a_tool_that_breaks_is_seen_to_fall_to_pieces() {
        // specification/TOOLS-AND-WEAPONS.md, Wear: the player sees it break.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(ToolBreaksPlugin);
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        let mut pieces = app.world_mut().query::<&Crumb>();
        assert_eq!(pieces.iter(app.world()).count(), 0, "nothing broke yet");
        let player = app.world_mut().spawn(LocalPlayer).id();
        app.world_mut().write_message(ToolBroke {
            player,
            item: ItemStack::new("wanderlands:item:wood_axe", 1),
            slot: 0,
        });
        app.update();
        assert!(pieces.iter(app.world()).count() > 0);
    }
}

//! Which screen each player has open. A screen belongs to the player who opened
//! it: it keeps their own input from acting, and the world and the other players
//! go on (`specification/MULTIPLAYER.md`, Playing together).
//!
//! The screen of the player at this computer is the state [`InGameOverlay`],
//! which what is drawn follows, and their in-game menu is [`PauseState`]. The
//! rules ask [`OpenScreen`] of each player instead, which follows those two, and
//! open and close screens through [`Screens`].

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::local::LocalPlayer;
use crate::app_state::{AppState, InGameOverlay, PauseState};

/// The screen a player has open in this frame.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenScreen {
    screen: InGameOverlay,
    in_menu: bool,
    /// The screen of the next frame, for a player at another computer.
    next: Option<InGameOverlay>,
}

impl OpenScreen {
    /// The screen that is open over the world.
    pub fn screen(&self) -> InGameOverlay {
        self.screen
    }

    /// Whether the in-game menu is open.
    pub fn in_menu(&self) -> bool {
        self.in_menu
    }

    /// The screen that is open once it has turned as asked.
    pub(crate) fn coming(&self) -> InGameOverlay {
        self.next.unwrap_or(self.screen)
    }

    /// The screen with slots that is open and stays so in the next frame. Until another one
    /// has turned, the slots are still those of the one before.
    pub(crate) fn with_slots(&self) -> Option<InGameOverlay> {
        let stays = !self.in_menu && self.coming() == self.screen;
        let screen = stays.then_some(self.screen);
        screen.filter(|screen| InGameOverlay::WITH_SLOTS.contains(screen))
    }

    /// Whether [`OpenScreen::acts`] is true once the screen has turned as asked.
    pub(crate) fn will_act(&self) -> bool {
        !self.in_menu && self.coming() == InGameOverlay::None
    }

    /// Whether what the player does acts in the world: neither a screen nor the
    /// in-game menu is open.
    pub fn acts(&self) -> bool {
        !self.in_menu && self.screen == InGameOverlay::None
    }
}

/// The open screen of `player` turned from one to another at the start of this
/// frame.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenTurned {
    pub player: Entity,
    pub from: InGameOverlay,
    pub to: InGameOverlay,
}

/// Opens and closes the screens of the players.
#[derive(SystemParam)]
pub struct Screens<'w, 's> {
    players: Query<'w, 's, (&'static mut OpenScreen, Has<LocalPlayer>)>,
    own: Option<ResMut<'w, NextState<InGameOverlay>>>,
}

impl Screens<'_, '_> {
    /// The screen `player` has open in this frame.
    pub fn screen(&self, player: Entity) -> InGameOverlay {
        let open = self.players.get(player);
        open.map_or(InGameOverlay::None, |(open, _)| open.screen)
    }

    /// Whether what `player` does acts in the world, also once their screen has turned
    /// as asked.
    pub(crate) fn acts(&self, player: Entity) -> bool {
        (self.players.get(player)).is_ok_and(|(open, _)| open.will_act())
    }

    /// Opens `screen` for `player` in the next frame, in place of the one that is
    /// open; [`InGameOverlay::None`] closes it.
    pub fn open(&mut self, player: Entity, screen: InGameOverlay) {
        let Ok((mut open, own)) = self.players.get_mut(player) else {
            return;
        };
        if !own {
            open.next = Some(screen);
        } else if let Some(next) = &mut self.own {
            next.set(screen);
        }
    }
}

/// The screens turn, before anything of the frame asks for them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScreensTurn;

/// Keeps [`OpenScreen`] of each player; [`add_screens`] adds it.
struct ScreensPlugin;

impl Plugin for ScreensPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ScreenTurned>().add_systems(
            RunFixedMainLoop,
            turn_screens
                .in_set(ScreensTurn)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// Adds the open screens of the players to `app`, once however often it is asked.
pub(crate) fn add_screens(app: &mut App) {
    if !app.is_plugin_added::<ScreensPlugin>() {
        app.add_plugins(ScreensPlugin);
    }
}

fn turn_screens(
    own: Option<Res<State<InGameOverlay>>>,
    menu: Option<Res<State<PauseState>>>,
    mut players: Query<(Entity, &mut OpenScreen, Has<LocalPlayer>)>,
    mut turned: MessageWriter<ScreenTurned>,
) {
    for (player, mut open, is_own) in &mut players {
        let from = open.screen;
        let now = if is_own {
            OpenScreen {
                screen: own.as_ref().map_or(InGameOverlay::None, |own| *own.get()),
                in_menu: (menu.as_ref()).is_some_and(|menu| *menu.get() == PauseState::Paused),
                next: None,
            }
        } else {
            OpenScreen {
                screen: open.next.unwrap_or(from),
                next: None,
                ..*open
            }
        };
        open.set_if_neq(now);
        if now.screen != from {
            turned.write(ScreenTurned {
                player,
                from,
                to: now.screen,
            });
        }
    }
}

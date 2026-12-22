//! The crosshair: four short white arms around a free centre at the middle of
//! the screen while the player is in the world
//! (`specification/INTERFACE.md`, Crosshair and block highlight;
//! `game-mechanics/INTERFACE.md`, Interface: HUD). Menus do not show it.

use bevy::prelude::*;
use bevy::ui::BoxShadow;

use super::HudPart;
use crate::app_state::AppState;

/// The length and the thickness of an arm.
const ARM_LENGTH: f32 = 7.0;
const ARM_THICKNESS: f32 = 2.0;
/// The free centre on each side: from the square the arms would cross in to
/// the near end of an arm.
const FREE_CENTRE: f32 = 3.0;
/// The edge of the square the four arms fill.
const CROSSHAIR_SIZE: f32 = 2.0 * (ARM_LENGTH + FREE_CENTRE) + ARM_THICKNESS;
/// The white of an arm, and its halo: its colour and how soft it is.
/// Placeholders, as the approved mockups draw them (`assets-src/ui-mockups/`):
/// the game spec gives no numbers.
const ARM_COLOUR: Color = Color::srgba(1.0, 1.0, 1.0, 0.95);
const HALO_COLOUR: Color = Color::srgba(0.0, 0.0, 0.0, 0.85);
const HALO_SOFT: f32 = 3.0;

/// One arm of the crosshair, named by where it points from the centre.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrosshairArm {
    Up,
    Down,
    Left,
    Right,
}

impl CrosshairArm {
    const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];

    /// The top left corner of the arm in the crosshair's square, and its size.
    fn place(self) -> (Vec2, Vec2) {
        let across = ARM_LENGTH + FREE_CENTRE;
        let far = across + ARM_THICKNESS + FREE_CENTRE;
        let upright = Vec2::new(ARM_THICKNESS, ARM_LENGTH);
        match self {
            Self::Up => (Vec2::new(across, 0.0), upright),
            Self::Down => (Vec2::new(across, far), upright),
            Self::Left => (Vec2::new(0.0, across), upright.yx()),
            Self::Right => (Vec2::new(far, across), upright.yx()),
        }
    }
}

pub struct CrosshairPlugin;

impl Plugin for CrosshairPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_crosshair);
    }
}

/// Spawns the crosshair. Its square starts at the middle of the screen and is
/// pulled back by half its own size, so it is centred whatever the window
/// size, the display scaling and the interface scale: no offset is in logical
/// pixels of the window.
fn spawn_crosshair(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            HudPart,
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: percent(50),
                width: px(CROSSHAIR_SIZE),
                height: px(CROSSHAIR_SIZE),
                margin: UiRect {
                    left: px(-CROSSHAIR_SIZE / 2.0),
                    top: px(-CROSSHAIR_SIZE / 2.0),
                    ..default()
                },
                ..default()
            },
        ))
        .with_children(|crosshair| {
            for arm in CrosshairArm::ALL {
                let (corner, size) = arm.place();
                crosshair.spawn((
                    arm,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(corner.x),
                        top: px(corner.y),
                        width: px(size.x),
                        height: px(size.y),
                        border_radius: BorderRadius::all(px(ARM_THICKNESS / 2.0)),
                        ..default()
                    },
                    BackgroundColor(ARM_COLOUR),
                    // The engine takes the spread of the soft edge, half its
                    // width.
                    BoxShadow::new(HALO_COLOUR, px(0), px(0), px(0), px(HALO_SOFT / 2.0)),
                ));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::text::font::InterfaceFontPlugin;
    use bevy::{
        input::InputPlugin,
        picking::DefaultPickingPlugins,
        render::{camera::CameraPlugin, texture::ManualTextureViews},
        state::app::StatesPlugin,
        text::TextPlugin,
        ui::UiPlugin,
        window::{PrimaryWindow, WindowResolution},
    };

    /// An app that lays out the world's UI with the engine's own layout, in a
    /// primary window of this physical size and display scaling. No renderer
    /// and no GPU: only the plugins that place the UI.
    fn laid_out_app(physical: UVec2, scale_factor: f32) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: None,
                ..default()
            },
            ImagePlugin::default(),
            CameraPlugin,
            TransformPlugin,
            InputPlugin,
            DefaultPickingPlugins,
            TextPlugin,
            UiPlugin,
        ))
        .init_resource::<AssetLookup>()
        .init_asset::<bevy::image::TextureAtlasLayout>()
        .init_resource::<ManualTextureViews>()
        .init_state::<AppState>()
        .add_plugins((InterfaceFontPlugin, CrosshairPlugin));
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(physical.x, physical.y)
                    .with_scale_factor_override(scale_factor),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(Camera2d);
        app.update();
        enter_world(&mut app);
        app
    }

    #[test]
    fn the_crosshair_is_centred_at_every_window_size_and_display_scaling() {
        // specification/CONTROLS.md: the crosshair is at the centre of the
        // screen, which is the centre of the window's physical size.
        // The last two windows are smaller than the crosshair at every
        // scaling, so it is centred even when it does not fit.
        // Each arm must also have been laid out at the display scaling:
        // game-mechanics/INTERFACE.md (Interface: units) says one interface
        // unit is one logical pixel, and Interface: HUD gives an arm 7 by 2
        // around a free centre of 3 on each side, so opposite arms are 8 apart
        // (the free centre on both sides and the 2 the crossing arm is thick).
        // A centred crosshair is centred at any scaling, so only this proves
        // the scaling arrived.
        let windows = [
            UVec2::new(1920, 1080),
            UVec2::new(1281, 721),
            UVec2::new(3841, 641),
            UVec2::new(7, 5),
            UVec2::new(1, 1),
        ];
        for scale_factor in [1.0_f32, 1.25, 1.49, 1.5, 1.75, 1.9, 2.0, 2.5, 3.0] {
            for physical in windows {
                let at = format!("in a {physical} window at scale factor {scale_factor}");
                let mut app = laid_out_app(physical, scale_factor);
                let mut arms = app
                    .world_mut()
                    .query::<(&CrosshairArm, &ComputedNode, &UiGlobalTransform)>();
                let arms: Vec<_> = arms.iter(app.world()).collect();
                assert_eq!(arms.len(), 4, "four arms");
                let from_centre = |wanted: CrosshairArm| {
                    arms.iter()
                        .find(|(arm, ..)| **arm == wanted)
                        .map(|(_, node, place)| {
                            (place.translation - physical.as_vec2() / 2.0, node.size)
                        })
                        .unwrap_or((Vec2::MAX, Vec2::ZERO))
                };
                for (arm, back, along) in [
                    (CrosshairArm::Up, CrosshairArm::Down, Vec2::Y),
                    (CrosshairArm::Left, CrosshairArm::Right, Vec2::X),
                ] {
                    let (near, size) = from_centre(arm);
                    let (far, far_size) = from_centre(back);
                    let expected = (Vec2::splat(2.0) + 5.0 * along) * scale_factor;
                    assert!(
                        size.abs_diff_eq(expected, 1.0) && far_size.abs_diff_eq(expected, 1.0),
                        "{arm:?} and {back:?} are {size} and {far_size}, expected {expected}, {at}"
                    );
                    assert!(
                        ((near + far) / 2.0).abs_diff_eq(Vec2::ZERO, 1.0),
                        "{arm:?} at {near} and {back:?} at {far} do not lie around the centre {at}"
                    );
                    let apart = (far - near).dot(along) - (size + far_size).dot(along) / 2.0;
                    assert!(
                        (apart - 8.0 * scale_factor).abs() <= 1.5,
                        "{arm:?} and {back:?} are {apart} apart {at}"
                    );
                }
            }
        }
    }

    fn crosshair_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(CrosshairPlugin);
        app.update();
        app
    }

    fn enter_world(app: &mut App) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
    }

    #[test]
    fn the_world_shows_the_crosshair() {
        let mut app = crosshair_app();
        enter_world(&mut app);
        let mut arms = app.world_mut().query::<&CrosshairArm>();
        assert_eq!(arms.iter(app.world()).count(), 4, "four arms");
    }
}

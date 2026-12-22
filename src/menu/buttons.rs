//! The buttons every menu shares and their states
//! (`specification/INTERFACE.md`, Controls and their states). A screen says
//! what a button is with its [`ButtonKind`] and what happens to it with its
//! [`ControlState`]; [`paint_buttons`] gives it the look of both.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

use crate::glass::GLASS_EDGE;
use crate::text::font::painted_text;
use crate::theme::{
    BUTTON_CORNER, BUTTON_HEIGHT, BUTTON_WIDTH, COLUMN_BUTTON_HEIGHT, Edge, Fill, Glow, Ink, Paint,
    Ring, TextStyle, focus_ring,
};

/// How far a pressed button moves down (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const PRESSED_DOWN: f32 = 1.0;

/// The sizes of the buttons at the foot of a panel, of those of a dialog, of
/// that of the death screen and of those inside a row, as the approved mockups draw them
/// (`assets-src/ui-mockups/`).
const FOOT_BUTTON_WIDTH: f32 = 140.0;
const PRIMARY_FOOT_BUTTON_WIDTH: f32 = 180.0;
const DIALOG_BUTTON_WIDTH: f32 = 180.0;
const DEATH_BUTTON_WIDTH: f32 = 280.0;
const ROW_BUTTON_HEIGHT: f32 = 36.0;
/// The width of the buttons of the in-game menu (`game-mechanics/INTERFACE.md`,
/// Interface: screens).
const PAUSE_BUTTON_WIDTH: f32 = 372.0;

/// What a button is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonKind {
    /// Glass, and green all over while it is selected.
    #[default]
    Plain,
    /// The same with a label in danger text while it is not selected.
    DangerText,
    /// The final step of deleting a world: always filled, in the danger
    /// colour.
    Danger,
    /// A row of a list, such as a saved world: an inner card with a ring
    /// while it is the selected or the current one.
    Row,
}

/// What happens to a button at the moment.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[require(
    ButtonKind,
    Fill(Paint::Button),
    Edge(Paint::ButtonEdge),
    Ring(Paint::Clear),
    Glow(Paint::Clear),
    UiTransform
)]
pub struct ControlState {
    /// A confirm key would press it.
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    /// It is the row of the choice that holds now.
    pub current: bool,
}

/// The label of a button, whose colour follows the button.
#[derive(Component, Debug, Clone, Copy)]
pub struct ButtonLabel;

/// The colours of a button.
struct ButtonLook {
    fill: Paint,
    edge: Paint,
    label: Paint,
    ring: Paint,
    glow: Paint,
}

impl ButtonKind {
    fn look(self, state: ControlState) -> ButtonLook {
        let glass = if state.pressed {
            Paint::ButtonPressed
        } else if state.hovered {
            Paint::ButtonHover
        } else {
            Paint::Button
        };
        let accent = if state.pressed {
            Paint::AccentPressed
        } else if state.hovered {
            Paint::AccentHover
        } else {
            Paint::Accent
        };
        let ring = if state.focused {
            Paint::Focus
        } else {
            Paint::Clear
        };
        let filled = |fill: Paint, glow: Paint| ButtonLook {
            fill,
            edge: fill,
            label: Paint::OnAccent,
            ring,
            glow: if state.pressed { Paint::Clear } else { glow },
        };
        match self {
            // The spec gives no hovered and no pressed danger colour (issue
            // #899): it shows them by its ring, its glow and its place.
            ButtonKind::Danger => filled(Paint::Danger, Paint::Danger),
            ButtonKind::Row => {
                let marked = state.focused || state.current;
                ButtonLook {
                    fill: match glass {
                        Paint::Button if marked => Paint::ButtonHover,
                        Paint::Button => Paint::Card,
                        glass => glass,
                    },
                    edge: if marked {
                        Paint::Focus
                    } else {
                        Paint::SlotEdge
                    },
                    label: Paint::Text,
                    ring: Paint::Clear,
                    glow: Paint::Clear,
                }
            }
            ButtonKind::Plain | ButtonKind::DangerText if state.focused => {
                filled(accent, Paint::Accent)
            }
            ButtonKind::Plain | ButtonKind::DangerText => ButtonLook {
                fill: glass,
                edge: Paint::ButtonEdge,
                label: if self == ButtonKind::DangerText {
                    Paint::Danger
                } else {
                    Paint::Text
                },
                ring,
                glow: Paint::Clear,
            },
        }
    }
}

/// A menu button that does `action` when activated. Every menu uses the
/// same buttons.
pub(super) fn menu_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// A button of the main menu's column, a little higher than the others.
pub(super) fn column_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        BUTTON_WIDTH,
        COLUMN_BUTTON_HEIGHT,
    )
}

/// A button at the foot of a panel, such as **Back**.
pub(super) fn foot_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        FOOT_BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// The primary button at the foot of a panel, such as **Start**.
pub(super) fn primary_foot_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        PRIMARY_FOOT_BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// One of the two buttons of a dialog.
pub(super) fn dialog_button<A: Component>(
    action: A,
    label: &str,
    kind: ButtonKind,
) -> impl Bundle + use<A> {
    sized_button(action, label, kind, DIALOG_BUTTON_WIDTH, BUTTON_HEIGHT)
}

/// A button of the in-game menu.
pub(super) fn pause_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        PAUSE_BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// The button of the death screen.
pub(super) fn death_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(
        action,
        label,
        ButtonKind::Plain,
        DEATH_BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// A smaller button, `width` wide, that sits inside a row, such as **Rename**
/// of a saved world.
pub(super) fn row_button<A: Component>(
    action: A,
    label: &str,
    kind: ButtonKind,
    width: f32,
) -> impl Bundle + use<A> {
    sized_button(action, label, kind, width, ROW_BUTTON_HEIGHT)
}

fn sized_button<A: Component>(
    action: A,
    label: &str,
    kind: ButtonKind,
    width: f32,
    height: f32,
) -> impl Bundle + use<A> {
    (
        action,
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: px(height),
            flex_shrink: 0.0,
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        kind,
        ControlState::default(),
        focus_ring(Paint::Clear),
        children![(
            ButtonLabel,
            Text::new(label),
            painted_text(TextStyle::Button, Paint::Text)
        )],
    )
}

/// The parts of a button that follow its state.
type ButtonParts = (
    &'static ButtonKind,
    &'static ControlState,
    &'static mut Fill,
    &'static mut Edge,
    &'static mut Ring,
    &'static mut Glow,
    &'static mut UiTransform,
    Option<&'static Children>,
);

/// Gives every button whose state changed the look of its new state.
pub(super) fn paint_buttons(
    mut buttons: Query<ButtonParts, Changed<ControlState>>,
    mut labels: Query<&mut Ink, With<ButtonLabel>>,
) {
    for (kind, state, mut fill, mut edge, mut ring, mut glow, mut place, children) in &mut buttons {
        let look = kind.look(*state);
        fill.set_if_neq(Fill(look.fill));
        edge.set_if_neq(Edge(look.edge));
        ring.set_if_neq(Ring(look.ring));
        glow.set_if_neq(Glow(look.glow));
        let down = if state.pressed && *kind != ButtonKind::Row {
            PRESSED_DOWN
        } else {
            0.0
        };
        place.set_if_neq(UiTransform::from_translation(Val2::px(0.0, down)));
        for child in children.into_iter().flatten() {
            if let Ok(mut ink) = labels.get_mut(*child) {
                ink.set_if_neq(Ink::new(look.label));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ui::{BoxShadow, InteractionDisabled};

    use super::*;
    use crate::menu::ControlsPlugin;
    use crate::settings::{ColourScheme, Settings};
    use crate::theme::ThemePlugin;

    #[derive(Component)]
    struct Nothing;

    /// What is seen of a button: its fill, its label, its ring, its glow and
    /// its place.
    type Seen = (Color, Vec<Color>, Color, BoxShadow, UiTransform);

    /// What is seen of a button of `kind` in `state`.
    fn seen(
        scheme: ColourScheme,
        kind: ButtonKind,
        state: ControlState,
        disabled: bool,
    ) -> Option<Seen> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ThemePlugin, ControlsPlugin));
        app.world_mut().resource_mut::<Settings>().colour_scheme = scheme;
        let button = app
            .world_mut()
            .spawn(row_button(Nothing, "Play", kind, 84.0))
            .id();
        app.world_mut().entity_mut(button).insert(state);
        if disabled {
            app.world_mut()
                .entity_mut(button)
                .insert(InteractionDisabled);
        }
        app.update();
        let labels = app
            .world_mut()
            .query::<&TextColor>()
            .iter(app.world())
            .map(|colour| colour.0)
            .collect();
        let button = app.world().entity(button);
        Some((
            button.get::<BackgroundColor>()?.0,
            labels,
            button.get::<Outline>()?.color,
            button.get::<BoxShadow>()?.clone(),
            *button.get::<UiTransform>()?,
        ))
    }

    #[test]
    fn the_states_of_a_button_can_be_told_apart() {
        // specification/INTERFACE.md, Controls and their states: every
        // control has the states normal, hover, pressed, focused and
        // disabled.
        let normal = ControlState::default();
        let states = [
            ("normal", normal, false),
            (
                "hover",
                ControlState {
                    hovered: true,
                    ..normal
                },
                false,
            ),
            (
                "pressed",
                ControlState {
                    pressed: true,
                    ..normal
                },
                false,
            ),
            (
                "focused",
                ControlState {
                    focused: true,
                    ..normal
                },
                false,
            ),
            (
                "focused hover",
                ControlState {
                    focused: true,
                    hovered: true,
                    ..normal
                },
                false,
            ),
            (
                "focused pressed",
                ControlState {
                    focused: true,
                    hovered: true,
                    pressed: true,
                    ..normal
                },
                false,
            ),
            ("disabled", normal, true),
        ];
        for scheme in ColourScheme::ALL {
            let looks = states.map(|(name, state, disabled)| {
                (name, seen(scheme, ButtonKind::Plain, state, disabled))
            });
            for (at, (name, look)) in looks.iter().enumerate() {
                assert!(look.is_some(), "a {name} button is drawn");
                for (other, other_look) in &looks[at + 1..] {
                    assert_ne!(look, other_look, "{name} and {other} in {scheme:?}");
                }
            }
        }
    }

    #[test]
    fn only_the_danger_button_is_filled_while_it_is_not_selected() {
        // specification/INTERFACE.md, Controls and their states: the danger
        // button is filled in the danger colour, also while not selected;
        // every other button that is not selected is glass.
        for scheme in ColourScheme::ALL {
            let fill = |kind| seen(scheme, kind, ControlState::default(), false).map(|seen| seen.0);
            assert_eq!(fill(ButtonKind::Danger), Some(Paint::Danger.colour(scheme)));
            for kind in [ButtonKind::Plain, ButtonKind::DangerText] {
                assert!(
                    fill(kind).is_some_and(|fill| fill.alpha() < 1.0),
                    "{kind:?} is see-through in {scheme:?}"
                );
            }
        }
    }
}

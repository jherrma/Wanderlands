//! The buttons every menu shares and their states
//! (`specification/INTERFACE.md`, Controls and their states). A screen says
//! what a button is with its [`ButtonKind`] and what happens to it with its
//! [`ControlState`]; [`paint_buttons`] gives it the look of both.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

use crate::glass::GLASS_EDGE;
use crate::text::font::painted_text;
use crate::theme::{
    BUTTON_CORNER, BUTTON_HEIGHT, BUTTON_WIDTH, COLUMN_BUTTON_HEIGHT, Edge, Fill, Glow, Ink, Paint,
    Ring, TextStyle, Tint, focus_ring,
};

/// How far a pressed button moves down (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const PRESSED_DOWN: f32 = 1.0;

/// The sizes of the buttons at the foot of a panel, of those of a dialog and of
/// that of the death screen, as the approved mockups draw them (`assets-src/ui-mockups/`).
const FOOT_BUTTON_WIDTH: f32 = 140.0;
const PRIMARY_FOOT_BUTTON_WIDTH: f32 = 180.0;
const DIALOG_BUTTON_WIDTH: f32 = 180.0;
const DEATH_BUTTON_WIDTH: f32 = 280.0;
/// The size of a round button of a row and of its picture
/// (`game-mechanics/INTERFACE.md`, Interface: shapes).
const ROUND_BUTTON: f32 = 36.0;
const ROUND_BUTTON_PICTURE: f32 = 16.0;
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
    /// A binding that waits for a new key or button: a field with an accent edge.
    Waiting,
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

/// The label of a button, or the white picture in place of one, whose colour
/// follows the button.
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
            ButtonKind::Waiting => ButtonLook {
                fill: Paint::Slot,
                edge: Paint::Focus,
                label: Paint::Text,
                ring,
                glow: Paint::Clear,
            },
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

/// A round button that sits inside a row and shows a white `picture`, painted
/// as a label is, in place of a word.
pub(super) fn round_button<A: Component>(
    action: A,
    picture: Handle<Image>,
    kind: ButtonKind,
) -> impl Bundle + use<A> {
    let place = Node {
        width: px(ROUND_BUTTON_PICTURE),
        height: px(ROUND_BUTTON_PICTURE),
        ..default()
    };
    let face = (ImageNode::new(picture), Tint(Paint::Text), place);
    let size = Vec2::splat(ROUND_BUTTON);
    button(action, face, kind, size, ROUND_BUTTON / 2.0)
}

fn sized_button<A: Component>(
    action: A,
    label: &str,
    kind: ButtonKind,
    width: f32,
    height: f32,
) -> impl Bundle + use<A> {
    let face = (
        Text::new(label),
        painted_text(TextStyle::Button, Paint::Text),
    );
    button(action, face, kind, Vec2::new(width, height), BUTTON_CORNER)
}

/// A button of `size` with corners of radius `corner`; `face` is its label or
/// its picture.
fn button<A: Component, F: Bundle>(
    action: A,
    face: F,
    kind: ButtonKind,
    size: Vec2,
    corner: f32,
) -> impl Bundle + use<A, F> {
    (
        action,
        Button,
        Hovered::default(),
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(corner)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        kind,
        ControlState::default(),
        focus_ring(Paint::Clear),
        children![(ButtonLabel, face)],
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

/// The buttons whose state or kind changed since the last run.
type LookChanged = Or<(Changed<ControlState>, Changed<ButtonKind>)>;

/// Gives every button whose state or kind changed the look of it.
pub(super) fn paint_buttons(
    mut buttons: Query<ButtonParts, LookChanged>,
    mut labels: Query<(Option<&mut Ink>, Option<&mut Tint>), With<ButtonLabel>>,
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
            let Ok((ink, tint)) = labels.get_mut(*child) else {
                continue;
            };
            if let Some(mut ink) = ink {
                ink.set_if_neq(Ink::new(look.label));
            }
            if let Some(mut tint) = tint {
                tint.set_if_neq(Tint(look.label));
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
            .spawn(dialog_button(Nothing, "Play", kind))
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
    fn the_picture_of_a_round_button_is_painted_as_a_label_is() {
        // specification/INTERFACE.md, World list: the trash can is in the
        // danger colour. Controls and their states: a selected button has a
        // white label on the accent.
        let focused = ControlState {
            focused: true,
            ..default()
        };
        for scheme in ColourScheme::ALL {
            for (kind, state, wanted) in [
                (ButtonKind::Plain, ControlState::default(), Paint::Text),
                (
                    ButtonKind::DangerText,
                    ControlState::default(),
                    Paint::Danger,
                ),
                (ButtonKind::DangerText, focused, Paint::OnAccent),
            ] {
                let mut app = App::new();
                app.add_plugins((MinimalPlugins, ThemePlugin, ControlsPlugin));
                app.world_mut().resource_mut::<Settings>().colour_scheme = scheme;
                let button = round_button(Nothing, Handle::default(), kind);
                app.world_mut().spawn(button).insert(state);
                app.update();
                let mut pictures = app.world_mut().query::<&ImageNode>();
                let colours: Vec<Color> = pictures.iter(app.world()).map(|p| p.color).collect();
                assert_eq!(
                    colours,
                    [wanted.colour(scheme)],
                    "{kind:?} {state:?} in {scheme:?}"
                );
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

//! The buttons every menu shares: one height, one edge and one set of
//! colours for idle, hovered, selected and pressed (`crate::theme`; the
//! design is `assets-src/ui/interface.figcraft`).

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

use crate::text::font::interface_text;
use crate::theme::{
    BUTTON_HEIGHT, BUTTON_WIDTH, EDGE_WIDTH, ROW_BUTTON_WIDTH, SURFACE, button_edge, button_fill,
    corners, framed,
};

/// A button or a row drawn in the shared look: its edge follows its fill.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuButton;

/// A [`MenuButton`] whose fill changed.
type RepaintedButton = (With<MenuButton>, Changed<BackgroundColor>);

/// Keeps the edge of every [`MenuButton`] in step with its fill.
pub struct MenuButtonsPlugin;

impl Plugin for MenuButtonsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, show_button_edges);
    }
}

/// A menu button that does `action` when activated. Every menu uses the
/// same buttons.
pub(super) fn menu_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(action, label, BUTTON_WIDTH)
}

/// A narrower button that sits inside a row, such as **Edit** and
/// **Delete** of a saved world.
pub(super) fn row_button<A: Component>(action: A, label: &str) -> impl Bundle + use<A> {
    sized_button(action, label, ROW_BUTTON_WIDTH)
}

fn sized_button<A: Component>(action: A, label: &str, width: f32) -> impl Bundle + use<A> {
    (
        action,
        MenuButton,
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: px(BUTTON_HEIGHT),
            flex_shrink: 0.0,
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: corners(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        framed(),
        BackgroundColor(SURFACE),
        children![(Text::new(label), interface_text(2.0))],
    )
}

/// The colour of a menu button that can be pressed.
pub(super) fn button_colour(selected: bool, hovered: bool, pressed: bool) -> Color {
    button_fill(selected, hovered, pressed)
}

/// The edge of a button follows its fill, so the selected, the hovered and
/// the pressed button each differ in their edge too.
fn show_button_edges(mut buttons: Query<(&BackgroundColor, &mut BorderColor), RepaintedButton>) {
    for (fill, mut edge) in &mut buttons {
        edge.set_if_neq(BorderColor::all(button_edge(fill.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ACCENT, ACCENT_EDGE};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[derive(Component)]
    struct Probe;

    #[test]
    fn menu_buttons_and_row_buttons_have_the_same_height() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.world_mut().spawn(menu_button(Probe, "Wide"));
        app.world_mut().spawn(row_button(Probe, "Narrow"));
        let mut nodes = app.world_mut().query_filtered::<&Node, With<MenuButton>>();
        let heights: Vec<Val> = nodes.iter(app.world()).map(|node| node.height).collect();
        assert_eq!(heights, vec![px(BUTTON_HEIGHT), px(BUTTON_HEIGHT)]);
    }

    #[test]
    fn the_edge_of_a_button_follows_its_fill() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, MenuButtonsPlugin));
        let button = app.world_mut().spawn(menu_button(Probe, "Button")).id();
        app.update();
        app.world_mut()
            .entity_mut(button)
            .insert(BackgroundColor(ACCENT));
        app.update();
        assert_eq!(
            app.world().get::<BorderColor>(button),
            Some(&BorderColor::all(ACCENT_EDGE))
        );
    }
}

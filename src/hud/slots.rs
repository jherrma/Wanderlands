//! The look of an inventory slot, shared by the hotbar of the heads-up
//! display and the inventory screen: a square that shows the item it holds
//! and how many, and a lighter edge around the hotbar slot in hand.
//!
//! An item kind that is a block shows the side texture of that block. An
//! item with no texture of its own yet shows its name instead. Every slot on
//! screen follows the inventory whenever it changes.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::face_texture;
use crate::blocks::def::Face;
use crate::inventory::{Inventory, Slot};
use crate::text::font::interface_text;

/// The edge of a slot, in logical pixels. Placeholder: no spec gives it.
pub const SLOT_SIZE: f32 = 40.0;
/// The gap between two slots, in logical pixels. Placeholder.
pub const SLOT_GAP: f32 = 4.0;
/// The background of a slot. Placeholder: no spec or asset sets it.
const SLOT_BACKGROUND: Color = Color::srgba(0.1, 0.1, 0.12, 0.75);
/// The edge of a slot that is not in hand. Placeholder.
const SLOT_EDGE: Color = Color::srgb(0.35, 0.35, 0.4);
/// The edge of the hotbar slot in hand. Placeholder.
const SELECTED_EDGE: Color = Color::WHITE;
/// The width of a slot's edge, in logical pixels.
const EDGE_WIDTH: f32 = 2.0;

/// A slot on screen and which inventory slot it shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotView(pub Slot);

/// The picture of the item in a slot on screen.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotIcon;

/// The text of a slot on screen: the count, and the item's name when it has
/// no picture.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotLabel;

/// The pictures of item kinds, each made once.
#[derive(Resource, Default)]
pub struct ItemIcons(HashMap<String, Option<Handle<Image>>>);

impl ItemIcons {
    /// The picture of the item kind `id`, if it has one.
    fn icon(
        &mut self,
        id: &str,
        images: Option<&mut Assets<Image>>,
        lookup: Option<&AssetLookup>,
    ) -> Option<Handle<Image>> {
        if let Some(known) = self.0.get(id) {
            return known.clone();
        }
        let (images, lookup) = (images?, lookup?);
        let icon = face_texture(id, Face::Side).map(|name| images.add(lookup.texture(&name)));
        self.0.insert(id.to_owned(), icon.clone());
        icon
    }
}

/// A slot on screen that shows `slot`, empty until the inventory is shown.
pub fn slot_view(slot: Slot) -> impl Bundle {
    (
        SlotView(slot),
        Node {
            width: px(SLOT_SIZE),
            height: px(SLOT_SIZE),
            border: UiRect::all(px(EDGE_WIDTH)),
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        BorderColor::all(SLOT_EDGE),
        BackgroundColor(SLOT_BACKGROUND),
        children![
            (
                SlotIcon,
                ImageNode::default(),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(4),
                    top: px(4),
                    width: px(SLOT_SIZE - 2.0 * EDGE_WIDTH - 8.0),
                    height: px(SLOT_SIZE - 2.0 * EDGE_WIDTH - 8.0),
                    ..default()
                },
            ),
            (SlotLabel, Text::new(""), interface_text(1.0)),
        ],
    )
}

/// The label of a slot that holds `count` items of the kind `id`: the count,
/// left out for a single item, and before it the item's name when the item
/// has no picture.
pub fn slot_label(id: &str, count: u32, has_icon: bool) -> String {
    let count = if count > 1 {
        count.to_string()
    } else {
        String::new()
    };
    if has_icon {
        return count;
    }
    let name = id.split_once(':').map_or(id, |(_, name)| name);
    if count.is_empty() {
        name.to_owned()
    } else {
        format!("{name} {count}")
    }
}

/// Shows what each slot on screen holds, and which hotbar slot is in hand,
/// whenever the inventory changed or new slots came on screen.
#[allow(clippy::too_many_arguments)]
pub fn show_slots(
    inventory: Option<Res<Inventory>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<SlotView>>,
    mut views: Query<(&SlotView, &Children, &mut BorderColor)>,
    mut pictures: Query<(&mut ImageNode, &mut Visibility), With<SlotIcon>>,
    mut labels: Query<&mut Text, With<SlotLabel>>,
) {
    let Some(inventory) = inventory else {
        return;
    };
    if !inventory.is_changed() && new_views.is_empty() {
        return;
    }
    for (view, children, mut edge) in &mut views {
        let in_hand = view.0 == Slot::Hotbar(inventory.selected());
        *edge = BorderColor::all(if in_hand { SELECTED_EDGE } else { SLOT_EDGE });
        let stack = inventory.get(view.0);
        let icon =
            stack.and_then(|stack| icons.icon(&stack.id, images.as_deref_mut(), lookup.as_deref()));
        for child in children.iter() {
            if let Ok((mut picture, mut visibility)) = pictures.get_mut(child) {
                match &icon {
                    Some(icon) => {
                        picture.image = icon.clone();
                        *visibility = Visibility::Inherited;
                    }
                    None => *visibility = Visibility::Hidden,
                }
            }
            if let Ok(mut text) = labels.get_mut(child) {
                text.0 = stack.map_or_else(String::new, |stack| {
                    slot_label(&stack.id, stack.count, icon.is_some())
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn a_slot_shows_its_count_but_not_for_a_single_item() {
        assert_eq!(slot_label("wanderlands:dirt", 12, true), "12");
        assert_eq!(slot_label("wanderlands:dirt", 1, true), "");
    }

    #[test]
    fn an_item_without_a_picture_shows_its_name() {
        assert_eq!(slot_label("wanderlands:stick", 3, false), "stick 3");
        assert_eq!(slot_label("wanderlands:stick", 1, false), "stick");
    }
}

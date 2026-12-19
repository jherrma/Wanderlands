//! The look of an inventory slot, shared by the hotbar of the heads-up
//! display and the inventory screen: a square that shows the item it holds
//! and how many, and a lighter edge around the hotbar slot in hand.
//!
//! An item kind that is a block shows the side texture of that block, in
//! the item's state: logs and planks show the wood of their tree type. An
//! item that is not a block, such as the stick, shows a texture of its own
//! ([`crate::items::icons`]). An item with no texture yet shows its name
//! instead. Every slot on
//! screen follows the inventory whenever it changes.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::inventory::{Inventory, Slot};
use crate::items::icons::icon_texture;
use crate::items::stack::ItemStack;
use crate::text::font::interface_text;
use crate::theme::{ACCENT_EDGE, EDGE, corners};

/// The edge of a slot, in logical pixels. Placeholder: no spec gives it;
/// the design is `assets-src/ui/interface.figcraft`.
pub const SLOT_SIZE: f32 = 48.0;
/// The gap between two slots, in logical pixels. Placeholder.
pub const SLOT_GAP: f32 = 4.0;
/// The edge of an item's picture: twice a block texture's 16 pixels, so
/// each of its pixels is a whole number of screen pixels.
pub const ICON_SIZE: f32 = 32.0;
/// The background of a slot. Placeholder: no spec or asset sets it.
const SLOT_BACKGROUND: Color = Color::srgba(0.1, 0.1, 0.12, 0.75);
/// The edge of a slot that is not in hand.
const SLOT_EDGE: Color = EDGE;
/// The edge of the hotbar slot in hand, and the outline around it.
const SELECTED_EDGE: Color = ACCENT_EDGE;
/// The width of a slot's edge, in logical pixels, and of the outline that
/// the slot in hand has around its edge.
const EDGE_WIDTH: f32 = 2.0;
const IN_HAND_OUTLINE: f32 = 1.0;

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

/// The pictures of items, one for each texture, each made once, with the
/// colours of their visible pixels: the picture's own pixels are gone from
/// the main world once it is on the graphics card, so they are kept here.
#[derive(Resource, Default)]
pub struct ItemIcons(HashMap<String, (Handle<Image>, Vec<Color>)>);

impl ItemIcons {
    /// The picture of the items of `stack`'s kind and state, if they have
    /// one.
    pub(super) fn icon(
        &mut self,
        stack: &ItemStack,
        images: Option<&mut Assets<Image>>,
        lookup: Option<&AssetLookup>,
    ) -> Option<Handle<Image>> {
        let name = icon_texture(&stack.id, &stack.states)?;
        if let Some((known, _)) = self.0.get(&name) {
            return Some(known.clone());
        }
        let (images, lookup) = (images?, lookup?);
        let picture = lookup.texture(&name);
        let colors = opaque_colors(&picture);
        let icon = images.add(picture);
        self.0.insert(name, (icon.clone(), colors));
        Some(icon)
    }

    /// The colours of the visible pixels of the picture of the items of
    /// `stack`'s kind and state; none until [`Self::icon`] made the picture.
    pub(super) fn colors(&self, stack: &ItemStack) -> &[Color] {
        icon_texture(&stack.id, &stack.states)
            .and_then(|name| self.0.get(&name))
            .map_or(&[], |(_, colors)| colors)
    }
}

/// The colours of the pixels of `image` that are not transparent.
fn opaque_colors(image: &Image) -> Vec<Color> {
    (0..image.height())
        .flat_map(|y| (0..image.width()).map(move |x| (x, y)))
        .filter_map(|(x, y)| image.get_color_at(x, y).ok())
        .filter(|color| color.alpha() > 0.0)
        .collect()
}

/// A slot on screen that shows `slot`, empty until the inventory is shown.
pub fn slot_view(slot: Slot) -> impl Bundle {
    (SlotView(slot), slot_frame())
}

/// The look of a slot on screen, empty: the item's picture sits in the
/// middle and its count in the corner at the bottom right. Slots that are
/// not the inventory's, such as the furnace's, look the same.
pub fn slot_frame() -> impl Bundle {
    let inside = SLOT_SIZE - 2.0 * EDGE_WIDTH;
    let inset = (inside - ICON_SIZE) / 2.0;
    (
        Node {
            width: px(SLOT_SIZE),
            height: px(SLOT_SIZE),
            flex_shrink: 0.0,
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: corners(),
            padding: UiRect::right(px(3)),
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        BorderColor::all(SLOT_EDGE),
        in_hand_outline(false),
        BackgroundColor(SLOT_BACKGROUND),
        children![
            (
                SlotIcon,
                ImageNode::default(),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(inset),
                    top: px(inset),
                    width: px(ICON_SIZE),
                    height: px(ICON_SIZE),
                    ..default()
                },
            ),
            (SlotLabel, Text::new(""), interface_text(1.0)),
        ],
    )
}

/// The outline around a slot: in the colour of the selected edge for the
/// slot in hand, which so has the widest and brightest edge of the row, and
/// clear for every other slot. It lies outside the slot, in the gap, so the
/// slot in hand is no larger than the others and nothing moves.
fn in_hand_outline(in_hand: bool) -> Outline {
    Outline::new(
        px(IN_HAND_OUTLINE),
        px(0),
        if in_hand { SELECTED_EDGE } else { Color::NONE },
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
    mut views: Query<(&SlotView, &Children, &mut BorderColor, &mut Outline)>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
) {
    let Some(inventory) = inventory else {
        return;
    };
    if !inventory.is_changed() && new_views.is_empty() {
        return;
    }
    for (view, children, mut edge, mut outline) in &mut views {
        let in_hand = view.0 == Slot::Hotbar(inventory.selected());
        *edge = BorderColor::all(if in_hand { SELECTED_EDGE } else { SLOT_EDGE });
        *outline = in_hand_outline(in_hand);
        let stack = inventory.get(view.0);
        let icon =
            stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
        show_stack(stack, icon, children, &mut pictures, &mut labels);
    }
}

/// The picture of the items of a slot on screen.
pub type SlotPictures<'w, 's> =
    Query<'w, 's, (&'static mut ImageNode, &'static mut Visibility), With<SlotIcon>>;
/// The text of a slot on screen.
pub type SlotLabels<'w, 's> = Query<'w, 's, &'static mut Text, With<SlotLabel>>;

/// Shows `stack`, with its picture `icon` if it has one, in the slot on
/// screen whose children are `children`; an empty slot for `None`.
pub fn show_stack(
    stack: Option<&ItemStack>,
    icon: Option<Handle<Image>>,
    children: &Children,
    pictures: &mut SlotPictures,
    labels: &mut SlotLabels,
) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn a_slot_shows_its_count_but_not_for_a_single_item() {
        assert_eq!(slot_label("wanderlands:dirt", 12, true), "12");
        assert_eq!(slot_label("wanderlands:dirt", 1, true), "");
    }

    #[test]
    fn the_picture_of_an_item_fits_inside_its_slot() {
        const { assert!(ICON_SIZE + 2.0 * EDGE_WIDTH <= SLOT_SIZE) };
        assert_eq!(
            ICON_SIZE % 16.0,
            0.0,
            "whole screen pixels for a texture pixel"
        );
    }

    /// The edge and the outline of every slot on screen after `inventory`
    /// was shown.
    fn shown_edges(inventory: Inventory) -> Vec<(Slot, Color, Color)> {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ItemIcons>()
            .insert_resource(inventory)
            .add_systems(Update, show_slots);
        for slot in 0..crate::inventory::HOTBAR_SLOTS {
            app.world_mut().spawn(slot_view(Slot::Hotbar(slot)));
        }
        app.world_mut().spawn(slot_view(Slot::Grid(0)));
        app.update();
        let mut views = app
            .world_mut()
            .query::<(&SlotView, &BorderColor, &Outline)>();
        views
            .iter(app.world())
            .map(|(view, edge, outline)| (view.0, edge.top, outline.color))
            .collect()
    }

    #[test]
    fn only_the_slot_in_hand_is_outlined() {
        // specification/ITEMS.md: the slot in hand is marked.
        let mut inventory = Inventory::default();
        inventory.select(3);
        let edges = shown_edges(inventory);
        assert_eq!(edges.len(), crate::inventory::HOTBAR_SLOTS + 1);
        for (slot, edge, outline) in edges {
            if slot == Slot::Hotbar(3) {
                assert_eq!(edge, SELECTED_EDGE, "{slot:?}");
                assert_eq!(outline, SELECTED_EDGE, "{slot:?}");
            } else {
                assert_eq!(edge, SLOT_EDGE, "{slot:?}");
                assert_eq!(outline.alpha(), 0.0, "{slot:?} has no outline");
            }
        }
    }

    // specification/ITEMS.md, What an item is: items of one kind in
    // different states look different in a slot.
    #[test]
    fn planks_of_two_tree_types_show_two_pictures() {
        use crate::blocks::state::tree_states;
        let planks =
            |tree: &str| ItemStack::new("wanderlands:planks", 1).with_states(tree_states(tree));
        let mut icons = ItemIcons::default();
        let mut images = Assets::<Image>::default();
        let lookup = AssetLookup::default();
        let mut icon = |stack| icons.icon(&stack, Some(&mut images), Some(&lookup));
        let (oak, birch) = (icon(planks("oak")), icon(planks("birch")));
        assert!(oak.is_some() && birch.is_some(), "each has a picture");
        assert_ne!(oak, birch);
    }

    #[test]
    fn an_item_without_a_picture_shows_its_name() {
        assert_eq!(slot_label("wanderlands:stick", 3, false), "stick 3");
        assert_eq!(slot_label("wanderlands:stick", 1, false), "stick");
    }

    #[test]
    fn the_colours_of_a_picture_leave_out_transparent_pixels() {
        // Two pixels: one red and solid, one green and see-through.
        let image = Image::new(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![255, 0, 0, 255, 0, 255, 0, 0],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        assert_eq!(
            opaque_colors(&image),
            vec![Color::srgba(1.0, 0.0, 0.0, 1.0)],
            "only the visible pixels give a crumb its colour (no spec gives this)"
        );
    }
}

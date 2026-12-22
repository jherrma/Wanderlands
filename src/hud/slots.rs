//! The look of an inventory slot, shared by the hotbar of the heads-up
//! display and the inventory screen: a square that shows the item it holds
//! and how many, and the ring and the glow of the hotbar slot in hand.
//!
//! Every item kind shows its icon, in the item's state: logs and planks show
//! the wood of their tree type ([`crate::items::icons`]). An item with no
//! icon shows its name instead. Every slot on screen follows the inventory
//! whenever it changes.

use std::collections::HashMap;

use bevy::{prelude::*, text::LineHeight};

use crate::assets::lookup::AssetLookup;
use crate::glass::slot_shade::{SlotShade, slot_shade};
use crate::inventory::{Inventory, Slot};
use crate::items::icons::icon_texture;
use crate::items::stack::ItemStack;
use crate::text::font::painted_text;
use crate::theme::{Edge, Fill, Paint, Ring, SLOT_CORNER, TextStyle};

/// The edge of a slot and the gap between two slots
/// (`game-mechanics/INTERFACE.md`, Interface: shapes).
pub const SLOT_SIZE: f32 = 52.0;
pub const SLOT_GAP: f32 = 6.0;
/// The edge of an item's picture (`game-mechanics/INTERFACE.md`, Interface:
/// icons).
pub const ICON_SIZE: f32 = 32.0;
/// The edge of a slot that is not in hand.
const SLOT_EDGE: Paint = Paint::SlotEdge;
/// The edge of the hotbar slot in hand, and the ring over it.
const SELECTED_EDGE: Paint = Paint::Focus;
/// The width of a slot's edge. Placeholder: the game spec gives only its
/// colour.
const EDGE_WIDTH: f32 = 1.0;
/// The width of the ring of the slot in hand (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const IN_HAND_RING: f32 = 3.0;
/// The count plate and the key number, measured from the approved mockups
/// (`assets-src/ui-mockups/`): the plate is this high, this far from the
/// slot's right and bottom sides, and has this much room beside the count and
/// for each digit of it; the number is this far from the left and the top side.
const PLATE_HEIGHT: f32 = 16.0;
const PLATE_INSET: f32 = 3.0;
const PLATE_PADDING: f32 = 5.0;
const PLATE_DIGIT: f32 = 8.0;
const KEY_LEFT: f32 = 5.0;
const KEY_TOP: f32 = 3.0;
const KEY_LINE_HEIGHT: f32 = 12.0;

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

/// The number of the key that chooses a slot of the hotbar.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyNumber;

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
        let picture = lookup.icon(&name);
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
            border_radius: BorderRadius::all(px(SLOT_CORNER)),
            padding: UiRect {
                right: px(PLATE_INSET - EDGE_WIDTH),
                bottom: px(PLATE_INSET - EDGE_WIDTH),
                ..default()
            },
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        Edge(SLOT_EDGE),
        Outline::new(px(IN_HAND_RING), px(-IN_HAND_RING), Color::NONE),
        in_hand_ring(false),
        Fill(Paint::Slot),
        children![
            slot_shade(shade(false), EDGE_WIDTH),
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
            (
                SlotLabel,
                Text::new(""),
                painted_text(TextStyle::StackCount, Paint::CountText),
                LineHeight::Px(PLATE_HEIGHT),
                TextLayout::justify(Justify::Center),
                Fill(Paint::CountPlate),
                Visibility::Hidden,
                Node {
                    padding: UiRect::horizontal(px(PLATE_PADDING)),
                    border_radius: BorderRadius::all(px(PLATE_HEIGHT / 2.0)),
                    ..default()
                },
            ),
        ],
    )
}

/// The number of the key that chooses the hotbar slot `slot`, a further child
/// of the slot, small at its top left (`specification/INTERFACE.md`, Hotbar
/// and status bars).
pub fn key_number(slot: usize) -> impl Bundle {
    (
        KeyNumber,
        Text::new((slot + 1).to_string()),
        painted_text(TextStyle::HotbarKey, Paint::SecondaryText),
        LineHeight::Px(KEY_LINE_HEIGHT),
        Node {
            position_type: PositionType::Absolute,
            left: px(KEY_LEFT - EDGE_WIDTH),
            top: px(KEY_TOP - EDGE_WIDTH),
            ..default()
        },
    )
}

/// The ring of a slot: in the colour of the selected edge for the slot in
/// hand, and clear for every other slot. It lies inside the slot, so the slot
/// in hand is no larger than the others and nothing moves.
fn in_hand_ring(in_hand: bool) -> Ring {
    Ring(if in_hand { SELECTED_EDGE } else { Paint::Clear })
}

/// The shadow inside a slot, and the glow around the slot in hand.
fn shade(in_hand: bool) -> SlotShade {
    SlotShade {
        in_hand,
        edge: if in_hand { IN_HAND_RING } else { EDGE_WIDTH },
    }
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
    // The player sees the descriptor (`game-mechanics/BLOCKS.md`, Ids).
    let name = crate::ids::parse_id(id).map_or(id, |id| id.descriptor);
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
    mut views: Query<(&SlotView, &Children, &mut Edge, &mut Ring, &mut Fill)>,
    mut shades: Query<&mut SlotShade>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
) {
    let Some(inventory) = inventory else {
        return;
    };
    if !inventory.is_changed() && new_views.is_empty() {
        return;
    }
    for (view, children, mut edge, mut ring, mut fill) in &mut views {
        let in_hand = view.0 == Slot::Hotbar(inventory.selected());
        *edge = Edge(if in_hand { SELECTED_EDGE } else { SLOT_EDGE });
        *ring = in_hand_ring(in_hand);
        // The slot in hand has brighter glass, as in the approved mockups.
        *fill = Fill(if in_hand {
            Paint::ButtonHover
        } else {
            Paint::Slot
        });
        for child in children {
            if let Ok(mut shown) = shades.get_mut(*child) {
                shown.set_if_neq(shade(in_hand));
            }
        }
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
pub type SlotLabels<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Text,
        &'static mut Visibility,
        &'static mut Node,
    ),
    (With<SlotLabel>, Without<SlotIcon>),
>;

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
        if let Ok((mut text, mut visibility, mut plate)) = labels.get_mut(child) {
            text.0 = stack.map_or_else(String::new, |stack| {
                slot_label(&stack.id, stack.count, icon.is_some())
            });
            // As wide for every count of as many digits.
            plate.min_width = px(2.0 * PLATE_PADDING + PLATE_DIGIT * text.0.len() as f32);
            // No plate without a count.
            *visibility = if text.0.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_shows_its_count_but_not_for_a_single_item() {
        assert_eq!(slot_label("wanderlands:block:dirt", 12, true), "12");
        assert_eq!(slot_label("wanderlands:block:dirt", 1, true), "");
    }

    /// The edge and the outline of every slot on screen after `inventory`
    /// was shown.
    fn shown_edges(inventory: Inventory) -> Vec<(Slot, Color, Color)> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::theme::ThemePlugin))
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
        let light = |paint: Paint| paint.colour(crate::settings::ColourScheme::Light);
        for (slot, edge, outline) in edges {
            if slot == Slot::Hotbar(3) {
                assert_eq!(edge, light(SELECTED_EDGE), "{slot:?}");
                assert_eq!(outline, light(SELECTED_EDGE), "{slot:?}");
            } else {
                assert_eq!(edge, light(SLOT_EDGE), "{slot:?}");
                assert_eq!(outline.alpha(), 0.0, "{slot:?} has no outline");
            }
        }
    }

    // specification/ITEMS.md, What an item is: items of one kind in
    // different states look different in a slot.
    #[test]
    fn planks_of_two_tree_types_show_two_pictures() {
        use crate::blocks::state::tree_states;
        let planks = |tree: &str| {
            ItemStack::new("wanderlands:item:planks", 1).with_states(tree_states(tree))
        };
        let mut icons = ItemIcons::default();
        let mut images = Assets::<Image>::default();
        let lookup = AssetLookup::default();
        let mut icon = |stack| icons.icon(&stack, Some(&mut images), Some(&lookup));
        let (oak, birch) = (icon(planks("oak")), icon(planks("birch")));
        assert!(oak.is_some() && birch.is_some(), "each has a picture");
        assert_ne!(oak, birch);
    }
}

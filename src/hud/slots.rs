//! The look of an inventory slot, shared by the hotbar of the heads-up
//! display and the inventory screen: a square that shows the item it holds
//! and how many, the ring and the glow of the hotbar slot in hand, the ring of
//! a result slot and the brighter glass of the slot under the pointer.
//!
//! Every item kind shows its icon, in the item's state: logs and planks show
//! the wood of their tree type ([`crate::items::icons`]). An item with no
//! icon shows its name instead. Every slot on screen follows the inventory
//! whenever it changes.

use std::collections::HashMap;

use bevy::{prelude::*, text::LineHeight, ui::RelativeCursorPosition};

use crate::assets::lookup::AssetLookup;
use crate::glass::slot_shade::{SlotShade, slot_shade};
use crate::inventory::{Inventory, Slot};
use crate::items::icons::icon_texture;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::local::Own;
use crate::text::font::painted_text;
use crate::theme::{Edge, Fill, Paint, Ring, SLOT_CORNER, TextStyle, visible_if};

use super::item_list::ListedItem;

/// The edge of a slot and the gap between two slots
/// (`game-mechanics/INTERFACE.md`, Interface: shapes).
pub const SLOT_SIZE: f32 = 52.0;
pub const SLOT_GAP: f32 = 6.0;
/// The edge of an item's picture (`game-mechanics/INTERFACE.md`, Interface:
/// icons).
pub const ICON_SIZE: f32 = 32.0;
/// The edge of a slot that is not in hand.
pub(super) const SLOT_EDGE: Paint = Paint::SlotEdge;
/// The edge of the hotbar slot in hand and of a result slot, and the ring over
/// it, which lies inside the slot, so that the slot is no larger than the
/// others and nothing moves.
const SELECTED_EDGE: Paint = Paint::Focus;
/// The width of a slot's edge. Placeholder: the game spec gives only its
/// colour.
const EDGE_WIDTH: f32 = 1.0;
/// The width of the ring of the slot in hand (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const IN_HAND_RING: f32 = 3.0;
/// The width of the ring of a result slot, as the approved mockups draw it. Placeholder: the game spec gives none.
const RESULT_RING: f32 = 2.0;
/// The count plate, measured from the approved mockups: it is this high, this far from the slot's right
/// and bottom sides, and has this much room beside the count and for each digit
/// of it.
const PLATE_HEIGHT: f32 = 16.0;
pub(super) const PLATE_INSET: f32 = 3.0;
const PLATE_PADDING: f32 = 5.0;
const PLATE_DIGIT: f32 = 8.0;

/// The bar that shows how worn a tool or sword is: this high, this far below the
/// picture and as wide as the picture (`specification/INTERFACE.md`, Icons). Of
/// the 10 below the picture in the smallest slot, the ring of the slot in hand
/// takes 3; the gap is the same above and below the bar. Placeholder: the game
/// spec gives no sizes.
const WEAR_HEIGHT: f32 = 3.0;
const WEAR_GAP: f32 = 2.0;

/// A slot on screen and which inventory slot it shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotView(pub Slot);

/// A slot on screen that can hold an item, the inventory's or another one.
#[derive(Component, Debug)]
pub struct SlotFrame;

/// The picture of the item in a slot on screen.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotIcon;

/// The text of a slot on screen: the count, and the item's name when it has
/// no picture.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotLabel;

/// A part of the bar in a slot on screen that shows how worn the tool or
/// sword in it is (`specification/TOOLS-AND-WEAPONS.md`, Wear): the whole
/// bar, and over it, from the left on, the share of its uses that is left.
/// Only a worn one shows it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotWear {
    Whole,
    Left,
}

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
    sized_slot_view(slot, SLOT_SIZE)
}

/// The same, `size` wide and high.
pub fn sized_slot_view(slot: Slot, size: f32) -> impl Bundle {
    (SlotView(slot), sized_slot_frame(size, Mark::None))
}

/// Spawns `slots`, each a slot such as [`slot_view`], side by side.
pub(super) fn spawn_slot_row<B: Bundle>(
    parent: &mut ChildSpawnerCommands,
    slots: impl Iterator<Item = B>,
) {
    parent
        .spawn(Node {
            column_gap: px(SLOT_GAP),
            ..default()
        })
        .with_children(|row| {
            for slot in slots {
                row.spawn((slot, RelativeCursorPosition::default()));
            }
        });
}

/// The look of a slot on screen, empty: the item's picture sits in the
/// middle and its count in the corner at the bottom right. Slots that are
/// not the inventory's, such as the furnace's, look the same.
pub fn slot_frame() -> impl Bundle {
    sized_slot_frame(SLOT_SIZE, Mark::None)
}

/// The same for a result slot, `size` wide and high, with its ring.
pub fn result_slot_frame(size: f32) -> impl Bundle {
    sized_slot_frame(size, Mark::Result)
}

/// A slot frame with the ring of `mark`.
fn sized_slot_frame(size: f32, mark: Mark) -> impl Bundle {
    (
        SlotFrame,
        slot_square(size, mark.edge()),
        Outline::new(px(mark.ring_width()), px(-mark.ring_width()), Color::NONE),
        Ring(mark.ring()),
        children![
            slot_shade(mark.shade(), EDGE_WIDTH, SLOT_CORNER),
            (
                SlotIcon,
                ImageNode::default(),
                Visibility::Hidden,
                slot_picture_place(size, ICON_SIZE),
            ),
            wear_bar(SlotWear::Whole, (size - ICON_SIZE) / 2.0 - EDGE_WIDTH),
            wear_bar(SlotWear::Left, (size - ICON_SIZE) / 2.0 - EDGE_WIDTH),
            count_plate(PLATE_INSET - EDGE_WIDTH),
        ],
    )
}

/// The bare square of a slot, `size` wide and high: its tint, its edge in the
/// colour of `edge` and its corners.
pub(super) fn slot_square(size: f32, edge: Paint) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: BorderRadius::all(px(SLOT_CORNER)),
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        Edge(edge),
        Fill(Paint::Slot),
    )
}

/// Where a picture `picture` wide and high lies in a slot of `size`: in its
/// middle.
pub(super) fn slot_picture_place(size: f32, picture: f32) -> Node {
    let inset = (size - picture) / 2.0 - EDGE_WIDTH;
    Node {
        position_type: PositionType::Absolute,
        left: px(inset),
        top: px(inset),
        width: px(picture),
        height: px(picture),
        ..default()
    }
}

/// A part of the bar that shows the wear, below a picture whose left and
/// bottom sides are `inset` from those of what it lies in.
pub(super) fn wear_bar(part: SlotWear, inset: f32) -> impl Bundle {
    (
        part,
        Node {
            position_type: PositionType::Absolute,
            left: px(inset),
            bottom: px(inset - WEAR_GAP - WEAR_HEIGHT),
            width: px(ICON_SIZE),
            height: px(WEAR_HEIGHT),
            border_radius: BorderRadius::all(px(WEAR_HEIGHT / 2.0)),
            ..default()
        },
        Fill(match part {
            SlotWear::Whole => Paint::EmptySegment,
            SlotWear::Left => Paint::SecondaryText,
        }),
        Visibility::Hidden,
    )
}

/// The plate with the count of a stack, `inset` from the right and the bottom
/// side of what it lies in, or that far outside it when negative.
pub(super) fn count_plate(inset: f32) -> impl Bundle {
    (
        SlotLabel,
        Text::new(""),
        painted_text(TextStyle::StackCount, Paint::CountText),
        LineHeight::Px(PLATE_HEIGHT),
        TextLayout::justify(Justify::Center),
        Fill(Paint::CountPlate),
        Visibility::Hidden,
        Node {
            flex_shrink: 0.0,
            margin: UiRect {
                right: px(inset),
                bottom: px(inset),
                ..default()
            },
            padding: UiRect::horizontal(px(PLATE_PADDING)),
            border_radius: BorderRadius::all(px(PLATE_HEIGHT / 2.0)),
            ..default()
        },
    )
}

/// What sets a slot apart from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    /// The hotbar slot in hand.
    InHand,
    /// A result slot, of a crafting grid or of the furnace.
    Result,
}

impl Mark {
    fn of(slot: Slot, inventory: &Inventory) -> Self {
        match slot {
            Slot::Output => Mark::Result,
            slot if slot == Slot::Hotbar(inventory.selected()) => Mark::InHand,
            _ => Mark::None,
        }
    }

    /// The colour of the slot's edge.
    fn edge(self) -> Paint {
        if self == Mark::None {
            SLOT_EDGE
        } else {
            SELECTED_EDGE
        }
    }

    /// The colour of the slot's ring.
    fn ring(self) -> Paint {
        if self == Mark::None {
            Paint::Clear
        } else {
            SELECTED_EDGE
        }
    }

    /// The width of the slot's ring, or of its edge when it has none.
    const fn ring_width(self) -> f32 {
        match self {
            Mark::None => EDGE_WIDTH,
            Mark::InHand => IN_HAND_RING,
            Mark::Result => RESULT_RING,
        }
    }

    /// The shadow inside the slot, and the glow around the slot in hand.
    fn shade(self) -> SlotShade {
        SlotShade {
            in_hand: self == Mark::InHand,
            edge: self.ring_width(),
            tint: (Paint::Clear, Paint::Clear),
        }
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
    inventory: Option<Own<Inventory>>,
    mut icons: ResMut<ItemIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    lookup: Option<Res<AssetLookup>>,
    new_views: Query<(), Added<SlotView>>,
    mut views: Query<(&SlotView, &Children, &mut Edge, &mut Ring, &mut Outline)>,
    mut shades: Query<&mut SlotShade>,
    mut pictures: SlotPictures,
    mut labels: SlotLabels,
    mut wear: SlotWearBars,
) {
    let Some(inventory) = inventory else {
        return;
    };
    if !inventory.is_changed() && new_views.is_empty() {
        return;
    }
    for (view, children, mut edge, mut ring, mut outline) in &mut views {
        let mark = Mark::of(view.0, &inventory);
        *edge = Edge(mark.edge());
        *ring = Ring(mark.ring());
        outline.width = px(mark.ring_width());
        outline.offset = px(-mark.ring_width());
        for child in children {
            if let Ok(mut shown) = shades.get_mut(*child) {
                shown.set_if_neq(mark.shade());
            }
        }
        let stack = inventory.get(view.0);
        let icon =
            stack.and_then(|stack| icons.icon(stack, images.as_deref_mut(), lookup.as_deref()));
        show_stack(stack, icon, children, &mut pictures, &mut labels, &mut wear);
    }
}

/// What the light of a slot follows, and its glass.
type LitSlot = (
    Option<&'static SlotView>,
    Has<ListedItem>,
    &'static RelativeCursorPosition,
    &'static mut Fill,
);

/// Gives the slot under the pointer brighter glass (`specification/INTERFACE.md`,
/// Slots), and the slot in hand too, as in the approved mockups. A slot of the
/// item list gets it only in creative mode, where the player can pick its item
/// (`specification/INTERFACE.md`, Inventory screen).
pub fn light_slots(
    inventory: Option<Own<Inventory>>,
    mode: Option<Own<GameMode>>,
    mut slots: Query<LitSlot, With<SlotFrame>>,
) {
    let picks = mode.is_some_and(|mode| mode.is_creative());
    for (view, listed, pointer, mut fill) in &mut slots {
        let in_hand = view
            .zip(inventory.as_deref())
            .is_some_and(|(view, inventory)| Mark::of(view.0, inventory) == Mark::InHand);
        let bright = in_hand || pointer.cursor_over() && (picks || !listed);
        fill.set_if_neq(Fill(if bright {
            Paint::ButtonHover
        } else {
            Paint::Slot
        }));
    }
}

/// The picture of the items of a slot on screen.
pub type SlotPictures<'w, 's> = Query<
    'w,
    's,
    (&'static mut ImageNode, &'static mut Visibility),
    (With<SlotIcon>, Without<SlotWear>),
>;
/// The text of a slot on screen.
pub type SlotLabels<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Text,
        &'static mut Visibility,
        &'static mut Node,
    ),
    (With<SlotLabel>, Without<SlotIcon>, Without<SlotWear>),
>;

/// The bars of a slot on screen that show the wear.
pub type SlotWearBars<'w, 's> = Query<
    'w,
    's,
    (
        &'static SlotWear,
        &'static mut Node,
        &'static mut Visibility,
    ),
    (Without<SlotIcon>, Without<SlotLabel>),
>;

/// Shows `stack`, with its picture `icon` if it has one, in the slot on
/// screen whose children are `children`; an empty slot for `None`.
pub fn show_stack(
    stack: Option<&ItemStack>,
    icon: Option<Handle<Image>>,
    children: &Children,
    pictures: &mut SlotPictures,
    labels: &mut SlotLabels,
    wear: &mut SlotWearBars,
) {
    let uses_left = stack.and_then(ItemStack::uses_left);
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
            *visibility = visible_if(!text.0.is_empty());
        }
        if let Ok((part, mut bar, mut visibility)) = wear.get_mut(child) {
            if *part == SlotWear::Left {
                bar.width = px(ICON_SIZE * uses_left.unwrap_or(0.0));
            }
            *visibility = visible_if(uses_left.is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::testing::OwnPlayer;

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
            .give(inventory)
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

    #[test]
    fn the_result_slot_has_the_ring_and_the_slot_under_the_pointer_is_brighter() {
        // specification/INTERFACE.md, Slots: hovered, a slot has brighter
        // glass; the result slot has a green ring, also while hovered.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::theme::ThemePlugin))
            .init_resource::<ItemIcons>()
            .give(Inventory::default())
            .add_systems(Update, (show_slots, light_slots));
        let spawned = [Slot::Output, Slot::Grid(0)].map(|slot| {
            app.world_mut()
                .spawn((slot_view(slot), RelativeCursorPosition::default()))
                .id()
        });
        let look = |app: &App, slot: Entity| {
            let slot = app.world().entity(slot);
            let glass = slot.get::<BackgroundColor>().map(|glass| glass.0);
            let ring = slot.get::<Outline>().map(|ring| ring.color);
            (glass, ring)
        };
        app.update();
        let green = Paint::Focus.colour(crate::settings::ColourScheme::Light);
        for slot in spawned {
            let (glass, ring) = look(&app, slot);
            if let Some(mut pointer) = app.world_mut().get_mut::<RelativeCursorPosition>(slot) {
                pointer.cursor_over = true;
            }
            app.update();
            let (hovered, ring_hovered) = look(&app, slot);
            let opacity = |glass: Option<Color>| glass.map_or(0.0, |glass| glass.alpha());
            assert!(opacity(hovered) > opacity(glass), "brighter when hovered");
            assert_eq!(ring, ring_hovered, "the ring stays as it is");
            assert_eq!(ring == Some(green), slot == spawned[0], "only the result");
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

    #[test]
    fn only_a_worn_tool_shows_how_much_is_left_of_it() {
        // specification/TOOLS-AND-WEAPONS.md, Wear: the player can see how
        // worn a tool or sword is.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::theme::ThemePlugin))
            .init_resource::<ItemIcons>()
            .add_systems(Update, show_slots);
        app.world_mut().spawn(slot_view(Slot::Hotbar(0)));
        let mut shown = |wear: u32| {
            let mut inventory = Inventory::default();
            inventory.add(&ItemStack::new("wanderlands:item:iron_axe", 1).with_wear(wear));
            app.give(inventory);
            app.update();
            let mut bars = app.world_mut().query::<(&SlotWear, &Node, &Visibility)>();
            bars.iter(app.world())
                .find(|(part, _, visible)| {
                    **part == SlotWear::Left && **visible != Visibility::Hidden
                })
                .map(|(_, bar, _)| match bar.width {
                    Val::Px(width) => width,
                    _ => f32::NAN,
                })
        };
        assert_eq!(shown(0), None, "a new one shows none");
        let (little, much) = (shown(20), shown(200));
        assert!(little.is_some() && much.is_some());
        assert!(much < little, "{much:?} is less than {little:?}");
    }

    // specification/INTERFACE.md, Icons: a level bar along the bottom, below the
    // picture, with clear room to the picture and to the edges of the slot, and no part
    // of it cut off. The ring of the slot in hand is such an edge.
    #[test]
    fn the_wear_lies_between_the_picture_and_the_edge_of_every_slot() {
        // The slots, and the larger result slots, game-mechanics/INTERFACE.md, Interface:
        // shapes.
        for size in [SLOT_SIZE, 64.0, 72.0] {
            let mut world = World::new();
            world.spawn(sized_slot_view(Slot::Hotbar(0), size));
            let length = |value: Val| match value {
                Val::Px(length) => length,
                _ => f32::NAN,
            };
            let mut pictures = world.query_filtered::<&Node, With<SlotIcon>>();
            let Ok(picture) = pictures.single(&world) else {
                unreachable!("a slot has a picture");
            };
            // Both are placed from inside the slot's edge.
            let inner = size - 2.0 * EDGE_WIDTH;
            let under_picture = inner - length(picture.top) - length(picture.height);
            let ring = IN_HAND_RING - EDGE_WIDTH;
            let mut bars = world.query_filtered::<&Node, With<SlotWear>>();
            let bars: Vec<&Node> = bars.iter(&world).collect();
            assert_eq!(bars.len(), 2, "the whole bar and what is left");
            for bar in bars {
                let (left, width) = (length(bar.left), length(bar.width));
                let (bottom, height) = (length(bar.bottom), length(bar.height));
                assert!(width > 4.0 * height, "it is level: {width} by {height}");
                let clear = [
                    under_picture - bottom - height,
                    bottom - ring,
                    left - ring,
                    inner - left - width - ring,
                ];
                assert!(
                    clear.into_iter().all(|room| room >= 1.0),
                    "a slot of {size} leaves {clear:?} above, below, left and right"
                );
            }
        }
    }
}

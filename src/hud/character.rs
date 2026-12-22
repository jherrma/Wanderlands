//! The player's figure and the four equipment slots, as the screens with slots
//! show them (`specification/INTERFACE.md`, Slots and Inventory screen).
//!
//! Until armour exists the equipment slots hold nothing: they are greyed, show
//! what belongs in them, and do not react to the pointer.

use bevy::prelude::*;

use super::slots::{SLOT_EDGE, SLOT_SIZE, slot_picture_place, slot_square};
use crate::glass::slot_shade::{SlotShade, slot_shade};
use crate::theme::{CARD_CORNER, Dimmed, Edge, Paint, Tint, soft_shadow};

/// The size of the figure, and how far its feet stand above the bottom of the
/// well it is in. The sizes in this file that name no other source are
/// measured from the approved mockups (`assets-src/ui-mockups/`).
const FIGURE: Vec2 = Vec2::new(76.0, 170.0);
const BELOW_FIGURE: f32 = 22.0;
/// The size of the shadow under the figure's feet and how far it reaches above
/// them, how dark it is, and how wide its soft edge is to either side.
const GROUND_SHADOW: Vec2 = Vec2::new(92.0, 18.0);
const SHADOW_ABOVE_FEET: f32 = 8.0;
const SHADOW_OPACITY: f32 = 0.2;
const SHADOW_SOFT: f32 = 6.0;
/// The width of the well's edge, that of a slot.
const WELL_EDGE: f32 = 1.0;
/// An equipment outline on screen (`game-mechanics/INTERFACE.md`, Interface:
/// icons).
const OUTLINE_SIZE: f32 = 32.0;

/// The preview of the player's figure in its frosted well.
#[derive(Component, Debug)]
pub struct CharacterPreview;

/// An equipment slot, by what belongs in it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipmentSlot {
    Head,
    Body,
    Legs,
    Feet,
}

impl EquipmentSlot {
    /// In the order the screens show them.
    pub const ALL: [EquipmentSlot; 4] = [
        EquipmentSlot::Head,
        EquipmentSlot::Body,
        EquipmentSlot::Legs,
        EquipmentSlot::Feet,
    ];

    /// The logical name of the outline of what belongs in the slot.
    pub const fn outline(self) -> &'static str {
        match self {
            EquipmentSlot::Head => "wanderlands:ui/equipment_head",
            EquipmentSlot::Body => "wanderlands:ui/equipment_body",
            EquipmentSlot::Legs => "wanderlands:ui/equipment_legs",
            EquipmentSlot::Feet => "wanderlands:ui/equipment_feet",
        }
    }
}

/// The preview of the player's figure, whose picture is `figure`, `size` large.
pub fn character_preview(size: Vec2, figure: Handle<Image>) -> impl Bundle {
    let centred = |width: f32| px((size.x - width) / 2.0 - WELL_EDGE);
    let shadow_middle = size.y - BELOW_FIGURE - SHADOW_ABOVE_FEET + GROUND_SHADOW.y / 2.0;
    (
        CharacterPreview,
        Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            border: UiRect::all(px(WELL_EDGE)),
            border_radius: BorderRadius::all(px(CARD_CORNER)),
            ..default()
        },
        Edge(Paint::SlotEdge),
        children![
            slot_shade(
                SlotShade {
                    in_hand: false,
                    edge: WELL_EDGE,
                    tint: (Paint::Slot, Paint::Card),
                },
                WELL_EDGE,
                CARD_CORNER,
            ),
            soft_shadow(
                Vec2::new(size.x / 2.0, shadow_middle) - WELL_EDGE,
                GROUND_SHADOW,
                SHADOW_OPACITY,
                SHADOW_SOFT,
            ),
            (
                ImageNode::new(figure),
                Node {
                    position_type: PositionType::Absolute,
                    left: centred(FIGURE.x),
                    bottom: px(BELOW_FIGURE - WELL_EDGE),
                    width: px(FIGURE.x),
                    height: px(FIGURE.y),
                    ..default()
                },
            ),
        ],
    )
}

/// The equipment slot `slot`, empty and greyed, with the picture `outline`.
pub fn equipment_slot(slot: EquipmentSlot, outline: Handle<Image>) -> impl Bundle {
    (
        slot,
        Dimmed,
        slot_square(SLOT_SIZE, SLOT_EDGE),
        children![(
            ImageNode::new(outline),
            Tint(Paint::SecondaryText),
            slot_picture_place(SLOT_SIZE, OUTLINE_SIZE),
        )],
    )
}

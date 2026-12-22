//! The look every screen of the interface shares (`specification/INTERFACE.md`):
//! the colours of the two colour schemes, the sizes and weights of text, the
//! sizes of buttons, rows and slots, and the spacing steps. The values are
//! those of `game-mechanics/INTERFACE.md`; a size it does not give is a
//! placeholder of our own.
//!
//! A screen never names a colour. It gives its nodes and texts a [`Paint`], a
//! role such as the primary text, through [`Fill`], [`Edge`], [`Tint`], [`Ring`],
//! [`Glow`] and [`Ink`], and [`ThemePlugin`] turns the role into the colour of the scheme the player
//! chose. So a change of the scheme changes every screen at once. Panels are
//! glass: see [`crate::glass`].

use bevy::{prelude::*, ui::BoxShadow, ui::InteractionDisabled};

use crate::settings::{ColourScheme, Settings};

/// A colour as the game spec writes it: `#RRGGBB` and an opacity from 0 to 1.
///
/// The spec's opacities mix colours as design tools do, by their sRGB values.
/// The engine mixes light instead, which makes a see-through white far
/// brighter; [`Shade::blended_on`] makes up for that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    rgb: u32,
    pub opacity: f32,
}

const fn solid(rgb: u32) -> Shade {
    see_through(rgb, 1.0)
}

const fn see_through(rgb: u32, opacity: f32) -> Shade {
    Shade { rgb, opacity }
}

impl Shade {
    /// The sRGB values, from 0 to 1.
    pub fn srgb(self) -> Vec3 {
        let [_, red, green, blue] = self.rgb.to_be_bytes();
        Vec3::new(red.into(), green.into(), blue.into()) / 255.0
    }

    /// What is seen where this colour lies over `backdrop`, both as sRGB
    /// values.
    pub fn over(self, backdrop: Vec3) -> Vec3 {
        backdrop.lerp(self.srgb(), self.opacity)
    }

    /// The colour for the engine that looks on `surface` as this shade does
    /// in the spec: the same colour, with the opacity that gives the same
    /// brightness when the engine mixes light.
    fn blended_on(self, surface: Vec3) -> Color {
        let light = |srgb: Vec3| {
            Color::srgb(srgb.x, srgb.y, srgb.z)
                .to_linear()
                .to_vec3()
                .dot(Vec3::new(0.2126, 0.7152, 0.0722))
        };
        let (below, own) = (light(surface), light(self.srgb()));
        let opacity = if self.opacity >= 1.0 || (own - below).abs() < 1e-3 {
            self.opacity
        } else {
            ((light(self.over(surface)) - below) / (own - below)).clamp(0.0, 1.0)
        };
        let own = self.srgb();
        Color::srgba(own.x, own.y, own.z, opacity)
    }
}

/// What a colour is for: one role of `game-mechanics/INTERFACE.md`, Interface:
/// colour schemes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    /// Nothing is drawn.
    Clear,
    Accent,
    AccentHover,
    AccentPressed,
    /// The focus ring, the ring of the selected slot, the text caret and
    /// accent text.
    Focus,
    OnAccent,
    Text,
    SecondaryText,
    DisabledText,
    Panel,
    PanelEdgeTop,
    PanelEdgeBottom,
    PanelShadow,
    Card,
    Slot,
    SlotEdge,
    SlotShadow,
    Button,
    ButtonHover,
    ButtonPressed,
    ButtonEdge,
    /// The off part of a slider or toggle, and the track of a scrollbar.
    Track,
    ScrollThumb,
    /// The arrow from a crafting grid to its result slot. Placeholder: its
    /// opacity is that of the approved mockups (`assets-src/ui-mockups/`).
    CraftingArrow,
    CountPlate,
    CountText,
    /// Health, the danger button and danger text.
    Danger,
    /// Hunger and warnings.
    Warning,
    WarningText,
    /// The tint of a warning box.
    WarningBox,
    Air,
    EmptySegment,
    BehindSlots,
    BehindDialog,
    /// Over the softened scene behind a submenu.
    Veil,
    DeathWash,
    /// Text that lies straight on the world, such as the version number: white
    /// in both schemes (`specification/INTERFACE.md`, Main menu).
    OnWorld,
}

impl Paint {
    /// The value of the role in the scheme.
    pub const fn shade(self, scheme: ColourScheme) -> Shade {
        let (light, dark) = match self {
            Paint::Clear => (see_through(0, 0.0), see_through(0, 0.0)),
            Paint::Accent => (solid(0x0B7A3B), solid(0x0D8540)),
            Paint::AccentHover => (solid(0x0E8F46), solid(0x11994A)),
            Paint::AccentPressed => (solid(0x075C2C), solid(0x0A6A33)),
            Paint::Focus => (solid(0x0B7A3B), solid(0x3DDC84)),
            Paint::OnAccent | Paint::OnWorld => (solid(0xFFFFFF), solid(0xFFFFFF)),
            Paint::Text | Paint::CountText => (solid(0x10201A), solid(0xF2F7F4)),
            Paint::SecondaryText => (solid(0x45534C), solid(0xA9B8B0)),
            Paint::DisabledText => (see_through(0x10201A, 0.4), see_through(0xF2F7F4, 0.4)),
            Paint::Panel => (see_through(0xFFFFFF, 0.78), see_through(0x0E1512, 0.8)),
            Paint::PanelEdgeTop => (see_through(0xFFFFFF, 0.9), see_through(0xFFFFFF, 0.2)),
            Paint::PanelEdgeBottom => (see_through(0xFFFFFF, 0.3), see_through(0xFFFFFF, 0.06)),
            Paint::PanelShadow => (see_through(0x0B2A1A, 0.22), see_through(0x000000, 0.45)),
            Paint::Card => (see_through(0xFFFFFF, 0.35), see_through(0xFFFFFF, 0.06)),
            Paint::Slot => (see_through(0xFFFFFF, 0.45), see_through(0x000000, 0.38)),
            Paint::SlotEdge => (see_through(0x0B2A1A, 0.14), see_through(0xFFFFFF, 0.12)),
            Paint::SlotShadow => (see_through(0x0B2A1A, 0.12), see_through(0x000000, 0.35)),
            Paint::Button => (see_through(0xFFFFFF, 0.45), see_through(0xFFFFFF, 0.1)),
            Paint::ButtonHover => (see_through(0xFFFFFF, 0.65), see_through(0xFFFFFF, 0.18)),
            Paint::ButtonPressed => (see_through(0xDDE7E1, 0.65), see_through(0x000000, 0.3)),
            Paint::ButtonEdge => (see_through(0xFFFFFF, 0.8), see_through(0xFFFFFF, 0.2)),
            Paint::Track => (see_through(0x0B2A1A, 0.18), see_through(0xFFFFFF, 0.15)),
            Paint::ScrollThumb => (see_through(0x45534C, 0.75), see_through(0xA9B8B0, 0.75)),
            Paint::CraftingArrow => (see_through(0x45534C, 0.7), see_through(0xA9B8B0, 0.7)),
            Paint::CountPlate => (see_through(0xFFFFFF, 0.7), see_through(0x0E1512, 0.7)),
            Paint::Danger => (solid(0xD2343F), solid(0xF0525C)),
            Paint::Warning => (solid(0xC77A1A), solid(0xE59A3A)),
            Paint::WarningText => (solid(0x8A4F0A), solid(0xF0B866)),
            Paint::WarningBox => (see_through(0xC77A1A, 0.15), see_through(0xE59A3A, 0.15)),
            Paint::Air => (solid(0x2B8FD6), solid(0x4FB0F0)),
            Paint::EmptySegment => (see_through(0x0B2A1A, 0.15), see_through(0xFFFFFF, 0.14)),
            Paint::BehindSlots => (see_through(0xFFFFFF, 0.12), see_through(0x000000, 0.25)),
            Paint::BehindDialog => (see_through(0x0B2A1A, 0.3), see_through(0x000000, 0.5)),
            Paint::Veil => (see_through(0xFFFFFF, 0.2), see_through(0x000000, 0.35)),
            Paint::DeathWash => (see_through(0x7A1212, 0.3), see_through(0x7A1212, 0.3)),
        };
        match scheme {
            ColourScheme::Light => light,
            ColourScheme::Dark => dark,
        }
    }

    /// Whether the colour lies over the world rather than on a panel.
    const fn on_the_world(self) -> bool {
        matches!(
            self,
            Paint::BehindSlots
                | Paint::BehindDialog
                | Paint::Veil
                | Paint::DeathWash
                | Paint::PanelShadow
        )
    }

    /// The colour the engine draws for the role in the scheme. A see-through
    /// colour is made for what usually lies under it: a panel, or a world of
    /// middling brightness.
    pub fn colour(self, scheme: ColourScheme) -> Color {
        self.faded(scheme, 1.0)
    }

    /// The same with `strength` times the role's opacity.
    fn faded(self, scheme: ColourScheme, strength: f32) -> Color {
        const WORLD: Vec3 = Vec3::splat(0.5);
        let surface = if self.on_the_world() {
            WORLD
        } else {
            Paint::Panel.shade(scheme).over(WORLD)
        };
        let shade = self.shade(scheme);
        Shade {
            opacity: shade.opacity * strength,
            ..shade
        }
        .blended_on(surface)
    }
}

/// The role of a node's background.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(BackgroundColor)]
pub struct Fill(pub Paint);

/// The role of a node's edge, on all four sides.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(BorderColor)]
pub struct Edge(pub Paint);

/// The role of the colour a white picture, such as a status icon, is drawn in.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(ImageNode)]
pub struct Tint(pub Paint);

/// The role of a node's outline.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Outline)]
pub struct Ring(pub Paint);

/// The role of the soft glow around a filled control.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(BoxShadow)]
pub struct Glow(pub Paint);

/// The glow's opacity, how far it lies below the control and how soft it is,
/// as the approved mockups draw it (`assets-src/ui-mockups/`). Placeholder:
/// the game spec gives no values (issue #899).
const GLOW_OPACITY: f32 = 0.4;
const GLOW_BELOW: f32 = 4.0;
const GLOW_SOFT: f32 = 12.0;

/// A soft black shadow under something that stands or floats: an ellipse of
/// `size` around `centre`, counted from the top left of what it lies in, with
/// an edge that is `soft` wide to either side; `opacity` as the game spec
/// writes it. The engine's own box shadow has no elliptic one.
pub fn soft_shadow(centre: Vec2, size: Vec2, opacity: f32, soft: f32) -> impl Bundle {
    // The outer half of the soft edge is too faint to be seen.
    let reach = size / 2.0 + soft / 2.0;
    // Where the shadow begins to fade, on the way from its middle to its rim.
    let full = ((size / 2.0 - soft) / reach).element_sum() / 2.0;
    let stop = |at: f32, part: f32| {
        // Black over any colour: what mixing sRGB values leaves of the colour,
        // as the light the engine mixes.
        let opacity = 1.0 - (1.0 - opacity * part).powf(2.2);
        ColorStop::percent(Color::BLACK.with_alpha(opacity), at * 100.0)
    };
    (
        Node {
            position_type: PositionType::Absolute,
            left: px(centre.x - reach.x),
            top: px(centre.y - reach.y),
            width: px(2.0 * reach.x),
            height: px(2.0 * reach.y),
            ..default()
        },
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::Ellipse(px(reach.x), px(reach.y)),
            vec![stop(0.0, 1.0), stop(full, 1.0), stop(1.0, 0.0)],
        )),
    )
}

/// Dims a control and everything in it, without a glow, while the setting it
/// belongs to is switched off. A control with the engine's
/// [`InteractionDisabled`] is dimmed too.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Dimmed;

/// The opacity of a dimmed control (`game-mechanics/INTERFACE.md`, Interface:
/// shapes).
const DIMMED_OPACITY: f32 = 0.45;

/// The room for the focus ring around a control, in the colour of
/// `ring`, [`Paint::Clear`] while it has none: 2 thick, its outer side 4 outside the control (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
pub fn focus_ring(ring: Paint) -> impl Bundle {
    (
        Outline::new(px(RING_WIDTH), px(RING_REACH - RING_WIDTH), Color::NONE),
        Ring(ring),
    )
}

const RING_WIDTH: f32 = 2.0;
const RING_REACH: f32 = 4.0;

/// The role of a text's colour, and how much of the text is there: 1 for all
/// of it, less while it fades away.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(TextColor)]
pub struct Ink {
    pub paint: Paint,
    pub strength: f32,
}

impl Ink {
    pub const fn new(paint: Paint) -> Self {
        Self {
            paint,
            strength: 1.0,
        }
    }
}

/// Paints everything that has a role in the colours of the chosen scheme.
pub struct ThemePlugin;

impl Plugin for ThemePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .add_systems(PostUpdate, paint);
    }
}

/// The controls that are dimmed.
type IsDimmed = Or<(With<Dimmed>, With<InteractionDisabled>)>;

/// The controls that were dimmed since the last run.
type NewlyDimmed = Or<(Added<Dimmed>, Added<InteractionDisabled>)>;

/// Tells whether a node is, or lies in, a dimmed control, and whether the
/// dimmed controls are others than at the last run.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Dimming<'w, 's> {
    dimmed: Query<'w, 's, (), IsDimmed>,
    parents: Query<'w, 's, &'static ChildOf>,
    begun: Query<'w, 's, (), NewlyDimmed>,
    ended: RemovedComponents<'w, 's, Dimmed>,
    enabled: RemovedComponents<'w, 's, InteractionDisabled>,
}

impl Dimming<'_, '_> {
    fn changed(&mut self) -> bool {
        self.ended.read().count() + self.enabled.read().count() > 0 || !self.begun.is_empty()
    }

    fn dims(&self, node: Entity) -> bool {
        !self.dimmed.is_empty()
            && (self.dimmed.contains(node)
                || self
                    .parents
                    .iter_ancestors(node)
                    .any(|above| self.dimmed.contains(above)))
    }

    /// The opacity of what `node` shows.
    fn strength(&self, node: Entity) -> f32 {
        if self.dims(node) { DIMMED_OPACITY } else { 1.0 }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    settings: Res<Settings>,
    mut shown: Local<Option<ColourScheme>>,
    mut dimming: Dimming,
    mut fills: Query<(Entity, Ref<Fill>, &mut BackgroundColor)>,
    mut edges: Query<(Entity, Ref<Edge>, &mut BorderColor)>,
    mut tints: Query<(Entity, Ref<Tint>, &mut ImageNode)>,
    mut rings: Query<(Entity, Ref<Ring>, &mut Outline)>,
    mut glows: Query<(Entity, Ref<Glow>, &mut BoxShadow)>,
    mut inks: Query<(Entity, Ref<Ink>, &mut TextColor)>,
) {
    let scheme = settings.colour_scheme;
    let dimming_changed = dimming.changed();
    let all = shown.replace(scheme) != Some(scheme) || dimming_changed;
    for (node, role, mut colour) in &mut fills {
        if all || role.is_changed() {
            colour.set_if_neq(BackgroundColor(
                role.0.faded(scheme, dimming.strength(node)),
            ));
        }
    }
    for (node, role, mut colour) in &mut edges {
        if all || role.is_changed() {
            colour.set_if_neq(BorderColor::all(
                role.0.faded(scheme, dimming.strength(node)),
            ));
        }
    }
    for (node, role, mut picture) in &mut tints {
        if all || role.is_changed() {
            picture.color = role.0.faded(scheme, dimming.strength(node));
        }
    }
    for (node, role, mut outline) in &mut rings {
        if all || role.is_changed() {
            outline.color = role.0.faded(scheme, dimming.strength(node));
        }
    }
    for (node, role, mut shadow) in &mut glows {
        if all || role.is_changed() {
            let glow = if role.0 == Paint::Clear || dimming.dims(node) {
                BoxShadow(Vec::new())
            } else {
                BoxShadow::new(
                    role.0.faded(scheme, GLOW_OPACITY),
                    px(0),
                    px(GLOW_BELOW),
                    px(0),
                    // The engine takes the spread of the soft edge, half its
                    // width.
                    px(GLOW_SOFT / 2.0),
                )
            };
            shadow.set_if_neq(glow);
        }
    }
    for (node, role, mut colour) in &mut inks {
        if all || role.is_changed() {
            let own = role.paint.faded(scheme, dimming.strength(node));
            colour.set_if_neq(TextColor(own.with_alpha(own.alpha() * role.strength)));
        }
    }
}

/// What a text is: its size and weight (`game-mechanics/INTERFACE.md`,
/// Interface: text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    GameName,
    /// "You died".
    Died,
    PanelTitle,
    WorldName,
    Button,
    /// A character on a key of the on-screen keyboard.
    KeyCharacter,
    /// The name of a setting.
    Setting,
    Label,
    /// The label of a switch, a tooltip and the error lines of the pause menu.
    Switch,
    Hint,
    Message,
    /// The time a message arrived, in the opened message area.
    MessageTime,
    StackCount,
}

impl TextStyle {
    /// The size, in interface units, and the weight.
    pub const fn size_and_weight(self) -> (f32, FontWeight) {
        match self {
            TextStyle::GameName => (40.0, FontWeight::BOLD),
            TextStyle::Died => (32.0, FontWeight::BOLD),
            TextStyle::PanelTitle => (20.0, FontWeight::SEMIBOLD),
            TextStyle::WorldName => (16.0, FontWeight::SEMIBOLD),
            TextStyle::Button => (15.0, FontWeight::SEMIBOLD),
            // The weight is that of the approved mockup; the game spec gives none.
            TextStyle::KeyCharacter => (17.0, FontWeight::MEDIUM),
            TextStyle::Setting => (15.0, FontWeight::MEDIUM),
            TextStyle::Label => (13.0, FontWeight::MEDIUM),
            TextStyle::Switch => (13.0, FontWeight::SEMIBOLD),
            TextStyle::Hint => (12.0, FontWeight::NORMAL),
            TextStyle::Message => (12.0, FontWeight::MEDIUM),
            // As the approved mockup draws it; the game spec gives no size.
            TextStyle::MessageTime => (11.0, FontWeight::NORMAL),
            TextStyle::StackCount => (12.0, FontWeight::BOLD),
        }
    }
}

/// The height of a button, in interface units.
pub const BUTTON_HEIGHT: f32 = 44.0;
/// The height of the main menu's buttons.
pub const COLUMN_BUTTON_HEIGHT: f32 = 48.0;
/// The width of a menu button.
pub const BUTTON_WIDTH: f32 = 316.0;
/// The width of the column a submenu lays its rows out in: the inside of an
/// 800 wide panel.
pub const CONTENT_WIDTH: f32 = 752.0;
/// The height of a row of the settings.
pub const ROW_HEIGHT: f32 = 66.0;
/// The width of the edge of a list row, which is its ring while it is selected,
/// and of a slider's knob.
pub const EDGE_WIDTH: f32 = 2.0;
/// The space between a panel's edge and what it holds.
pub const PANEL_PADDING: f32 = 24.0;

/// The rounding of the corners (`game-mechanics/INTERFACE.md`, Interface:
/// shapes).
pub const PANEL_CORNER: f32 = 20.0;
pub const CARD_CORNER: f32 = 14.0;
pub const BUTTON_CORNER: f32 = 12.0;
pub const SLOT_CORNER: f32 = 10.0;
/// A small glass sheet, such as a message.
pub const SHEET_CORNER: f32 = 10.0;
/// The track of a switch with two or more choices, and its thumb.
pub const SWITCH_CORNER: f32 = 10.0;
pub const SWITCH_THUMB_CORNER: f32 = 8.0;

/// The spacing steps: between a text and its subtitle, between rows,
/// between buttons, inside a row, and between groups.
pub const SPACE_TINY: f32 = 4.0;
pub const SPACE_SMALL: f32 = 8.0;
pub const SPACE_BUTTONS: f32 = 12.0;
pub const SPACE_INSIDE: f32 = 20.0;
pub const SPACE_GROUPS: f32 = 24.0;

/// How a node is seen that shows only while `shown`; it keeps its room.
pub fn visible_if(shown: bool) -> Visibility {
    if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// How a node is laid out that is there only while `shown`.
pub fn display_if(shown: bool) -> Display {
    if shown { Display::Flex } else { Display::None }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMES: [ColourScheme; 2] = [ColourScheme::Light, ColourScheme::Dark];

    /// The contrast of two colours, given as sRGB values (WCAG 2, contrast
    /// ratio).
    fn contrast(one: Vec3, other: Vec3) -> f32 {
        let light = |c: Vec3| Color::srgb(c.x, c.y, c.z).luminance() + 0.05;
        let (one, other) = (light(one), light(other));
        one.max(other) / one.min(other)
    }

    #[test]
    fn text_on_a_panel_and_on_the_accent_keeps_its_contrast_over_any_backdrop() {
        // game-mechanics/INTERFACE.md, Interface: contrast. Black and white
        // are the two ends of what can lie behind a panel.
        for scheme in SCHEMES {
            for backdrop in [Vec3::ZERO, Vec3::ONE] {
                let panel = Paint::Panel.shade(scheme).over(backdrop);
                for text in [Paint::Text, Paint::SecondaryText] {
                    let seen = contrast(text.shade(scheme).srgb(), panel);
                    assert!(
                        seen >= 4.5,
                        "{text:?} over {backdrop} in {scheme:?}: {seen}"
                    );
                }
            }
            let accent = Paint::Accent.shade(scheme).srgb();
            let seen = contrast(Paint::OnAccent.shade(scheme).srgb(), accent);
            assert!(seen >= 4.5, "on the accent in {scheme:?}: {seen}");
        }
    }

    #[test]
    fn a_see_through_colour_is_as_bright_on_a_panel_as_the_spec_mixes_it() {
        // game-mechanics/INTERFACE.md, Interface: units: at 100 % an opacity
        // hides what is behind, at 0 % it is clear; Interface: colour schemes
        // gives a dark button white at 10 %, which is a dark grey on a dark
        // panel and must not come out as a middling one.
        let scheme = ColourScheme::Dark;
        let panel = Paint::Panel.shade(scheme).over(Vec3::splat(0.5));
        let wanted = Paint::Button.shade(scheme).over(panel);
        let drawn = Paint::Button.colour(scheme).to_linear();
        let below = Color::srgb(panel.x, panel.y, panel.z).to_linear();
        let mixed = below.to_vec3().lerp(drawn.to_vec3(), drawn.alpha);
        let mixed = Color::linear_rgb(mixed.x, mixed.y, mixed.z).to_srgba();
        assert!(
            (mixed.green - wanted.y).abs() < 0.02,
            "{mixed:?}, wanted {wanted}"
        );
    }

    #[test]
    fn switching_the_scheme_repaints_everything_at_once() {
        // specification/INTERFACE.md, Colour schemes: choosing the other side
        // changes every screen at once.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ThemePlugin));
        let node = app
            .world_mut()
            .spawn((
                Fill(Paint::Accent),
                Edge(Paint::Focus),
                Ink::new(Paint::Text),
            ))
            .id();
        let mut colours = |scheme| {
            app.world_mut().resource_mut::<Settings>().colour_scheme = scheme;
            app.update();
            let node = app.world().entity(node);
            (
                node.get::<BackgroundColor>().map(|c| c.0),
                node.get::<BorderColor>().map(|c| c.top),
                node.get::<TextColor>().map(|c| c.0),
            )
        };
        for scheme in [ColourScheme::Light, ColourScheme::Dark, ColourScheme::Light] {
            let wanted =
                [Paint::Accent, Paint::Focus, Paint::Text].map(|paint| Some(paint.colour(scheme)));
            assert_eq!(colours(scheme), wanted.into(), "{scheme:?}");
        }
    }
}

//! Frosted glass (`specification/INTERFACE.md`, The look): the look of every
//! panel, of the small sheets of text over the world and of the softened
//! scene behind a submenu. The colours come from [`crate::theme`], the other
//! values from `game-mechanics/INTERFACE.md`.
//!
//! A node becomes glass with the [`Glass`] component, best through
//! [`glass_panel`] or [`glass_sheet`], which also give it its edge and its
//! corners. The glass shows the world behind it blurred ([`blur`]), under the
//! colours that lie between the two, such as the veil of a submenu, and under
//! its own tint, with the light edge around it and the shadow below.
//!
//! What lies behind a glass is the world only, not other parts of the
//! interface: a dialog over a list hides the list behind it. A see-through
//! button on a panel needs no glass of its own: the panel is already as smooth
//! as frosted glass, so a plain [`crate::theme::Fill`] looks the same.

pub mod blur;
pub mod slot_shade;

use bevy::{
    asset::uuid_handle,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    ui::BoxShadow,
};

use crate::settings::{ColourScheme, Settings};
use crate::theme::{PANEL_CORNER, PANEL_PADDING, Paint, SHEET_CORNER};
use blur::{Blurs, update_blurs};

/// The width of the light edge around a glass sheet, in interface units.
/// Placeholder: the game spec gives its colours only.
pub const GLASS_EDGE: f32 = 1.0;

/// What a glass node is, which sets how strongly it blurs the world behind it,
/// its shadow and whether it has an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassKind {
    /// A panel, or the hotbar.
    Panel,
    /// A small sheet over the world: a status bar, a message, a tooltip, the
    /// debug overlay.
    Sheet,
    /// The whole scene behind a submenu, softened under a veil.
    Backdrop,
}

impl GlassKind {
    pub const ALL: [GlassKind; 3] = [GlassKind::Panel, GlassKind::Sheet, GlassKind::Backdrop];

    /// The blur radius, in interface units (`game-mechanics/INTERFACE.md`,
    /// Interface: glass).
    pub const fn blur_radius(self) -> f32 {
        match self {
            GlassKind::Panel => 24.0,
            GlassKind::Sheet => 16.0,
            GlassKind::Backdrop => 32.0,
        }
    }

    /// How far the shadow lies below the glass and how soft it is, in
    /// interface units (`game-mechanics/INTERFACE.md`, Interface: colour
    /// schemes: the small sheets have the panel's shadow too).
    const fn shadow(self) -> Option<(f32, f32)> {
        match self {
            GlassKind::Panel | GlassKind::Sheet => Some((12.0, 32.0)),
            GlassKind::Backdrop => None,
        }
    }
}

/// Draws a node as frosted glass. The width of the node's border is the width
/// of the light edge, and its corners are the glass's.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Node)]
pub struct Glass {
    pub kind: GlassKind,
    /// The colour that lies between the world and the glass, if any: the
    /// veil or the dimming of the screen the glass is on.
    pub behind: Paint,
    /// How much of the glass is there: 1 for all of it, 0 for none, between
    /// them while it fades away.
    pub strength: f32,
    /// How far the shadow lies below the glass and how soft it is, in interface
    /// units, if it has one.
    pub shadow: Option<(f32, f32)>,
}

impl Glass {
    pub const fn new(kind: GlassKind) -> Self {
        Self {
            kind,
            behind: Paint::Clear,
            strength: 1.0,
            shadow: kind.shadow(),
        }
    }

    /// The same glass with a shadow of its own, `below` the glass and `soft`.
    pub const fn with_shadow(self, below: f32, soft: f32) -> Self {
        Self {
            shadow: Some((below, soft)),
            ..self
        }
    }

    /// The glass over a screen that is veiled or dimmed in the colour of
    /// `behind`.
    pub const fn over(self, behind: Paint) -> Self {
        Self { behind, ..self }
    }

    /// The whole scene, softened, under the veil of a submenu.
    pub const fn backdrop() -> Self {
        Self::new(GlassKind::Backdrop).over(Paint::Veil)
    }

    fn colours(self, scheme: ColourScheme) -> GlassColours {
        let shade = |paint: Paint| {
            let shade = paint.shade(scheme);
            shade.srgb().extend(shade.opacity)
        };
        let (tint, top, bottom) = match self.kind {
            GlassKind::Panel | GlassKind::Sheet => {
                (Paint::Panel, Paint::PanelEdgeTop, Paint::PanelEdgeBottom)
            }
            GlassKind::Backdrop => (Paint::Clear, Paint::Clear, Paint::Clear),
        };
        GlassColours {
            behind: shade(self.behind),
            tint: shade(tint),
            edge_top: shade(top),
            edge_bottom: shade(bottom),
            strength: self.strength.clamp(0.0, 1.0),
        }
    }

    fn shadow(self, scheme: ColourScheme) -> BoxShadow {
        let Some((below, soft)) = self.shadow else {
            return BoxShadow(Vec::new());
        };
        let colour = Paint::PanelShadow.colour(scheme);
        BoxShadow::new(
            colour.with_alpha(colour.alpha() * self.strength),
            px(0),
            px(below),
            px(0),
            // The engine takes the spread of the soft edge, half its width.
            px(soft / 2.0),
        )
    }
}

/// A glass panel laid out as `node`, with the panel's edge, corners and
/// padding.
pub fn glass_panel(glass: Glass, node: Node) -> impl Bundle {
    (
        glass,
        Node {
            padding: UiRect::all(px(PANEL_PADDING)),
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(PANEL_CORNER)),
            ..node
        },
    )
}

/// A small sheet of glass straight over the world, laid out as `node`.
pub fn glass_sheet(node: Node) -> impl Bundle {
    (
        Glass::new(GlassKind::Sheet),
        Node {
            border: UiRect::all(px(GLASS_EDGE)),
            border_radius: BorderRadius::all(px(SHEET_CORNER)),
            ..node
        },
    )
}

/// The colours of a glass from the back to the front, as sRGB values with
/// their opacity.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct GlassColours {
    behind: Vec4,
    tint: Vec4,
    edge_top: Vec4,
    edge_bottom: Vec4,
    strength: f32,
}

/// What the graphics card needs to draw a glass.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct GlassMaterial {
    #[uniform(0)]
    colours: GlassColours,
    /// The blurred world.
    #[texture(1)]
    #[sampler(2)]
    world: Handle<Image>,
}

impl UiMaterial for GlassMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(GLASS)
    }
}

const GLASS: Handle<Shader> = uuid_handle!("c1b7a3de-2f64-4a52-8f0e-6d9b1c55e0a7");

/// The glass of a node, a fragment shader of the engine's shader language. It
/// mixes the colours by their sRGB values, as the game spec's opacities mean
/// them, and draws the finished colour over what is there.
const GLASS_SOURCE: &str = r#"
import bevy_render::{
    color_operations::{linear_to_srgb, srgb_to_linear},
    view::View,
};
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct GlassColours {
    behind: vec4<f32>,
    tint: vec4<f32>,
    edge_top: vec4<f32>,
    edge_bottom: vec4<f32>,
    strength: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var<uniform> colours: GlassColours;
@group(1) @binding(1) var world: texture_2d<f32>;
@group(1) @binding(2) var world_sampler: sampler;

// How far `point`, counted from the middle, is outside a box of half the size
// `half_size` with round corners; negative inside.
fn outside(point: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let corner = abs(point) - half_size + radius;
    return length(max(corner, vec2(0.0))) + min(max(corner.x, corner.y), 0.0) - radius;
}

fn laid_over(below: vec3<f32>, colour: vec4<f32>) -> vec3<f32> {
    return mix(below, colour.rgb, colour.a);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let half_size = in.size * 0.5;
    let point = (in.uv - 0.5) * in.size;
    // The corners are all alike.
    let radius = min(in.border_radius_x.x, min(half_size.x, half_size.y));
    let edge = in.border_widths.x;
    let away = outside(point, half_size, radius);
    let shape = saturate(0.5 - away);
    let on_edge = saturate(away + edge + 0.5) * step(0.001, edge);

    let at = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    var colour = linear_to_srgb(saturate(textureSampleLevel(world, world_sampler, at, 0.0).rgb));
    colour = laid_over(colour, colours.behind);
    colour = laid_over(colour, colours.tint);
    let light = mix(colours.edge_top, colours.edge_bottom, in.uv.y);
    colour = laid_over(colour, vec4(light.rgb, light.a * on_edge));
    return vec4(srgb_to_linear(colour), shape * colours.strength);
}
"#;

/// Draws every [`Glass`] and blurs the world for it.
pub struct GlassPlugin;

impl Plugin for GlassPlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let glass = Shader::from_wesl(GLASS_SOURCE, "wanderlands/glass");
        if let Err(error) = shaders.insert(&GLASS, glass) {
            error!("the glass of the interface cannot be drawn: {error}");
        }
        app.init_resource::<Settings>()
            .add_plugins((
                UiMaterialPlugin::<GlassMaterial>::default(),
                blur::BlurPlugin,
                slot_shade::SlotShadePlugin,
            ))
            .add_systems(PostUpdate, draw_glass.after(update_blurs));
    }
}

/// A glass and the material it is drawn with, once it has one.
type GlassNode = (
    Entity,
    Ref<'static, Glass>,
    Option<&'static MaterialNode<GlassMaterial>>,
);

/// Gives each glass its material and its shadow, anew when it, the scheme or
/// the blurred pictures of the world change.
fn draw_glass(
    mut commands: Commands,
    settings: Res<Settings>,
    blurs: Res<Blurs>,
    mut shown: Local<Option<ColourScheme>>,
    mut materials: ResMut<Assets<GlassMaterial>>,
    glasses: Query<GlassNode>,
) {
    let scheme = settings.colour_scheme;
    let all = shown.replace(scheme) != Some(scheme) || blurs.pictures_changed();
    for (entity, glass, drawn) in &glasses {
        if !all && !glass.is_changed() {
            continue;
        }
        let material = GlassMaterial {
            colours: glass.colours(scheme),
            world: blurs.picture(glass.kind),
        };
        let mut node = commands.entity(entity);
        node.insert(glass.shadow(scheme));
        if let Some(mut drawn) = drawn.and_then(|drawn| materials.get_mut(&drawn.0)) {
            *drawn = material;
            continue;
        }
        node.insert(MaterialNode(materials.add(material)));
    }
}

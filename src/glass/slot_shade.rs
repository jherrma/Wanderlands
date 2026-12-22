//! What a slot has besides its tint and its edge (`specification/INTERFACE.md`,
//! Slots, and Hotbar and status bars): the soft shadow inside it, and the soft
//! glow around the slot in hand. The well of the player's figure is drawn with
//! it too, its tint included, which goes over from one colour to another. The engine's own box shadow has neither an
//! inner one nor one that stays out of a see-through box.

use bevy::{
    asset::uuid_handle,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::settings::{ColourScheme, Settings};
use crate::theme::Paint;

/// How far the glow reaches out of the slot, which is the border of the
/// node that draws it, in interface units.
const GLOW_ROOM: f32 = 18.0;
/// The glow of the slot in hand: its opacity and how soft it is, as the
/// approved mockups draw it (`assets-src/ui-mockups/`). Placeholder: the game
/// spec gives no values (issue #899).
const GLOW_OPACITY: f32 = 0.5;
const GLOW_SOFT: f32 = 12.0;
/// How far the inner shadow lies below the slot's edge and how soft it is
/// (`game-mechanics/INTERFACE.md`, Interface: colour schemes).
const SHADOW_BELOW: f32 = 2.0;
const SHADOW_SOFT: f32 = 4.0;

/// Draws the shadow inside the slot this is the first child of and, while the
/// slot is in hand, the glow around it. The slot's edge or ring, `edge` wide,
/// stays free of the shadow. `tint` is the colour inside the edge, from the top
/// to the bottom; [`Paint::Clear`] for a slot, which has its own.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Node)]
pub struct SlotShade {
    pub in_hand: bool,
    pub edge: f32,
    pub tint: (Paint, Paint),
}

/// The shade of a slot whose border is `border` wide and whose corners are
/// rounded by `corner`.
pub fn slot_shade(shade: SlotShade, border: f32, corner: f32) -> impl Bundle {
    let outside = px(-GLOW_ROOM - border);
    (
        shade,
        Node {
            position_type: PositionType::Absolute,
            left: outside,
            right: outside,
            top: outside,
            bottom: outside,
            border: UiRect::all(px(GLOW_ROOM)),
            border_radius: BorderRadius::all(px(corner)),
            ..default()
        },
    )
}

/// The colours, as sRGB values with their opacity, and the sizes in interface
/// units.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct ShadeValues {
    glow: Vec4,
    shadow: Vec4,
    tint_top: Vec4,
    tint_bottom: Vec4,
    /// What the slot usually lies on: a panel over a world of middling
    /// brightness.
    surface: Vec4,
    /// The width of the node's border.
    room: f32,
    /// How far the soft edges spread to either side.
    glow_spread: f32,
    shadow_spread: f32,
    shadow_below: f32,
    edge: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct ShadeMaterial {
    #[uniform(0)]
    values: ShadeValues,
}

impl ShadeMaterial {
    fn new(shade: SlotShade, scheme: ColourScheme) -> Self {
        let glow = if shade.in_hand { GLOW_OPACITY } else { 0.0 };
        let colour = |paint: Paint| {
            let shade = paint.shade(scheme);
            shade.srgb().extend(shade.opacity)
        };
        let surface = Paint::Panel.shade(scheme).over(Vec3::splat(0.5));
        Self {
            values: ShadeValues {
                glow: Paint::Focus.shade(scheme).srgb().extend(glow),
                shadow: colour(Paint::SlotShadow),
                tint_top: colour(shade.tint.0),
                tint_bottom: colour(shade.tint.1),
                surface: surface.extend(1.0),
                room: GLOW_ROOM,
                glow_spread: GLOW_SOFT / 2.0,
                shadow_spread: SHADOW_SOFT / 2.0,
                shadow_below: SHADOW_BELOW,
                edge: shade.edge,
            },
        }
    }
}

impl UiMaterial for ShadeMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SHADE)
    }
}

const SHADE: Handle<Shader> = uuid_handle!("5be0c7a4-91d2-4c0e-b7a6-3f1d2e8a6c49");

/// The shade, a fragment shader of the engine's shader language. A soft edge
/// is the blurred edge of the slot's shape: half its strength on the edge.
const SHADE_SOURCE: &str = r#"
import bevy_render::color_operations::srgb_to_linear;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct ShadeValues {
    glow: vec4<f32>,
    shadow: vec4<f32>,
    tint_top: vec4<f32>,
    tint_bottom: vec4<f32>,
    surface: vec4<f32>,
    room: f32,
    glow_spread: f32,
    shadow_spread: f32,
    shadow_below: f32,
    edge: f32,
}

@group(1) @binding(0) var<uniform> values: ShadeValues;

// How far `point`, counted from the middle, is outside a box of half the size
// `half_size` with round corners; negative inside.
fn outside(point: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let corner = abs(point) - half_size + radius;
    return length(max(corner, vec2(0.0))) + min(max(corner.x, corner.y), 0.0) - radius;
}

// How much of a shape blurred with this spread is there `away` from its edge.
fn blurred(away: f32, spread: f32) -> f32 {
    return 1.0 / (1.0 + exp(1.7 * away / spread));
}

// The colour for the engine, which mixes light, that looks on the surface as
// `colour` with this opacity does when sRGB values are mixed, as the game spec
// means its opacities (see `Shade::blended_on`).
fn laid_on_surface(colour: vec3<f32>, opacity: f32) -> vec4<f32> {
    let bright = vec3(0.2126, 0.7152, 0.0722);
    let own = srgb_to_linear(colour);
    let below = dot(srgb_to_linear(values.surface.rgb), bright);
    let wanted = dot(srgb_to_linear(mix(values.surface.rgb, colour, opacity)), bright);
    let mixed = (wanted - below) / (dot(own, bright) - below);
    return vec4(own, saturate(mixed));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let unit = in.border_widths.x / values.room;
    let half_size = in.size * 0.5 - in.border_widths.x;
    let point = (in.uv - 0.5) * in.size;
    let radius = in.border_radius_x.x;
    let away = outside(point, half_size, radius);
    if away > 0.0 {
        let glow = blurred(away, values.glow_spread * unit) * saturate(away + 0.5);
        return laid_on_surface(values.glow.rgb, values.glow.a * glow);
    }
    let lit = outside(point - vec2(0.0, values.shadow_below * unit), half_size, radius);
    let shadow = values.shadow.a * (1.0 - blurred(lit, values.shadow_spread * unit));
    let inside = saturate(0.5 - away - values.edge * unit);

    // The shadow lies over the tint; both together are one colour.
    let tint = mix(values.tint_top, values.tint_bottom, saturate(point.y / half_size.y * 0.5 + 0.5));
    let below = tint.a * (1.0 - shadow);
    let opacity = shadow + below;
    let colour = (values.shadow.rgb * shadow + tint.rgb * below) / max(opacity, 0.001);
    return laid_on_surface(colour, opacity * inside);
}
"#;

pub(super) struct SlotShadePlugin;

impl Plugin for SlotShadePlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let shade = Shader::from_wesl(SHADE_SOURCE, "wanderlands/slot_shade");
        if let Err(error) = shaders.insert(&SHADE, shade) {
            error!("the shade of the slots cannot be drawn: {error}");
        }
        app.add_plugins(UiMaterialPlugin::<ShadeMaterial>::default())
            .add_systems(PostUpdate, draw_shades);
    }
}

/// The materials of the shades in use: all slots that look alike share one.
#[derive(Default)]
struct Shades {
    scheme: Option<ColourScheme>,
    made: Vec<(SlotShade, Handle<ShadeMaterial>)>,
}

/// Gives each shade its material, anew when it or the scheme changes.
fn draw_shades(
    mut commands: Commands,
    settings: Res<Settings>,
    mut shades: Local<Shades>,
    mut materials: ResMut<Assets<ShadeMaterial>>,
    slots: Query<(Entity, Ref<SlotShade>)>,
) {
    let scheme = settings.colour_scheme;
    let all = shades.scheme.replace(scheme) != Some(scheme);
    if all {
        shades.made.clear();
    }
    for (slot, shade) in &slots {
        if !all && !shade.is_changed() {
            continue;
        }
        let known = shades.made.iter().find(|(known, _)| *known == *shade);
        let material = match known {
            Some((_, material)) => material.clone(),
            None => {
                let material = materials.add(ShadeMaterial::new(*shade, scheme));
                shades.made.push((*shade, material.clone()));
                material
            }
        };
        commands.entity(slot).insert(MaterialNode(material));
    }
}

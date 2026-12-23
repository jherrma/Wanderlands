//! The lighting step of blocks (issue #699): the light of the world on the
//! faces of textured blocks, worked out with only what blocks need.
//!
//! The engine's full lighting looks up every pixel in a grid of the view to
//! find the lamps that reach it, and goes through every kind of light,
//! reflection and transmission the engine knows. The world has none of
//! them: only the sun or the moon (`super::sun`), the light of the sky
//! around, shadows where they are on (`super::graphics`) and the distance
//! fog. A block face is lit here by exactly those, with the engine's own
//! formulas for the light a face scatters, by day and by night, with and
//! without shadows, in the fog and under water. A face is matte (issue
//! #827): it gets no mirrored light, no sheen at a shallow angle and nothing
//! of the sky's colour that depends on where it is seen from.
//!
//! The light from blocks (issue #219), which torches, a burning furnace,
//! lava and fire give, comes with each corner of a face from the drawing of
//! the land (`super::flat_world`), and so does how much of the light of the
//! sky is lost on the way to the face, under a roof or in a cave (issue
//! #189). The time of day comes with the light of the sky around
//! (`super::sun`), so no face is drawn again as the day goes on. A face lit
//! by both the sky and blocks is as bright as the brighter of the two lights
//! (`specification/BLOCKS.md`, Light). A block that belongs to no chunk, a
//! falling block, a lying item or a creature, is lit all over by the light of the place it
//! is in, which its mesh carries as a tag (`super::loose_light`).
//!
//! Water keeps its own look, the engine's lighting with its sheen, and gets
//! only as much of it as light reaches it. Lava and fire, which are not lit
//! at all, keep the engine's material. Creatures are lit as blocks are, with
//! the face shading of blocks worked out here as they turn, and with what
//! glows of them on top.

use bevy::{
    asset::uuid_handle,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::chunk_light::Lit;
use super::flat_world::pack_light;
use super::held_light::{self, HELD_LIGHT};

/// How much light of each kind reaches a face, for the lighting steps of
/// blocks and of water: a part of a fragment shader of the engine's shader
/// language, which stands between their imports and their own code.
const LIGHT_REACHING_SOURCE: &str = r#"
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_lighting::{LightingInput, F_AB, EnvBRDFApprox, Fd_Burley, derive_lighting_input, perceptualRoughnessToRoughness},
    pbr_types::PbrInput,
    mesh_view_bindings as view_bindings,
};

// Full daylight: the light of the sky by day, the sun at its full
// strength and the light of the sky around, in the engine's units. The
// numbers are the ones of `super::sun`, put in where the lighting step is
// kept.
const FULL_SUNLIGHT: f32 = {FULL_SUNLIGHT};
const FULL_SKY_LIGHT: f32 = {FULL_SKY_LIGHT};

// The colour of the light from blocks: slightly warmer than daylight,
// which is white (`game-mechanics/LIGHT.md`, Light sources). About as
// bright as white to the eye, so that only the colour changes. Placeholder
// art: the tint is judged on screen.
const BLOCK_LIGHT_COLOUR: vec3<f32> = vec3<f32>(1.06, 0.99, 0.88);

// How bright a face shows at light level 0, as a share of full daylight:
// half as bright as at block light level 1, so that the blocks of a closed
// cave can just be made out (`game-mechanics/LIGHT.md`, Light). Placeholder
// art: judged on screen.
const DARKEST: f32 = 0.03;

// The brightest light level.
const BRIGHTEST: f32 = {BRIGHTEST};

// The light from blocks that reaches a face, as a share of full daylight, and
// the levels the light of the sky lost on the way to it, as a share of all
// levels. They come as the second texture coordinates of a face's corners
// (`super::flat_world`, `pack_light`); a mesh whose faces all lie in the
// open, none lit by a block, has none. A block that belongs to no chunk has
// them, packed alike, as the tag of its mesh, which is 0 for every other mesh.
fn light_reaching(in: VertexOutput) -> vec2<f32> {
    var light = unpack2x16unorm(get_tag(in.instance_index));
    @if(VERTEX_UVS_B) {
        light = max(light, in.uv_b);
    }
    return light;
}

// The share of the open sky's light that reaches a face, where the light of
// the sky lost `lost` of all light levels on the way to it
// (`game-mechanics/LIGHT.md`, Light sources). The level of the open sky now,
// as a share of the brightest, comes as the alpha of the light of the sky
// around, times its brightness as its other parts (`super::sun`).
fn share_of_open_sky(lost: f32) -> f32 {
    let around = view_bindings::lights.ambient_color;
    let open = around.a / max(around.g, 0.000001);
    // A level of the open sky is never below that of the night; the lower
    // bound only keeps an unlit scene from a division by zero.
    return clamp(1.0 - lost / max(open, 1.0 / BRIGHTEST), 0.0, 1.0);
}

// A face as bright as `share` of the full daylight on a face turned towards
// the sun, the same from every side.
fn daylight_on(input: PbrInput, share: f32) -> vec3<f32> {
    let diffuse_color = input.material.base_color.rgb * (1.0 - input.material.metallic);
    var lighting: LightingInput;
    lighting.layers[0].NdotV = 1.0;
    lighting.layers[0].N = input.N;
    lighting.layers[0].roughness = perceptualRoughnessToRoughness(input.material.perceptual_roughness);
    // Full daylight, as `block_light` lights a face the sun shines on head
    // on, with no shadow, and the light of the sky around by day.
    var derived = derive_lighting_input(input.N, input.N, input.N);
    let sun = diffuse_color * Fd_Burley(&lighting, &derived) * FULL_SUNLIGHT;
    let around = EnvBRDFApprox(diffuse_color, F_AB(1.0, 1.0)) * FULL_SKY_LIGHT;
    return view_bindings::view.exposure * share * (sun + around);
}

// How bright a face shows by the light `sky` of the open sky, as much of it
// as reaches the face, and by the light from blocks: the brighter of the two
// lights it, and no face is darker than one at light level 0.
fn lit_by(input: PbrInput, sky: vec3<f32>, light: vec2<f32>) -> vec3<f32> {
    let from_blocks = daylight_on(input, light.x) * BLOCK_LIGHT_COLOUR;
    let lit = max(sky * share_of_open_sky(light.y), from_blocks);
    return max(lit, daylight_on(input, DARKEST));
}
"#;

/// The light of a torch in the player's hand on a face (`super::held_light`),
/// for the lighting steps of the drawn land: those of blocks and of water. A
/// creature gets it with the light of its place.
const LIGHT_IN_HAND_SOURCE: &str = r#"
// For each block around the player the light level on its faces, four bits for
// each direction, and in the last layer the block the first texel stands for
// and whether there is any light.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var light_in_hand: texture_3d<u32>;

// How many blocks it holds along each axis.
const HAND_SIDE: i32 = {HAND_SIDE};

// How bright one light level from a block shows, as a share of full daylight.
const LEVEL_SHARE: f32 = {LEVEL_SHARE};

// How far from a face, in blocks, its block is looked up: the face may lie
// just outside it.
const INTO_BLOCK: f32 = 0.03;

fn head_of_light_in_hand(x: i32) -> i32 {
    return bitcast<i32>(textureLoad(light_in_hand, vec3<i32>(x, 0, HAND_SIDE), 0).r);
}

// The light from the torch in the player's hand that reaches a face, as a
// share of full daylight.
fn light_from_hand(in: VertexOutput) -> f32 {
    if (head_of_light_in_hand(3) == 0) {
        return 0.0;
    }
    let first = vec3<i32>(head_of_light_in_hand(0), head_of_light_in_hand(1), head_of_light_in_hand(2));
    let normal = in.world_normal;
    let at = vec3<i32>(floor(in.world_position.xyz - normal * INTO_BLOCK)) - first;
    if (any(at < vec3<i32>(0)) || any(at >= vec3<i32>(HAND_SIDE))) {
        return 0.0;
    }
    let size = abs(normal);
    var side = select(4u, 5u, normal.z < 0.0);
    if (size.x > size.y && size.x > size.z) {
        side = select(0u, 1u, normal.x < 0.0);
    } else if (size.y > size.z) {
        side = select(2u, 3u, normal.y < 0.0);
    }
    let levels = textureLoad(light_in_hand, at, 0).r;
    return f32((levels >> (4u * side)) & 15u) * LEVEL_SHARE;
}

// The light that reaches a face of the land, with that of the torch in the
// player's hand. A block that belongs to no chunk has it in its own light.
fn light_on_land(in: VertexOutput) -> vec2<f32> {
    let light = light_reaching(in);
    if (get_tag(in.instance_index) != 0u) {
        return light;
    }
    return vec2<f32>(max(light.x, light_from_hand(in)), light.y);
}
"#;

/// What the lighting step of blocks imports beside
/// [`LIGHT_REACHING_SOURCE`].
const BLOCK_LIGHT_IMPORTS: &str = r#"
import bevy_pbr::render::{
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    shadows::sample_directional_cascade,
};
"#;

/// The lighting step of blocks, a fragment shader. It replaces only the
/// lighting: the texture, the face shading of the corners, the cut-out gaps
/// and the fog are the engine's.
const BLOCK_LIGHT_SOURCE: &str = r#"
// How many texels at each side of a shadow map lie beyond its band
// (`super::steady_shadows`).
const RIM_TEXELS: f32 = {RIM_TEXELS};

// How much of the light `i` reaches the face: 1 in the open, 0 in shadow.
//
// Each band of the shadows is everything up to a distance from the eye
// (`super::steady_shadows`), so the band is picked by distance too: what
// shadow a place has does not depend on where the player looks. The outer
// fifth of a band fades into the next one, and that of the last band into
// the open, so no edge between them sweeps over the land.
fn shadow_at(i: u32, input: PbrInput) -> f32 {
    let light = &view_bindings::lights.directional_lights[i];
    let texels = f32(textureDimensions(view_bindings::directional_shadow_textures).x) - 2.0 * RIM_TEXELS;
    let apart = distance(input.world_position.xyz, view_bindings::view.world_position);
    for (var band: u32 = 0u; band < (*light).num_cascades; band = band + 1u) {
        let reach = 0.5 * texels * (*light).cascades[band].texel_size;
        if (apart >= reach) {
            continue;
        }
        let shadow = sample_directional_cascade(i, band, input.world_position, input.world_normal, input.frag_coord.xy);
        let fade = (apart / reach - 0.8) / 0.2;
        if (fade <= 0.0) {
            return shadow;
        }
        var beyond = 1.0;
        if (band + 1u < (*light).num_cascades) {
            beyond = sample_directional_cascade(i, band + 1u, input.world_position, input.world_normal, input.frag_coord.xy);
        }
        return mix(shadow, beyond, fade);
    }
    return 1.0;
}

// The sun or the moon, the light of the sky around, and shadows: the
// lights the world has. No lamps, so no look-up of the lamps near a pixel.
//
// A block face is matte (`specification/WORLD.md`, Shading of blocks): it
// has no sheen, no highlight and no reflection, and its light does not
// depend on where it is seen from. So it gets only the scattered part of
// each light, worked out as for a face seen head on, from every angle, and
// nothing that mirrors the light or the sky.
fn block_light(input: PbrInput) -> vec4<f32> {
    let base = input.material.base_color;
    let diffuse_color = base.rgb * (1.0 - input.material.metallic);
    let N = input.N;

    var lighting: LightingInput;
    lighting.layers[0].NdotV = 1.0;
    lighting.layers[0].N = N;
    lighting.layers[0].roughness = perceptualRoughnessToRoughness(input.material.perceptual_roughness);

    var direct = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        var shadow = 1.0;
        if ((input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = shadow_at(i, input) * input.directional_shadow_factor;
        }
        // Seen head on: the eye along the face's own direction.
        var derived = derive_lighting_input(N, N, (*light).direction_to_light.xyz);
        let scattered = diffuse_color * Fd_Burley(&lighting, &derived);
        direct += scattered * derived.NdotL * (*light).color.rgb * shadow;
    }
    // The light of the sky around, as a face seen head on gets it.
    let around = EnvBRDFApprox(diffuse_color, F_AB(1.0, 1.0))
        * view_bindings::lights.ambient_color.rgb
        * input.diffuse_occlusion;
    return vec4<f32>(view_bindings::view.exposure * (direct + around), base.a);
}
"#;

/// What a block face shows of it all.
const BLOCK_FACE_SOURCE: &str = r#"@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = alpha_discard(
        input.material.flags,
        input.material.alpha_cutoff,
        input.material.base_color,
    );
    let sky = block_light(input);
    // The light of the sky is never brighter than full daylight.
    let lit = lit_by(input, min(sky.rgb, daylight_on(input, 1.0)), light_on_land(in));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, vec4<f32>(lit, sky.a));
    return out;
}
"#;

/// What a face of a creature shows: lit as a block face is, and darkened by
/// the way it faces in the world as the faces of blocks are
/// (`game-mechanics/LIGHT.md`, Face shading). A creature turns, so its faces
/// get their brightness here and not from their corners; one between two of
/// the directions gets a brightness between theirs. What glows of it, such as
/// its eyes, shows in the dark too.
const CREATURE_FACE_SOURCE: &str = r#"
fn brightness_facing(normal: vec3<f32>) -> f32 {
    let share = normal * normal;
    let upright = select({BOTTOM}, {TOP}, normal.y > 0.0);
    return share.x * {EAST_WEST} + share.y * upright + share.z * {NORTH_SOUTH};
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = alpha_discard(
        input.material.flags,
        input.material.alpha_cutoff,
        input.material.base_color,
    );
    let shown = input.material.base_color;
    input.material.base_color = vec4<f32>(shown.rgb * brightness_facing(input.N), shown.a);
    let sky = block_light(input);
    // The light of the sky is never brighter than full daylight.
    let lit = lit_by(input, min(sky.rgb, daylight_on(input, 1.0)), light_reaching(in));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, vec4<f32>(lit + input.material.emissive.rgb, sky.a));
    return out;
}
"#;

/// What the lighting step of water imports beside
/// [`LIGHT_REACHING_SOURCE`].
const WATER_LIGHT_IMPORTS: &str = r#"
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT;
"#;

/// The lighting step of water, a fragment shader: the engine's own lighting,
/// which gives water its look (`specification/WORLD.md`, Shading of blocks),
/// as much of it as light reaches the water.
///
/// The light of the sky around grows in the morning and the evening to make up
/// for the low sun (`super::sun`). That is for the light the water scatters,
/// which is never brighter than full daylight; its sheen mirrors the sky as it
/// is at noon.
const WATER_LIGHT_SOURCE: &str = r#"
// The part of the sheen that mirrors the light of the sky around beyond its
// strength at noon, by the engine's formula for the mirrored part of that
// light on a face that is no metal.
fn sheen_beyond_noon(input: PbrInput) -> vec3<f32> {
    let beyond = max(view_bindings::lights.ambient_color.rgb - FULL_SKY_LIGHT, vec3<f32>(0.0));
    let NdotV = max(dot(input.N, input.V), 0.0001);
    let F0 = 0.16 * input.material.reflectance * input.material.reflectance;
    let mirrored = EnvBRDFApprox(F0, F_AB(input.material.perceptual_roughness, NdotV))
        * saturate(dot(F0, vec3<f32>(50.0 * 0.33)));
    return view_bindings::view.exposure * mirrored * beyond * input.diffuse_occlusion;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let input = pbr_input_from_standard_material(in, is_front);
    let open = apply_pbr_lighting(input);
    // Black water scatters no light: what is left is the sheen.
    var black = input;
    black.material.base_color = vec4<f32>(0.0, 0.0, 0.0, input.material.base_color.a);
    let sheen = apply_pbr_lighting(black).rgb;
    let scattered = min(open.rgb - sheen, daylight_on(input, 1.0));
    let sky = scattered + max(sheen - sheen_beyond_noon(input), vec3<f32>(0.0));
    // Only the surface is drawn for one side alone (`super::flat_world`,
    // `block_material`). From below too it shows the light above the water,
    // so a torch in hand is looked up for it as from above.
    var seen = in;
    if ((input.material.flags & STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) == 0u) {
        seen.world_normal = abs(in.world_normal);
    }
    let lit = lit_by(input, sky, light_on_land(seen));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, vec4<f32>(lit, open.a));
    return out;
}
"#;

/// A lighting step out of what it `imports` and its `own` code, with the light
/// that reaches a face, the numbers of full daylight, the brightest light
/// level and the rim of the shadow maps put in.
fn lighting_step(imports: &str, own: &str) -> String {
    let facing = |normal| format!("{:?}", super::shading::face_brightness(normal));
    [imports, LIGHT_REACHING_SOURCE, own]
        .concat()
        .replace(
            "{FULL_SUNLIGHT}",
            &format!("{:?}", super::sun::NOON_SUNLIGHT),
        )
        .replace(
            "{FULL_SKY_LIGHT}",
            &format!("{:?}", super::sun::DAY_SKY_LIGHT),
        )
        .replace(
            "{BRIGHTEST}",
            &format!("{:?}", f32::from(crate::light::BRIGHTEST)),
        )
        .replace("{TOP}", &facing(IVec3::Y))
        .replace("{BOTTOM}", &facing(IVec3::NEG_Y))
        .replace("{EAST_WEST}", &facing(IVec3::X))
        .replace("{NORTH_SOUTH}", &facing(IVec3::Z))
        .replace(
            "{RIM_TEXELS}",
            &format!("{:?}", super::steady_shadows::RIM_TEXELS as f32),
        )
        .replace("{HAND_SIDE}", &held_light::SIDE.to_string())
        .replace("{LEVEL_SHARE}", &format!("{:?}", level_share()))
}

/// The three lighting steps, each whole.
struct Steps {
    block: String,
    creature: String,
    water: String,
}

fn steps() -> Steps {
    let faces = |own: &str| [BLOCK_LIGHT_SOURCE, own].concat();
    let land = |own: &str| [LIGHT_IN_HAND_SOURCE, own].concat();
    Steps {
        block: lighting_step(BLOCK_LIGHT_IMPORTS, &land(&faces(BLOCK_FACE_SOURCE))),
        creature: lighting_step(BLOCK_LIGHT_IMPORTS, &faces(CREATURE_FACE_SOURCE)),
        water: lighting_step(WATER_LIGHT_IMPORTS, &land(WATER_LIGHT_SOURCE)),
    }
}

/// How bright one light level from a block shows, as a share of full daylight,
/// as [`pack_light`] gives it to the corners of a face.
fn level_share() -> f32 {
    let [one, _] = pack_light(Lit { blocks: 1, lost: 0 });
    f32::from(one) / f32::from(u16::MAX)
}

/// The handle the lighting step of blocks is kept under.
const BLOCK_LIGHT: Handle<Shader> = uuid_handle!("5b0e3c2e-8f4d-4f7a-9d61-2a7c0b1e4d93");

/// The handle the lighting step of creatures is kept under.
const CREATURE_LIGHT: Handle<Shader> = uuid_handle!("8e4d1f60-52ab-4c1e-b3d7-90c6e5a2f718");

/// Where the lighting step of creatures stands among the engine's shaders.
const CREATURE_LIGHT_PATH: &str = "wanderlands/render/creature_light";

/// Where the shader stands among the engine's shaders, for its messages.
const BLOCK_LIGHT_PATH: &str = "wanderlands/render/block_light";

/// The handle the lighting step of water is kept under.
const WATER_LIGHT: Handle<Shader> = uuid_handle!("c1f7a6d4-3b52-4e0b-8a7e-6d2f95b8e310");

/// Where the lighting step of water stands among the engine's shaders.
const WATER_LIGHT_PATH: &str = "wanderlands/render/water_light";

/// The lighting step of blocks, for the block materials: kept under one
/// handle for all of them.
pub fn block_light_shader() -> ShaderRef {
    ShaderRef::Handle(BLOCK_LIGHT)
}

/// The look of solid blocks near the camera of play: the block material,
/// lit by the lighting step of blocks, and laid into the depth pass (issue
/// #720).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct BlockLight {
    /// The light of the torch in the player's hand (`super::held_light`).
    #[texture(100, sample_type = "u_int", dimension = "3d")]
    held: Handle<Image>,
}

impl Default for BlockLight {
    fn default() -> Self {
        Self { held: HELD_LIGHT }
    }
}

impl MaterialExtension for BlockLight {
    fn fragment_shader() -> ShaderRef {
        block_light_shader()
    }
}

/// The material of solid textured blocks near the camera of play.
pub type BlockMaterial = ExtendedMaterial<StandardMaterial, BlockLight>;

/// The look of creatures: lit and darkened as blocks are.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct CreatureLight {}

impl MaterialExtension for CreatureLight {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(CREATURE_LIGHT)
    }
}

/// The material of creatures.
pub type CreatureMaterial = ExtendedMaterial<StandardMaterial, CreatureLight>;

/// The look of water: the engine's, as bright as light reaches it.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct WaterLight {
    /// The light of the torch in the player's hand (`super::held_light`).
    #[texture(100, sample_type = "u_int", dimension = "3d")]
    held: Handle<Image>,
}

impl Default for WaterLight {
    fn default() -> Self {
        Self { held: HELD_LIGHT }
    }
}

impl MaterialExtension for WaterLight {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(WATER_LIGHT)
    }
}

/// The material of water.
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterLight>;

/// Adds the lighting steps of blocks, creatures and water, the materials of
/// water and creatures and
/// the block material that is in the depth pass; the one out of it is added
/// with the drawing of the land.
pub struct BlockLightPlugin;

impl Plugin for BlockLightPlugin {
    fn build(&self, app: &mut App) {
        if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
            let Steps {
                block,
                creature,
                water,
            } = steps();
            for (handle, source, path) in [
                (BLOCK_LIGHT, block, BLOCK_LIGHT_PATH),
                (CREATURE_LIGHT, creature, CREATURE_LIGHT_PATH),
                (WATER_LIGHT, water, WATER_LIGHT_PATH),
            ] {
                if let Err(error) = shaders.insert(&handle, Shader::from_wesl(source, path)) {
                    error!("the lighting step {path} could not be kept: {error}");
                }
            }
        }
        // The materials wait for the picture of the light in hand.
        if let Some(mut images) = app.world_mut().get_resource_mut::<Assets<Image>>()
            && let Err(error) = images.insert(&HELD_LIGHT, held_light::dark_picture())
        {
            error!("the light of a torch in hand could not be kept: {error}");
        }
        app.add_plugins((
            MaterialPlugin::<BlockMaterial>::default(),
            MaterialPlugin::<CreatureMaterial>::default(),
            MaterialPlugin::<WaterMaterial>::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::flat_world::unpack_light;
    use super::*;
    use crate::light::BRIGHTEST;

    /// The code of a lighting step out of `imports` and `own`, without its
    /// comments.
    fn code(imports: &str, own: &str) -> String {
        lighting_step(imports, own)
            .lines()
            .map(|line| line.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_block_face_is_lit_the_same_from_every_angle_with_no_mirrored_light() {
        // specification/WORLD.md, Shading of blocks: a block face is matte,
        // with no sheen, highlight or reflection at any angle, and does not
        // turn towards the colour of the sky. Without a graphics chip the
        // picture cannot be looked at, so this checks the lighting step
        // itself: it never reads where the eye is (the view direction), and
        // never asks the engine for the mirrored part of a light, its
        // reflection of the sky, or its whole lighting, which holds both.
        let code = code(
            BLOCK_LIGHT_IMPORTS,
            &[BLOCK_LIGHT_SOURCE, BLOCK_FACE_SOURCE].concat(),
        );
        for unwanted in [
            "input.V",
            "specular",
            "reflect",
            "ambient_light",
            "directional_light(",
            "apply_pbr_lighting",
        ] {
            assert!(
                !code.contains(unwanted),
                "the lighting step of blocks uses `{unwanted}`"
            );
        }
    }

    #[test]
    fn a_block_face_is_lit_by_its_share_of_the_open_sky_and_is_never_black() {
        // game-mechanics/LIGHT.md, Light sources: a face shows the share of the
        // open sky's light that reaches it, never brighter than full daylight,
        // or the light from blocks where that is brighter, and is never darker
        // than at light level 0. As above, this checks the lighting step
        // itself.
        let code = code(
            BLOCK_LIGHT_IMPORTS,
            &[BLOCK_LIGHT_SOURCE, BLOCK_FACE_SOURCE].concat(),
        );
        for wanted in LIGHT_REACHING
            .into_iter()
            .chain(["lit_by(input, min(sky.rgb, daylight_on(input, 1.0)), light_on_land(in))"])
        {
            assert!(
                code.contains(wanted),
                "the lighting step of blocks lacks `{wanted}`"
            );
        }
    }

    #[test]
    fn a_creature_is_darkened_by_the_way_it_faces_as_a_block_is() {
        // game-mechanics/LIGHT.md, Face shading: top 1, bottom 0.5, east and
        // west 0.6, north and south 0.8. As above, this checks the lighting
        // step itself.
        let code = code(
            BLOCK_LIGHT_IMPORTS,
            &[BLOCK_LIGHT_SOURCE, CREATURE_FACE_SOURCE].concat(),
        );
        for wanted in [
            "select(0.5, 1.0, normal.y > 0.0)",
            "share.x * 0.6 + share.y * upright + share.z * 0.8",
            "shown.rgb * brightness_facing(input.N)",
        ] {
            assert!(
                code.contains(wanted),
                "the lighting step of creatures lacks `{wanted}`"
            );
        }
    }

    #[test]
    fn the_land_shows_the_light_of_a_torch_in_hand_and_a_creature_has_it_in_its_own() {
        // specification/PLAYER.md, Light in hand. The lighting steps of blocks
        // and of water add it to the light the land was drawn with; a creature
        // is given it with the light of its place (`super::super::loose_light`)
        // and so is a block that belongs to no chunk, whose tag is not 0. As
        // above, this checks the lighting steps themselves.
        let steps = steps();
        assert!(steps.block.contains("light_on_land(in)"));
        for wanted in [
            "if ((input.material.flags & STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) == 0u) {",
            "seen.world_normal = abs(in.world_normal);",
            "light_on_land(seen)",
        ] {
            assert!(steps.water.contains(wanted), "water lacks `{wanted}`");
        }
        for land in [&steps.block, &steps.water] {
            for wanted in [
                "if (get_tag(in.instance_index) != 0u) {",
                "max(light.x, light_from_hand(in))",
                &format!("const HAND_SIDE: i32 = {};", held_light::SIDE),
            ] {
                assert!(land.contains(wanted), "a step of the land lacks `{wanted}`");
            }
            assert!(!land.contains("{HAND_SIDE}") && !land.contains("{LEVEL_SHARE}"));
        }
        assert!(!steps.creature.contains("light_in_hand"));
        // As bright for each level as the light of a placed torch is.
        for level in 0..=BRIGHTEST {
            let placed = unpack_light(pack_light(Lit {
                blocks: level,
                lost: 0,
            }));
            assert!((f32::from(level) * level_share() - placed).abs() < 1e-6);
        }
    }

    /// What the lighting steps of blocks and of water do alike.
    const LIGHT_REACHING: [&str; 6] = [
        "var light = unpack2x16unorm(get_tag(in.instance_index));",
        "light = max(light, in.uv_b);",
        "return clamp(1.0 - lost / max(open, 1.0 / BRIGHTEST), 0.0, 1.0);",
        "daylight_on(input, light.x) * BLOCK_LIGHT_COLOUR;",
        "max(sky * share_of_open_sky(light.y), from_blocks);",
        "return max(lit, daylight_on(input, DARKEST));",
    ];

    #[test]
    fn water_keeps_its_look_and_is_as_bright_as_light_reaches_it() {
        // specification/WORLD.md, Shading of blocks: water keeps its own look,
        // which is the engine's lighting with its sheen; game-mechanics/LIGHT.md,
        // Light sources: in a cave it is as dark as the cave, and what it
        // scatters is never brighter than full daylight. Its sheen does not
        // grow with the light of the sky around in the morning and the
        // evening. As above, this checks the lighting step itself.
        let code = code(WATER_LIGHT_IMPORTS, WATER_LIGHT_SOURCE);
        for wanted in LIGHT_REACHING.into_iter().chain([
            "let open = apply_pbr_lighting(input);",
            "min(open.rgb - sheen, daylight_on(input, 1.0));",
            "scattered + max(sheen - sheen_beyond_noon(input), vec3<f32>(0.0));",
            "max(view_bindings::lights.ambient_color.rgb - FULL_SKY_LIGHT, vec3<f32>(0.0));",
            "lit_by(input, sky, light_on_land(seen))",
        ]) {
            assert!(
                code.contains(wanted),
                "the lighting step of water lacks `{wanted}`"
            );
        }
    }
}

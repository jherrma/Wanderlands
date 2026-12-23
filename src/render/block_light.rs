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
//! the land (`super::flat_world`). A face lit by both the sky and blocks is
//! as bright as the brighter of the two lights
//! (`specification/BLOCKS.md`, Light).
//!
//! Water, lava and fire keep the engine's material: water is see-through,
//! and lava and fire are not lit at all.

use bevy::{
    asset::uuid_handle,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// The lighting step of blocks, a fragment shader of the engine's shader
/// language. It replaces only the lighting: the texture, the face shading
/// of the corners, the cut-out gaps and the fog are the engine's.
const BLOCK_LIGHT_SOURCE: &str = r#"
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    pbr_lighting::{LightingInput, F_AB, EnvBRDFApprox, Fd_Burley, derive_lighting_input, perceptualRoughnessToRoughness},
    pbr_types::PbrInput,
    mesh_view_bindings as view_bindings,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    shadows::sample_directional_cascade,
};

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

// The light from blocks on a face, as bright as `share` of the full
// daylight on a face turned towards the sun, the same from every side.
fn light_from_blocks(input: PbrInput, share: f32) -> vec3<f32> {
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
    return view_bindings::view.exposure * share * (sun + around) * BLOCK_LIGHT_COLOUR;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = alpha_discard(
        input.material.flags,
        input.material.alpha_cutoff,
        input.material.base_color,
    );
    var lit = block_light(input);
    // The light from blocks, as a share of full daylight, comes as the
    // second texture coordinates of a lit face's corners
    // (`super::flat_world`, `pack_light`); a mesh without any lit face has
    // none. The brighter of the two lights lights the face.
    @if(VERTEX_UVS_B) {
        lit = vec4<f32>(max(lit.rgb, light_from_blocks(input, in.uv_b.x)), lit.a);
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, lit);
    return out;
}
"#;

/// The lighting step of blocks with its numbers put in.
fn block_light_source() -> String {
    BLOCK_LIGHT_SOURCE
        .replace(
            "{FULL_SUNLIGHT}",
            &format!("{:?}", super::sun::NOON_SUNLIGHT),
        )
        .replace(
            "{FULL_SKY_LIGHT}",
            &format!("{:?}", super::sun::DAY_SKY_LIGHT),
        )
        .replace(
            "{RIM_TEXELS}",
            &format!("{:?}", super::steady_shadows::RIM_TEXELS as f32),
        )
}

/// The handle the lighting step of blocks is kept under.
const BLOCK_LIGHT: Handle<Shader> = uuid_handle!("5b0e3c2e-8f4d-4f7a-9d61-2a7c0b1e4d93");

/// Where the shader stands among the engine's shaders, for its messages.
const BLOCK_LIGHT_PATH: &str = "wanderlands/render/block_light";

/// The lighting step of blocks, for the block materials: kept under one
/// handle for all of them.
pub fn block_light_shader() -> ShaderRef {
    ShaderRef::Handle(BLOCK_LIGHT)
}

/// The look of solid blocks near the camera of play: the block material,
/// lit by the lighting step of blocks, and laid into the depth pass (issue
/// #720).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct BlockLight {}

impl MaterialExtension for BlockLight {
    fn fragment_shader() -> ShaderRef {
        block_light_shader()
    }
}

/// The material of solid textured blocks near the camera of play.
pub type BlockMaterial = ExtendedMaterial<StandardMaterial, BlockLight>;

/// Adds the lighting step of blocks and the block material that is in the
/// depth pass; the one out of it is added with the drawing of the land.
pub struct BlockLightPlugin;

impl Plugin for BlockLightPlugin {
    fn build(&self, app: &mut App) {
        if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
            let shader = Shader::from_wesl(block_light_source(), BLOCK_LIGHT_PATH);
            if let Err(error) = shaders.insert(&BLOCK_LIGHT, shader) {
                error!("the lighting step of blocks could not be kept: {error}");
            }
        }
        app.add_plugins(MaterialPlugin::<BlockMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::BLOCK_LIGHT_SOURCE;

    /// The code of the lighting step, without its comments.
    fn code() -> String {
        BLOCK_LIGHT_SOURCE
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
        let code = code();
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
}

//! The lighting step of blocks (issue #699): the light of the world on the
//! faces of textured blocks, worked out with only what blocks need.
//!
//! The engine's full lighting looks up every pixel in a grid of the view to
//! find the lamps that reach it, and goes through every kind of light,
//! reflection and transmission the engine knows. The world has none of
//! them: only the sun or the moon (`super::sun`), the light of the sky
//! around, shadows where they are on (`super::graphics`) and the distance
//! fog. A block face is lit here by exactly those, with the engine's own
//! formulas for them, so it looks as it did with the full lighting: by day
//! and by night, with and without shadows, in the fog and under water.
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
    pbr_functions::{alpha_discard, calculate_F0, calculate_F0_dielectric, main_pass_post_lighting_processing},
    pbr_lighting::{LightingInput, F_AB, directional_light, perceptualRoughnessToRoughness},
    pbr_ambient::ambient_light,
    pbr_types::PbrInput,
    mesh_view_bindings as view_bindings,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    shadows::fetch_directional_shadow,
};

// The sun or the moon, the light of the sky around, and shadows: the
// lights the world has. No lamps, so no look-up of the lamps near a pixel.
fn block_light(input: PbrInput) -> vec4<f32> {
    let base = input.material.base_color;
    let metallic = input.material.metallic;
    let perceptual_roughness = input.material.perceptual_roughness;
    let NdotV = max(dot(input.N, input.V), 0.0001);
    let diffuse_color = base.rgb * (1.0 - metallic);
    let F0 = calculate_F0(base.rgb, metallic, input.material.reflectance);

    var lighting: LightingInput;
    lighting.layers[0].NdotV = NdotV;
    lighting.layers[0].N = input.N;
    lighting.layers[0].R = reflect(-input.V, input.N);
    lighting.layers[0].perceptual_roughness = perceptual_roughness;
    lighting.layers[0].roughness = perceptualRoughnessToRoughness(perceptual_roughness);
    lighting.P = input.world_position.xyz;
    lighting.V = input.V;
    lighting.diffuse_color = diffuse_color;
    lighting.metallic = metallic;
    lighting.F0_dielectric = calculate_F0_dielectric(input.material.reflectance);
    lighting.F0_metallic = base.rgb;
    lighting.F_ab = F_AB(perceptual_roughness, NdotV);

    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), input.world_position);

    var direct = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        var shadow = 1.0;
        if ((input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && (view_bindings::lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = fetch_directional_shadow(i, input.world_position, input.world_normal, view_z, input.frag_coord.xy)
                * input.directional_shadow_factor;
        }
        direct += directional_light(i, &lighting, true) * shadow;
    }
    let around = ambient_light(
        input.world_position,
        input.N,
        input.V,
        NdotV,
        diffuse_color,
        F0,
        perceptual_roughness,
        input.diffuse_occlusion,
    );
    return vec4<f32>(view_bindings::view.exposure * (direct + around), base.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = alpha_discard(
        input.material.flags,
        input.material.alpha_cutoff,
        input.material.base_color,
    );
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, block_light(input));
    return out;
}
"#;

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
            let shader = Shader::from_wesl(BLOCK_LIGHT_SOURCE, BLOCK_LIGHT_PATH);
            if let Err(error) = shaders.insert(&BLOCK_LIGHT, shader) {
                error!("the lighting step of blocks could not be kept: {error}");
            }
        }
        app.add_plugins(MaterialPlugin::<BlockMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn blocks_and_cut_out_faces_are_lit_by_the_lighting_step_of_blocks() {
        // Issue #699: blocks need only the sun or the moon, the light of
        // the sky around, shadows and the fog, not the engine's full
        // lighting.
        let ours = |shader: ShaderRef| matches!(shader, ShaderRef::Handle(handle) if handle == BLOCK_LIGHT);
        assert!(
            ours(<BlockMaterial as Material>::fragment_shader()),
            "near blocks"
        );
        assert!(
            ours(<crate::render::flat_world::OutOfDepthMaterial as Material>::fragment_shader()),
            "far blocks and cut-out faces"
        );
    }
}

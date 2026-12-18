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
//!
//! The tops of grass blocks in play are turned and tinted here, pixel by
//! pixel, from the place of the block each pixel lies on (issue #724), not
//! by the corners of their faces: then neighbouring tops look the same at
//! their corners and are joined into large faces (#672), and a meadow
//! varies as before.

use bevy::{
    asset::uuid_handle,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use super::shading::place_hash_shader;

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

/// The lighting step of the tops of grass blocks in play (issue #724): each
/// pixel shows the texture turned and is tinted as the block it lies on
/// says, the way its face's corners did before. The face lies on top of
/// the block, its corners in the order of the drawing of blocks, whose
/// texture coordinates are turned a quarter for each step of the turn, and
/// mirrored for the second four.
const GRASS_TOP_SOURCE: &str = r#"
@fragment
fn fragment_grass(at: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = at;
    let place = in.world_position.xyz;
    let block = vec3<i32>(floor(vec3<f32>(place.x, place.y - 0.5, place.z)));
    let local = place.xz - floor(place.xz);
    let turn = grass_turn(block);
    let quarter = turn % 4u;
    var unturned = array<vec2<f32>, 4>(
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
    );
    // The corners lie at (x, z) = (0, 0), (0, 1), (1, 1), (1, 0).
    let c0 = unturned[quarter];
    let c1 = unturned[(1u + quarter) % 4u];
    let c2 = unturned[(2u + quarter) % 4u];
    let c3 = unturned[(3u + quarter) % 4u];
    var uv = mix(mix(c0, c3, local.x), mix(c1, c2, local.x), local.y);
    if (turn >= 4u) {
        uv.x = 1.0 - uv.x;
    }
    in.uv = uv;
    var input = pbr_input_from_standard_material(in, is_front);
    input.material.base_color = vec4<f32>(
        input.material.base_color.rgb * grass_tint(block),
        input.material.base_color.a,
    );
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

/// The entry of the lighting step for the tops of grass blocks in play.
const GRASS_TOP_ENTRY: &str = "fragment_grass";

/// The entry of the lighting step for every other block face.
const BLOCK_ENTRY: &str = "fragment";

/// Whether a block material shows the tops of grass blocks in play, which
/// vary by their place where they are drawn (issue #724): it picks the
/// pipeline of the material.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GrassTops {
    pub varied: bool,
}

/// Points the lighting step of `descriptor` at the entry for grass tops
/// where `tops` says the material shows them; a pipeline of another
/// fragment step stays as it is.
pub fn light_grass_tops(
    descriptor: &mut RenderPipelineDescriptor,
    tops: GrassTops,
) -> Result<(), SpecializedMeshPipelineError> {
    // The lighting step has two entries, so each pipeline names its own.
    // The depth and shadow passes run their own fragment step, if any.
    if let Some(fragment) = descriptor.fragment.as_mut()
        && fragment.shader == BLOCK_LIGHT
    {
        let entry = if tops.varied {
            GRASS_TOP_ENTRY
        } else {
            BLOCK_ENTRY
        };
        fragment.entry_point = Some(entry.into());
    }
    Ok(())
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
#[bind_group_data(GrassTops)]
pub struct BlockLight {
    /// Whether it shows the tops of grass blocks in play (issue #724).
    pub grass_tops: bool,
}

impl From<&BlockLight> for GrassTops {
    fn from(light: &BlockLight) -> Self {
        Self {
            varied: light.grass_tops,
        }
    }
}

impl MaterialExtension for BlockLight {
    fn fragment_shader() -> ShaderRef {
        block_light_shader()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        light_grass_tops(descriptor, key.bind_group_data)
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
            let source = format!(
                "{BLOCK_LIGHT_SOURCE}{}{GRASS_TOP_SOURCE}",
                place_hash_shader()
            );
            let shader = Shader::from_wesl(source, BLOCK_LIGHT_PATH);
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

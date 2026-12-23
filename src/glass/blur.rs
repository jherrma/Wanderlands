//! The blurred pictures of the world that glass shows ([`super::Glass`]).
//!
//! After the world is drawn and before the interface is, the finished picture
//! is shrunk to a quarter of its width and height, and the small picture is
//! smoothed once for each kind of glass on screen, with that kind's blur
//! radius: first along the rows, then along the columns. A kind that is not on
//! screen costs nothing.

use bevy::{
    asset::uuid_handle,
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems},
    },
    image::ImageSampler,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
            BufferInitDescriptor, BufferUsages, CachedRenderPipelineId, ColorTargetState,
            ColorWrites, FilterMode, FragmentState, Operations, PipelineCache,
            RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
            SamplerBindingType, SamplerDescriptor, ShaderStages, TextureFormat, TextureSampleType,
            TextureView,
            binding_types::{sampler, texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        sync_world::MainEntity,
        texture::GpuImage,
        view::ViewTarget,
    },
    ui::DefaultUiCamera,
    ui_render::{UiCameraView, ui_pass},
    window::PrimaryWindow,
};

use super::{Glass, GlassKind};

/// How many times smaller the pictures are than the window, along each side.
const SHRINK: u32 = 4;
/// Keeps the light of the picture as finely stepped as the screen does.
const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const KINDS: usize = GlassKind::ALL.len();

/// The blurred pictures of the world, one for each kind of glass, and how
/// they are made.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Blurs {
    /// The camera the interface is drawn with. What it shows is the world
    /// behind the glass; what another one draws, such as the world at a render
    /// resolution of its own, is not blurred.
    camera: Option<Entity>,
    /// The size of the window the pictures are for, in physical pixels.
    window: UVec2,
    pictures: [Handle<Image>; KINDS],
    /// Two pictures of the same size to work in.
    work: [Handle<Image>; 2],
    /// How far each kind's smoothing spreads, in pixels of the pictures.
    spread: [f32; KINDS],
    /// Which kinds are on screen.
    wanted: [bool; KINDS],
    /// Whether the pictures were replaced in the last update.
    replaced: bool,
}

impl Blurs {
    pub fn picture(&self, kind: GlassKind) -> Handle<Image> {
        self.pictures[kind as usize].clone()
    }

    pub fn pictures_changed(&self) -> bool {
        self.replaced
    }
}

pub struct BlurPlugin;

impl Plugin for BlurPlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let blur = Shader::from_wesl(BLUR_SOURCE, "wanderlands/glass_blur");
        if let Err(error) = shaders.insert(&BLUR, blur) {
            error!("the world behind glass cannot be blurred: {error}");
        }
        app.init_resource::<Blurs>()
            .add_plugins(ExtractResourcePlugin::<Blurs>::default())
            .add_systems(PostUpdate, update_blurs);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .add_systems(RenderStartup, make_pipelines)
                .add_systems(
                    Render,
                    write_directions.in_set(RenderSystems::PrepareResources),
                )
                .add_systems(
                    Core3d,
                    blur_world.after(Core3dSystems::PostProcess).before(ui_pass),
                )
                .add_systems(
                    Core2d,
                    blur_world.after(Core2dSystems::PostProcess).before(ui_pass),
                );
        }
    }
}

/// How far the smoothing of a blur of `radius` interface units spreads, in
/// pixels of the shrunk picture, when one unit is `scale` physical pixels. A
/// blur radius is twice the standard deviation of the smoothing, as the design
/// tool of the mockups draws it.
fn spread(radius: f32, scale: f32) -> f32 {
    radius / 2.0 * scale / SHRINK as f32
}

/// Keeps the pictures at the size of the window, and notes which kinds of
/// glass are on screen.
pub(super) fn update_blurs(
    windows: Query<&Window, With<PrimaryWindow>>,
    camera: DefaultUiCamera,
    ui_scale: Res<UiScale>,
    glasses: Query<(&Glass, &InheritedVisibility)>,
    mut images: ResMut<Assets<Image>>,
    mut blurs: ResMut<Blurs>,
) {
    let (size, scale) = windows.single().map_or((UVec2::ONE, 1.0), |window| {
        (window.physical_size(), window.scale_factor())
    });
    let mut wanted = [false; KINDS];
    for (glass, visible) in &glasses {
        wanted[glass.kind as usize] |= visible.get() && glass.strength > 0.0;
    }
    let spreads = GlassKind::ALL.map(|kind| spread(kind.blur_radius(), scale * ui_scale.0));
    let replaced = blurs.window != size;
    let camera = camera.get();
    if !replaced
        && !blurs.replaced
        && blurs.camera == camera
        && blurs.wanted == wanted
        && blurs.spread == spreads
    {
        return;
    }
    blurs.camera = camera;
    if replaced {
        // New pictures instead of resized ones: a glass that still holds an
        // old one is drawn with it until it gets the new one.
        let mut picture = || {
            let small = (size / SHRINK).max(UVec2::ONE);
            let mut image = Image::new_target_texture(small.x, small.y, FORMAT, None);
            image.sampler = ImageSampler::linear();
            images.add(image)
        };
        blurs.pictures = std::array::from_fn(|_| picture());
        blurs.work = std::array::from_fn(|_| picture());
        blurs.window = size;
    }
    blurs.replaced = replaced;
    blurs.wanted = wanted;
    blurs.spread = spreads;
}

const BLUR: Handle<Shader> = uuid_handle!("0a6f2d8b-93c7-4e1d-b5a4-7e3c8f21d64b");

/// Two fragment shaders of the engine's shader language: one shrinks a picture
/// to a quarter, the other smooths it along one direction.
const BLUR_SOURCE: &str = r#"
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
// The direction, a step of one pixel along it, and the spread in pixels.
@group(0) @binding(2) var<uniform> along: vec4<f32>;

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb;
}

// Each pixel stands for four by four pixels of the picture: four samples, each
// between four of them.
@fragment
fn shrink(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = 1.0 / vec2<f32>(textureDimensions(picture));
    let sum = at(in.uv + pixel * vec2(-1.0, -1.0)) + at(in.uv + pixel * vec2(1.0, -1.0))
        + at(in.uv + pixel * vec2(-1.0, 1.0)) + at(in.uv + pixel * vec2(1.0, 1.0));
    return vec4(saturate(sum * 0.25), 1.0);
}

// A bell curve, cut off where it no longer shows. Each sample lies between two
// pixels, so that it takes both in with their own weights.
@fragment
fn smooth_along(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = along.xy / vec2<f32>(textureDimensions(picture));
    let spread = max(along.z, 0.01);
    let last = min(i32(ceil(spread * 3.0)), 64);
    var sum = at(in.uv);
    var whole = 1.0;
    for (var i = 1; i <= last; i += 2) {
        let near = f32(i);
        let near_weight = exp(-near * near / (2.0 * spread * spread));
        let far = near + 1.0;
        let far_weight = exp(-far * far / (2.0 * spread * spread));
        let weight = near_weight + far_weight;
        let away = pixel * (near + far_weight / max(weight, 1e-6));
        sum += (at(in.uv + away) + at(in.uv - away)) * weight;
        whole += 2.0 * weight;
    }
    return vec4(sum / whole, 1.0);
}
"#;

#[derive(Resource)]
struct BlurPipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shrink: CachedRenderPipelineId,
    smooth: CachedRenderPipelineId,
}

fn make_pipelines(
    mut commands: Commands,
    device: Res<RenderDevice>,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "glass_blur",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<Vec4>(false),
            ),
        ),
    );
    let pipeline = |entry: &'static str| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("glass_blur".into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: BLUR,
                entry_point: Some(entry.into()),
                targets: vec![Some(ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        })
    };
    let (shrink, smooth) = (pipeline("shrink"), pipeline("smooth_along"));
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(BlurPipelines {
        layout,
        sampler,
        shrink,
        smooth,
    });
}

/// What the smoothing along the rows and along the columns reads, for each
/// kind of glass.
#[derive(Resource)]
struct Directions([[Buffer; 2]; KINDS]);

fn write_directions(mut commands: Commands, device: Res<RenderDevice>, blurs: Option<Res<Blurs>>) {
    let Some(blurs) = blurs.filter(|blurs| blurs.is_changed()) else {
        return;
    };
    commands.insert_resource(Directions(blurs.spread.map(|spread| {
        [Vec2::X, Vec2::Y].map(|along| {
            let contents: Vec<u8> = [along.x, along.y, spread, 0.0]
                .into_iter()
                .flat_map(f32::to_ne_bytes)
                .collect();
            device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("glass_blur"),
                contents: &contents,
                usage: BufferUsages::UNIFORM,
            })
        })
    })));
}

/// Makes the blurred pictures from the finished picture of the world that the
/// interface is about to be drawn on.
fn blur_world(
    view: ViewQuery<(&ViewTarget, &MainEntity), With<UiCameraView>>,
    blurs: Option<Res<Blurs>>,
    directions: Option<Res<Directions>>,
    pipelines: Option<Res<BlurPipelines>>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (Some(blurs), Some(directions), Some(pipelines)) = (blurs, directions, pipelines) else {
        return;
    };
    let ready = |picture: &Handle<Image>| images.get(picture).map(|image| &image.texture_view);
    let (Some(small), Some(rows)) = (ready(&blurs.work[0]), ready(&blurs.work[1])) else {
        return;
    };
    let (Some(shrink), Some(smooth)) = (
        cache.get_render_pipeline(pipelines.shrink),
        cache.get_render_pipeline(pipelines.smooth),
    ) else {
        return;
    };
    let (world, camera) = view.into_inner();
    if !blurs.wanted.contains(&true) || blurs.camera != Some(camera.id()) {
        return;
    }
    let layout = cache.get_bind_group_layout(&pipelines.layout);
    let mut draw = |pipeline, from: &TextureView, to: &TextureView, direction: &Buffer| {
        let group = ctx.render_device().create_bind_group(
            "glass_blur",
            &layout,
            &BindGroupEntries::sequential((
                from,
                &pipelines.sampler,
                direction.as_entire_binding(),
            )),
        );
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("glass_blur"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations::default(),
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    };
    let world = world.main_texture_view();
    draw(shrink, world, small, &directions.0[0][0]);
    for (kind, [across, down]) in directions.0.iter().enumerate() {
        if let Some(picture) = ready(&blurs.pictures[kind]).filter(|_| blurs.wanted[kind]) {
            draw(smooth, small, rows, across);
            draw(smooth, rows, picture, down);
        }
    }
}

//! An app without a window, for the tests that look at what the GPU draws: it draws on a picture, which is read back.

use bevy::app::PluginsState;
use bevy::color::Color;
use bevy::pbr::AmbientLight;
use bevy::prelude::*;
use bevy::render::render_asset::{RenderAssetUsages, RenderAssets};
use bevy::render::render_resource::{
    BufferDescriptor, BufferUsages, Extent3d, ImageCopyBuffer, ImageDataLayout, Maintain, MapMode,
    TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::RenderApp;
use bevy::window::ExitCondition;

pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 256;

/// An app that draws what `materials` adds the means for, with the app's own shaders, and no window.
pub fn windowless(materials: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
            })
            .set(AssetPlugin {
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                ..default()
            })
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>(),
    )
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(AmbientLight {
        brightness: 0.0,
        ..default()
    })
    .insert_resource(Msaa::Off);
    materials(&mut app);
    while app.plugins_state() == PluginsState::Adding {
        bevy::tasks::tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    app
}

/// A picture to draw on.
pub fn canvas(app: &mut App) -> Handle<Image> {
    let mut image = Image::new_fill(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage = TextureUsages::RENDER_ATTACHMENT
        | TextureUsages::TEXTURE_BINDING
        | TextureUsages::COPY_SRC
        | TextureUsages::COPY_DST;
    app.world_mut().resource_mut::<Assets<Image>>().add(image)
}

/// What the GPU has drawn on it, four bytes a pixel.
fn read(app: &App, canvas: &Handle<Image>) -> Vec<u8> {
    let world = app.sub_app(RenderApp).world();
    let device = world.resource::<RenderDevice>();
    let texture = &world
        .resource::<RenderAssets<GpuImage>>()
        .get(canvas)
        .unwrap()
        .texture;
    // 512 pixels of four bytes are a multiple of the 256 a row must be.
    let size = u64::from(4 * WIDTH * HEIGHT);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        ImageCopyBuffer {
            buffer: &buffer,
            layout: ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * WIDTH),
                rows_per_image: None,
            },
        },
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    device.map_buffer(&slice, MapMode::Read, |done| done.unwrap());
    device.poll(Maintain::Wait);
    slice.get_mapped_range().to_vec()
}

/// Draw until something is seen: the shader is read and built on other threads.
pub fn drawn(app: &mut App, canvas: &Handle<Image>) -> Vec<u8> {
    let start = std::time::Instant::now();
    loop {
        app.update();
        let seen = read_if_there(app, canvas);
        if let Some(seen) = seen.filter(|s| s.chunks(4).any(|p| p[0] > 0)) {
            // Once more, with everything in.
            app.update();
            app.update();
            drop(seen);
            return read(app, canvas);
        }
        assert!(start.elapsed().as_secs() < 60, "nothing drawn in a minute");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn read_if_there(app: &App, canvas: &Handle<Image>) -> Option<Vec<u8>> {
    app.sub_app(RenderApp)
        .world()
        .resource::<RenderAssets<GpuImage>>()
        .get(canvas)?;
    Some(read(app, canvas))
}

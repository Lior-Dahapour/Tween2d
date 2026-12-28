//! The image textures on a real GPU: pixels and placement rows land where the pool put them.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use std::{thread, time::Duration};

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    render::pipelined_rendering::PipelinedRenderingPlugin,
    window::{ExitCondition, WindowPlugin},
};
use bevy_math::UVec2;
use bevy_render::{
    RenderApp,
    render_resource::{
        BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Extent3d, MapMode, Origin3d,
        PollType, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture,
        TextureAspect,
    },
    renderer::{RenderDevice, RenderQueue},
};
use tween2d_bevy::Tween2dRenderPlugin;
use tween2d_render::{GpuImageRect, GpuImages, GpuPlacementTable, GpuTextureArray};

/// Bevy 0.20 starts the GPU asynchronously: frames to wait for the texture array.
const STARTUP_FRAMES: usize = 500;

/// Bytes in one RGBA8 texel of the array.
const TEXEL: usize = 4;

/// Bytes in one table row: four `u32`s.
const ROW: usize = 16;

/// Texels kept around each image, as the pool does.
const PADDING: u32 = 2;

fn app_with_texture_array() -> App {
    let mut app = App::new();
    // no window: the test only needs the GPU; not pipelined: it reads the render world
    app.add_plugins((
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..WindowPlugin::default()
            })
            .disable::<PipelinedRenderingPlugin>(),
        Tween2dRenderPlugin::default(),
    ));
    app.finish();
    app.cleanup();
    for _ in 0..STARTUP_FRAMES {
        app.update();
        if app
            .sub_app(RenderApp)
            .world()
            .contains_resource::<GpuTextureArray>()
        {
            return app;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the GPU did not start");
}

/// Copies a `size` block at `origin` of `texture` back from the GPU, rows packed tight.
fn read_back(
    app: &App,
    texture: &Texture,
    texel_bytes: usize,
    origin: Origin3d,
    size: UVec2,
) -> Vec<u8> {
    let world = app.sub_app(RenderApp).world();
    let device = world.resource::<RenderDevice>();
    let row = size.x as usize * texel_bytes;
    let aligned_row = RenderDevice::align_copy_bytes_per_row(row);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("read_back"),
        size: (aligned_row * size.y as usize) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: None });
    encoder.copy_texture_to_buffer(
        TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row as u32),
                rows_per_image: Some(size.y),
            },
        },
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
    );
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(MapMode::Read, |result| result.expect("the buffer maps"));
    device
        .poll(PollType::wait_indefinitely())
        .expect("the GPU finishes the copy");
    let mapped = slice.get_mapped_range().expect("the buffer is mapped");
    mapped
        .chunks_exact(aligned_row)
        .flat_map(|aligned| &aligned[..row])
        .copied()
        .collect()
}

fn image(texels: &[u8]) -> Vec<u8> {
    texels.iter().flat_map(|&value| [value; TEXEL]).collect()
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn an_uploaded_image_lands_padded_where_the_pool_placed_it() {
    let mut app = app_with_texture_array();
    // not square, every texel different: a width and height swap anywhere shows
    let (a, b, c, d, e, f) = (10, 20, 30, 40, 50, 60);
    let mut images = app.world_mut().resource_mut::<GpuImages>();
    let slot = images
        .alloc(UVec2::new(3, 2), image(&[a, b, c, d, e, f]))
        .unwrap();
    let GpuImageRect { layer, min, size } = images.placement(slot).unwrap();
    // one frame to extract and write it, one more so the write has been submitted
    app.update();
    app.update();

    let corner = min - PADDING;
    let world = app.sub_app(RenderApp).world();
    let array = world.resource::<GpuTextureArray>().texture();
    let origin = Origin3d {
        x: corner.x,
        y: corner.y,
        z: layer,
    };
    let padded = read_back(&app, array, TEXEL, origin, size + 2 * PADDING);
    #[rustfmt::skip]
    let expected = image(&[
        a, a, a, b, c, c, c,
        a, a, a, b, c, c, c,
        a, a, a, b, c, c, c,
        d, d, d, e, f, f, f,
        d, d, d, e, f, f, f,
        d, d, d, e, f, f, f,
    ]);
    assert_eq!(padded, expected);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn each_image_s_row_lands_at_its_slot_in_the_table() {
    let mut app = app_with_texture_array();
    let mut images = app.world_mut().resource_mut::<GpuImages>();
    let placements: Vec<GpuImageRect> = [UVec2::new(3, 5), UVec2::new(40, 7), UVec2::new(1, 1)]
        .into_iter()
        .enumerate()
        .map(|(index, size)| {
            let pixels = vec![255; size.x as usize * size.y as usize * TEXEL];
            let slot = images.alloc(size, pixels).unwrap();
            assert_eq!(slot.index(), index, "a fresh pool hands out slots 0, 1, 2");
            images.placement(slot).unwrap()
        })
        .collect();
    app.update();
    app.update();

    // slots 0, 1, 2 are the first three texels of the first texel row
    let world = app.sub_app(RenderApp).world();
    let table = world.resource::<GpuPlacementTable>().texture();
    let bytes = read_back(&app, table, ROW, Origin3d::ZERO, UVec2::new(3, 1));
    let rows: Vec<GpuImageRect> = bytes
        .as_chunks::<ROW>()
        .0
        .iter()
        .map(|row| {
            let word = |i: usize| u32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
            // the shader's unpacking: x in the low 16 bits, y in the high 16
            let half = |w: u32| UVec2::new(w & 0xFFFF, w >> 16);
            assert_eq!(word(12), 0, "the spare word is zero");
            GpuImageRect {
                min: half(word(0)),
                size: half(word(4)),
                layer: word(8),
            }
        })
        .collect();
    assert_eq!(rows, placements);
}

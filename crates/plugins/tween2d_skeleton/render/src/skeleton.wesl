// Draws skeletons: moves each vertex by its bones and colors it from its image.
// The structs here match `SkeletonVertex`, `SlotRow`, `SkeletonRow` and `BoneMatrix` in Rust.

import bevy_sprite_render::mesh2d::view_bindings::view;

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;
@if(OKLAB_OUTPUT)
import bevy_render::color_operations::linear_rgb_to_oklab;

struct SlotRow {
    ticket: u32,
    image: u32,
    slot: u32,
    // a vec4f would make the row 32 bytes
    tint: array<f32, 4>,
}

struct SkeletonRow {
    first_bone: u32,
    first_visible: u32,
    z: f32,
}

@group(1) @binding(0) var<storage, read> rows: array<SlotRow>;
// by ticket
@group(1) @binding(1) var<storage, read> skeletons: array<SkeletonRow>;
@group(1) @binding(2) var<storage, read> bone_matrices: array<mat3x2f>;
// a bit per slot
@group(1) @binding(3) var<storage, read> visible_slots: array<u32>;
@group(1) @binding(4) var placements: texture_2d<u32>;
@group(1) @binding(5) var images: texture_2d_array<f32>;
@group(1) @binding(6) var image_sampler: sampler;

struct VertexInput {
    @location(0) position: vec2f,
    @location(1) uv: vec2f,
    @location(2) bones: vec4u,
    @location(3) weights: vec4f,
    @location(4) row: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) tint: vec4f,
}

@vertex
fn vertex(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let row = rows[in.row];
    let skeleton = skeletons[row.ticket];

    let bits = visible_slots[skeleton.first_visible + row.slot / 32u];
    if ((bits >> (row.slot % 32u)) & 1u) == 0u {
        // all of a hidden slot's vertices in one point: its triangles cover no pixel
        out.clip_position = vec4f(0.0, 0.0, 0.0, 1.0);
        return out;
    }

    let position = vec3f(in.position, 1.0);
    var world = vec2f(0.0);
    for (var i = 0u; i < 4u; i++) {
        world += in.weights[i] * (bone_matrices[skeleton.first_bone + in.bones[i]] * position);
    }

    // the image's place in the array: x in the low 16 bits, y in the high 16
    let table_width = textureDimensions(placements).x;
    let texel = vec2u(row.image % table_width, row.image / table_width);
    let place = textureLoad(placements, texel, 0);
    let corner = vec2f(vec2u(place.x & 0xffffu, place.x >> 16u));
    let size = vec2f(vec2u(place.y & 0xffffu, place.y >> 16u));

    // its real z, as Bevy's sprites: opaque meshes have written their depth before
    out.clip_position = view.clip_from_world * vec4f(world, skeleton.z, 1.0);
    out.uv = (corner + in.uv * size) / vec2f(textureDimensions(images));
    out.layer = place.z;
    out.tint = vec4f(row.tint[0], row.tint[1], row.tint[2], row.tint[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4f {
    var color = in.tint * textureSample(images, image_sampler, in.uv, in.layer);

    // the same as Bevy's sprites, so both look alike on every camera
@if(TONEMAP_IN_SHADER)
    color = tonemapping::tone_mapping(color, view.color_grading);
@if(SRGB_OUTPUT)
    color = vec4f(linear_to_srgb(color.rgb), color.a);
@if(OKLAB_OUTPUT)
    color = vec4f(linear_rgb_to_oklab(color.rgb), color.a);

    return color;
}

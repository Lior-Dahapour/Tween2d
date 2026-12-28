//! [`SkeletonPipeline`]: how the GPU draws skeletons.

use bevy_asset::{AssetServer, Handle};
use bevy_ecs::{
    resource::Resource,
    system::{Commands, Res},
};
use bevy_render::{
    mesh::{
        MeshAttributeCompressionFlags, MeshVertexBufferLayout, MeshVertexBufferLayouts,
        VertexBufferLayout,
    },
    render_resource::{
        BindGroupLayoutDescriptor, BindGroupLayoutEntries, PrimitiveState,
        RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
        SpecializedMeshPipeline, SpecializedRenderPipeline, TextureSampleType, VertexFormat,
        VertexStepMode,
        binding_types::{sampler, storage_buffer_read_only_sized, texture_2d, texture_2d_array},
    },
    renderer::RenderDevice,
};
use bevy_shader::Shader;
use bevy_sprite_render::{Mesh2dPipeline, Mesh2dPipelineKey};

/// How the GPU draws skeletons: the shader, the vertices it takes and what it reads.
#[derive(Resource, Clone)]
pub struct SkeletonPipeline {
    /// Bevy's own, for all that depends on the camera.
    mesh2d: Mesh2dPipeline,
    /// What the shader reads besides the camera.
    pub(crate) layout: BindGroupLayoutDescriptor,
    /// Nearest: pixel art stays sharp.
    // TODO: smooth images: chosen per image, and uploaded so their clear pixels don't darken edges
    pub(crate) sampler: Sampler,
    shader: Handle<Shader>,
}

impl core::fmt::Debug for SkeletonPipeline {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SkeletonPipeline")
            .field("layout", &self.layout)
            .field("shader", &self.shader)
            .finish_non_exhaustive()
    }
}

/// Adds the [`SkeletonPipeline`]; run it after Bevy's `init_mesh_2d_pipeline`.
pub fn init_skeleton_pipeline(
    mut commands: Commands,
    mesh2d: Res<Mesh2dPipeline>,
    server: Res<AssetServer>,
    device: Res<RenderDevice>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "tween2d_skeleton_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX,
            (
                // slot rows, skeleton rows, bone matrices, visible bits
                // TODO(webgl2): it has no storage buffers; Bevy's `GpuArrayBuffer` falls back to uniforms
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                // the placement table
                texture_2d(TextureSampleType::Uint),
                // the vertex shader asks for the images' size
                texture_2d_array(TextureSampleType::Float { filterable: true })
                    .visibility(ShaderStages::VERTEX_FRAGMENT),
                sampler(SamplerBindingType::Filtering).visibility(ShaderStages::FRAGMENT),
            ),
        ),
    );
    commands.insert_resource(SkeletonPipeline {
        mesh2d: mesh2d.clone(),
        layout,
        // wgpu's default is nearest, and stops at the edge
        sampler: device.create_sampler(&SamplerDescriptor {
            label: Some("tween2d_nearest"),
            ..SamplerDescriptor::default()
        }),
        shader: server.add(Shader::from_wesl(
            include_str!("skeleton.wesl"),
            "embedded://tween2d_skeleton_render/skeleton.wesl",
        )),
    });
}

impl SpecializedRenderPipeline for SkeletonPipeline {
    type Key = Mesh2dPipelineKey;

    /// `key` is the camera's, from Bevy's `ViewKeyCache`.
    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        // Bevy's pipeline for a see-through mesh without attributes; what isn't the camera's is
        // replaced below
        let no_attributes = MeshVertexBufferLayout::new(
            Vec::new(),
            VertexBufferLayout::default(),
            MeshAttributeCompressionFlags::empty(),
        );
        let no_attributes = MeshVertexBufferLayouts::default().insert(no_attributes);
        let mut pipeline = self
            .mesh2d
            .specialize(key | Mesh2dPipelineKey::BLEND_ALPHA, &no_attributes)
            .expect("only a missing attribute is an error, and none is asked for");

        pipeline.label = Some("tween2d_skeleton_pipeline".into());
        pipeline.layout = vec![self.mesh2d.view_layout.clone(), self.layout.clone()];
        // triangle lists, both sides: a mirrored bone turns its triangles around
        pipeline.primitive = PrimitiveState::default();
        pipeline.vertex.shader = self.shader.clone();
        pipeline.vertex.buffers = vec![vertex_layout()];
        let fragment = pipeline.fragment.as_mut().expect("Bevy's has one");
        fragment.shader = self.shader.clone();
        pipeline
    }
}

/// [`SkeletonVertex`](crate::SkeletonVertex)'s fields, in order.
fn vertex_layout() -> VertexBufferLayout {
    VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Vertex,
        [
            VertexFormat::Float32x2,
            VertexFormat::Float32x2,
            VertexFormat::Uint16x4,
            VertexFormat::Unorm16x4,
            VertexFormat::Uint32,
        ],
    )
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::mem::offset_of;

    use super::*;
    use crate::SkeletonVertex;

    #[test]
    fn the_gpu_finds_each_field_where_rust_puts_it() {
        let layout = vertex_layout();
        let offsets: Vec<_> = layout.attributes.iter().map(|field| field.offset).collect();
        let fields = [
            offset_of!(SkeletonVertex, position),
            offset_of!(SkeletonVertex, uv),
            offset_of!(SkeletonVertex, bones),
            offset_of!(SkeletonVertex, weights),
            offset_of!(SkeletonVertex, row),
        ];
        assert_eq!(offsets, fields.map(|offset| offset as u64));
        assert_eq!(layout.array_stride, size_of::<SkeletonVertex>() as u64);
    }
}

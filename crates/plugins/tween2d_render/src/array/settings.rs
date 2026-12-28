//! [`ImageArraySettings`]: the texture array's shape, set once when the app is built.

/// Layer side by default: wgpu's WebGL2 minimum for 2D textures, so every GPU takes it.
const DEFAULT_LAYER_SIZE: u32 = 2048;

/// Layers by default: 64 MB at 2048 × 2048 RGBA8.
const DEFAULT_LAYERS: u32 = 4;

/// The texture array's shape at startup, shared by the main world's pool and the render world's texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageArraySettings {
    /// Each layer's side, in texels.
    pub layer_size: u32,
    /// How many layers; at least 2.
    pub layers: u32,
}

impl Default for ImageArraySettings {
    fn default() -> Self {
        Self {
            layer_size: DEFAULT_LAYER_SIZE,
            layers: DEFAULT_LAYERS,
        }
    }
}

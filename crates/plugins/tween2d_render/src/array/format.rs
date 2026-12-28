//! The texel format of the texture array's layers.

use bevy_render::render_resource::TextureFormat;

/// The layers' format: 8 bits per channel, colours stored in sRGB.
pub(crate) const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

/// Bytes in one texel of [`FORMAT`].
pub(crate) const BYTES_PER_TEXEL: usize = 4;

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_per_texel_matches_the_format() {
        let bytes = FORMAT
            .block_copy_size(None)
            .expect("an uncompressed colour format");
        assert_eq!(bytes as usize, BYTES_PER_TEXEL);
    }
}

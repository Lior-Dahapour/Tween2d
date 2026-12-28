//! [`pad_into`]: surrounds an image with copies of its edge texels.

use bevy_math::UVec2;

use super::BYTES_PER_TEXEL;
use crate::pool::PADDING;

/// Writes `pixels` into `out` with [`PADDING`] texels on every side, each a copy of the nearest edge texel.
pub(crate) fn pad_into(pixels: &[u8], size: UVec2, out: &mut Vec<u8>) {
    let (width, padding) = (size.x as usize, PADDING as usize);
    let row_bytes = width * BYTES_PER_TEXEL;
    assert_eq!(
        pixels.len(),
        row_bytes * size.y as usize,
        "pixels match size"
    );

    out.clear();
    out.reserve((width + 2 * padding) * (size.y as usize + 2 * padding) * BYTES_PER_TEXEL);
    let rows = pixels.chunks_exact(row_bytes);
    let first = rows.clone().next().expect("an image has a row");
    let last = rows.clone().next_back().expect("an image has a row");
    let padded_rows = core::iter::repeat_n(first, padding)
        .chain(rows)
        .chain(core::iter::repeat_n(last, padding));
    for row in padded_rows {
        let (left, right) = (&row[..BYTES_PER_TEXEL], &row[row_bytes - BYTES_PER_TEXEL..]);
        for _ in 0..padding {
            out.extend_from_slice(left);
        }
        out.extend_from_slice(row);
        for _ in 0..padding {
            out.extend_from_slice(right);
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// One texel whose four bytes are all `value`.
    fn texel(value: u8) -> [u8; BYTES_PER_TEXEL] {
        [value; BYTES_PER_TEXEL]
    }

    fn image(texels: &[u8]) -> Vec<u8> {
        texels.iter().flat_map(|&value| texel(value)).collect()
    }

    #[test]
    fn edges_and_corners_repeat_outward() {
        assert_eq!(
            PADDING, 2,
            "the grid below is drawn for 2 texels of padding"
        );
        let (a, b, c, d) = (1, 2, 3, 4);
        let mut out = Vec::new();
        pad_into(&image(&[a, b, c, d]), UVec2::new(2, 2), &mut out);

        #[rustfmt::skip]
        let expected = image(&[
            a, a, a, b, b, b,
            a, a, a, b, b, b,
            a, a, a, b, b, b,
            c, c, c, d, d, d,
            c, c, c, d, d, d,
            c, c, c, d, d, d,
        ]);
        assert_eq!(out, expected);
    }

    #[test]
    fn a_wide_image_keeps_its_rows_and_columns() {
        assert_eq!(
            PADDING, 2,
            "the grid below is drawn for 2 texels of padding"
        );
        let (a, b, c, d, e, f) = (1, 2, 3, 4, 5, 6);
        let mut out = Vec::new();
        pad_into(&image(&[a, b, c, d, e, f]), UVec2::new(3, 2), &mut out);

        #[rustfmt::skip]
        let expected = image(&[
            a, a, a, b, c, c, c,
            a, a, a, b, c, c, c,
            a, a, a, b, c, c, c,
            d, d, d, e, f, f, f,
            d, d, d, e, f, f, f,
            d, d, d, e, f, f, f,
        ]);
        assert_eq!(out, expected);
    }

    #[test]
    fn a_reused_buffer_holds_only_the_new_image() {
        let mut out = Vec::new();
        pad_into(&image(&[9; 16]), UVec2::new(4, 4), &mut out);
        let capacity = out.capacity();

        pad_into(&image(&[5]), UVec2::new(1, 1), &mut out);
        assert_eq!(out, image(&[5; 25]));
        assert_eq!(out.capacity(), capacity, "no new allocation");
    }
}

//! [`SlotRow`]: what all vertices of one slot share.

use bevy_color::{ColorToComponents, LinearRgba};
use bytemuck::{Pod, Zeroable};
use tween2d_render::GpuImageSlot;
use tween2d_skeleton::SlotId;

use super::SkeletonTicket;

/// One slot of one skeleton as the GPU reads it; each of its vertices holds the row's number.
///
/// In WGSL the tint is an `array<f32, 4>`: a `vec4f` would start at byte 16 and make the row 32
/// bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SlotRow {
    /// Its skeleton's ticket: leads to its bones.
    pub ticket: SkeletonTicket,
    /// Its image's row in the placement table.
    pub image: u32,
    /// Its slot's index: leads to its visible bit.
    pub slot: u32,
    /// Linear red, green, blue and alpha, multiplied into the image; above 1 it glows with bloom.
    pub tint: [f32; 4],
}

impl SlotRow {
    /// The row of `slot`, which shows `image` tinted by `tint`; the allocator fills in the ticket.
    pub fn new(image: GpuImageSlot, slot: SlotId, tint: LinearRgba) -> Self {
        Self {
            ticket: SkeletonTicket::UNSET,
            image: u32::try_from(image.index()).expect("a slot's index is made from a u32"),
            slot: slot.index() as u32,
            tint: tint.to_f32_array(),
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_math::UVec2;
    use tween2d_core::Transform2d;
    use tween2d_render::{GpuImages, ImageArraySettings};
    use tween2d_skeleton::SkeletonTemplate;

    use super::*;

    #[test]
    fn a_row_is_28_bytes_in_the_order_the_shader_reads() {
        let mut images = GpuImages::new(ImageArraySettings::default());
        let mut image = || images.alloc(UVec2::ONE, vec![255; 4]).expect("fits");
        let (_first, second) = (image(), image());
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("cape", "hip", LinearRgba::WHITE)
            .add_slot("sword", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let sword = rig.find_slot("sword").expect("in the rig");
        let row = SlotRow::new(second, sword, LinearRgba::new(0.25, 0.5, 2.0, 0.75));

        let bytes: [u8; 28] = bytemuck::cast(row);
        let words = bytemuck::pod_read_unaligned::<[u32; 7]>(&bytes);
        assert_eq!(words[..3], [u32::MAX, 1, 2]);
        let tint = [words[3], words[4], words[5], words[6]].map(f32::from_bits);
        assert_eq!(tint, [0.25, 0.5, 2.0, 0.75]);
    }
}

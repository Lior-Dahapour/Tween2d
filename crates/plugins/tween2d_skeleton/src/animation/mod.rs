//! Animation: clips that move a skeleton's bones.

mod builder;
mod curve;
mod evaluator;
mod key_curve;
mod timeline;

pub use builder::{SkeletonCurveBuilder, SkeletonCurveError};
pub use curve::SkeletonCurve;
pub use key_curve::KeyCurve;

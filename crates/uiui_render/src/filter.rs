//! What a layer does to its picture, or to the picture behind it, before it is drawn.

use crate::color::ColorMatrix;
use crate::glass::GlassInputs;
use crate::layer::{Layer, SdfLayer};

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    /// Draws the backdrop as glass in the shape of a field.
    GlassBackground {
        inputs: Box<GlassInputs>,
        shape: SdfLayer,
    },
    /// Draws what is behind the layer through a colour matrix, as strong as the layer's own alpha.
    VibrantColorMatrix {
        matrix: ColorMatrix,
        clamp_limit: f32,
        preserves_hue: bool,
    },
    ColorMatrix(ColorMatrix),
    /// Moves pixels by `amount` points times the red and green of `map`, and masks with its blue.
    Displacement {
        amount: f64,
        map: Layer,
    },
    /// The lower half of two copies that fade into each other without letting the backdrop through.
    OpacityPair {
        amount: f64,
    },
    /// A Gaussian blur, its sigma in points.
    Blur {
        radius: f64,
    },
}

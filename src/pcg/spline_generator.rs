//! [`SplineGenerator`], a builder for the `splines` crate's splines.

use splines::{Interpolation, Key, Spline};

/// The key points of a curve and how to join them, which converts into a
/// [`Spline`].
pub struct SplineGenerator<'a> {
    /// The key points, each an input and the output the curve has there.
    points: &'a [(f32, f32)],
    /// How the curve runs between one key point and the next.
    interpolation: Interpolation<f32, f32>,
}

impl<'a> SplineGenerator<'a> {
    /// A curve through `points`, each an input and its output, joined by
    /// `interpolation`.
    pub fn new(points: &'a [(f32, f32)], interpolation: Interpolation<f32, f32>) -> Self {
        Self {
            points,
            interpolation,
        }
    }
}

/// Makes the spline, with one key per point.
impl<'a> From<SplineGenerator<'a>> for Spline<f32, f32> {
    fn from(value: SplineGenerator<'a>) -> Self {
        let keys = value
            .points
            .iter()
            .map(|&(t, v)| Key::new(t, v, value.interpolation));

        Spline::from_iter(keys)
    }
}

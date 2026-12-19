//! The world the game starts with, and that the terrain panel's Reset button
//! restores.

use splines::Interpolation;

use crate::pcg::{CaveThresholds, NoiseGenerator, SplineGenerator, WorldNoise};

/// The default world: its seeds, the parameters of its noises and its
/// splines.
///
/// Each height map's spline lists pairs of a noise value and the height it
/// stands for, in voxels. Sea level is at height 0.
///
/// The numbers are placeholders. They were set by eye, the splines before
/// the noise's scale was put right, and haven't been measured or tuned.
impl Default for WorldNoise {
    fn default() -> Self {
        Self {
            // The continents' share of the height, from -128 at the low end to
            // 96 at the high end. It is flat at 10 for noise values from 0.2
            // to 0.7, with a steep step on either side: up from -16 between
            // 0.1 and 0.2, and on up to 64 between 0.7 and 0.8.
            continents: (
                NoiseGenerator::new(1234)
                    .with_octaves(5)
                    .with_frequency(1.1)
                    .with_lacunarity(2.8)
                    .with_persistence(0.4),
                SplineGenerator::new(
                    &[
                        (-1.0, -128.0),
                        (-0.96, -96.0),
                        (-0.91, -80.0),
                        (-0.8, -64.0),
                        (-0.7, -60.0),
                        (-0.5, -50.0),
                        (-0.4, -40.0),
                        (-0.3, -36.0),
                        (-0.2, -30.0),
                        (-0.1, -26.0),
                        (0.0, -20.0),
                        (0.1, -16.0),
                        (0.2, 10.0),
                        (0.7, 10.0),
                        (0.8, 64.0),
                        (0.9, 80.0),
                        (1.0, 96.0),
                    ],
                    Interpolation::Linear,
                ),
            )
                .into(),
            // Erosion's share: it adds up to 48 voxels where the noise is low,
            // less as the noise rises, and takes away up to 48 where the
            // noise is highest.
            erosion: (
                NoiseGenerator::new(5678)
                    .with_octaves(3)
                    .with_frequency(0.5)
                    .with_lacunarity(2.0)
                    .with_persistence(0.3),
                SplineGenerator::new(
                    &[(-1.0, 48.0), (0.0, 36.0), (0.667, 6.0), (1.0, -48.01)],
                    Interpolation::Linear,
                ),
            )
                .into(),
            // The peaks and valleys' share: from 10 voxels down to 20 up.
            peaks_valleys: (
                NoiseGenerator::new(7890)
                    .with_octaves(4)
                    .with_frequency(0.3)
                    .with_lacunarity(2.0)
                    .with_persistence(0.5),
                SplineGenerator::new(
                    &[(-1.0, -10.0), (0.0, 10.0), (1.0, 20.0)],
                    Interpolation::Linear,
                ),
            )
                .into(),
            // Pairs of a peaks and valleys noise value and a squashing
            // factor: the ground keeps close to its height where that noise
            // is low, and is free to bulge and overhang where it is high.
            squashing_spline: SplineGenerator::new(
                &[(-1.0, 1.0), (0.0, 0.4), (1.0, 0.03)],
                Interpolation::Linear,
            )
            .into(),
            temperature: NoiseGenerator::new(2233)
                .with_octaves(1)
                .with_frequency(0.2)
                .into(),
            humidity: NoiseGenerator::new(4455)
                .with_octaves(2)
                .with_frequency(0.3)
                .into(),
            weirdness: NoiseGenerator::new(6677)
                .with_octaves(3)
                .with_frequency(0.8)
                .into(),
            density_a: NoiseGenerator::new(9876).into(),
            density_b: NoiseGenerator::new(5432).into(),
            density_c: NoiseGenerator::new(1111).into(),
            spaghetti_a: NoiseGenerator::new(31337).into(),
            spaghetti_b: NoiseGenerator::new(73313).into(),

            cave_thresholds: CaveThresholds::default(),
        }
    }
}

//! [`WorldNoise`], the terrain generator: its data here, and its parts in
//! the submodules.
//!
//! - `default` holds the world the game starts with.
//! - `generator_2d` makes a column's data.
//! - `generator_3d` makes a voxel.
//! - `ui` draws the generator in the terrain panel.

mod default;
mod generator_2d;
mod generator_3d;
mod ui;

use splines::Spline;

use crate::pcg::{BiomeMap, CaveNoise, CaveThresholds, HeightMap};

/// Every noise and curve the terrain is made from. With these and a
/// position, the generator needs nothing else.
///
/// The voxel world holds it behind an `Arc` in
/// [`TerrainWorld`](crate::voxel::TerrainWorld), and the chunk tasks only
/// read it. A change to the terrain is a new `WorldNoise` put in its place.
#[derive(Clone, Debug)]
pub struct WorldNoise {
    /// The broadest height map: where there is ocean, coast and high land.
    pub continents: HeightMap,
    /// The middle height map, which raises and lowers whole regions.
    pub erosion: HeightMap,
    /// The finest height map: hills and dips. Its noise also picks the
    /// column's squashing factor, through `squashing_spline`.
    pub peaks_valleys: HeightMap,

    /// Maps a value of the peaks and valleys noise to a
    /// [squashing factor](crate::pcg::ColumnData::squashing_factor): from 1
    /// where the noise is lowest to 0.03 where it is highest.
    pub squashing_spline: Spline<f32, f32>,

    /// Splits the world into hot, temperate and cold climates.
    pub temperature: BiomeMap,
    /// Splits each climate into dry and wet biomes.
    pub humidity: BiomeMap,
    /// Varies the biome within temperate climates, and picks each column's
    /// ores.
    pub weirdness: BiomeMap,

    /// The density of the terrain: it bends the surface away from the
    /// column's height offset.
    pub density_a: CaveNoise,
    /// The noise of the cheese test.
    pub density_b: CaveNoise,
    /// The noise the meatball test adds to the spaghetti noises.
    pub density_c: CaveNoise,

    /// The first of the two noises whose magnitudes the spaghetti and
    /// meatball tests read. Both tests pass where the noise is near zero.
    pub spaghetti_a: CaveNoise,
    /// The second of those two noises.
    pub spaghetti_b: CaveNoise,

    /// The cut-offs of the three cave tests.
    pub cave_thresholds: CaveThresholds,
}

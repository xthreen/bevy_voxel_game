//! Procedural terrain generation: what the voxel at any position is.
//!
//! [`WorldNoise`] holds every noise and curve the terrain is made from. It
//! makes a voxel in two steps, so that the work a whole column shares is
//! done once per column and not once per voxel:
//!
//! 1. [`Generator2D`] turns a column's `x` and `z` into its [`ColumnData`]:
//!    the height its surface sits around, how tightly the surface keeps to
//!    that height, and the materials its [`Biome`] gives it.
//! 2. [`Generator3D`] turns that and a position into a voxel. The voxel is
//!    solid where a 3D density noise outweighs its height above the column's
//!    surface height. Then come water below sea level, the layers of
//!    material under the surface, and caves.
//!
//! The generator is plain data and pure functions of position. It keeps no
//! state between voxels, so chunk tasks call it from any thread. Its only
//! tie to the rest of the game is that its parts draw their own rows in the
//! terrain panel, through [`InspectorUi`](crate::ui::InspectorUi).
//!
//! The design is derived from Henrik Kniberg's talks on how Minecraft
//! generates its terrain, including
//! [Reinventing Minecraft world generation](https://www.youtube.com/watch?v=ob3VwY4JyzE).
//! Its vocabulary comes from them: continents, erosion, peaks and valleys,
//! weirdness, the squashing factor, cheese and spaghetti caves.
//!
//! `docs/terrain-generation.md` walks through the whole pipeline with its
//! numbers.

mod biome;
mod biome_map;
mod block_material;
mod cave_noise;
mod cave_thresholds;
mod column_data;
mod height_map;
mod noise_generator;
mod spline_generator;
mod world_noise;

use bevy::math::IVec3;

pub use biome::Biome;
pub use biome_map::BiomeMap;
pub use block_material::BlockMaterial;
pub use cave_noise::CaveNoise;
pub use cave_thresholds::CaveThresholds;
pub use column_data::ColumnData;
pub use height_map::HeightMap;
pub use noise_generator::NoiseGenerator;
pub use spline_generator::SplineGenerator;
pub use world_noise::WorldNoise;

/// The highest voxel that can hold terrain. Everything above it is air.
pub const WORLD_MAX_Y: i32 = 255;
/// The lowest voxel that can hold terrain. Everything below it is lava, the
/// floor of the world.
pub const WORLD_MIN_Y: i32 = -255;

/// A 3D noise that can be sampled at a voxel position.
pub trait NoiseValue3D {
    /// The noise at the voxel `(x, y, z)`.
    ///
    /// The position is multiplied by `multiplier` before the noise is
    /// sampled, so `multiplier` sets the scale of the noise: the smaller it
    /// is, the more voxels each feature of the noise spans.
    fn get_value(&self, x: i32, y: i32, z: i32, multiplier: f32) -> f32;
}

/// A 2D noise that can be sampled at a column.
pub trait NoiseValue {
    /// The noise at the column `(x, z)`, whose position is multiplied by
    /// `multiplier` first, as in [`NoiseValue3D::get_value`].
    fn get_value(&self, x: i32, z: i32, multiplier: f32) -> f32;
}

/// A 2D noise that can be sampled at a column, within limits.
pub trait ClampedNoiseValue {
    /// The noise at the column `(x, z)`, kept between `min` and `max`. The
    /// position is multiplied by `multiplier` first, as in
    /// [`NoiseValue3D::get_value`].
    fn get_clamped_value(&self, x: i32, z: i32, multiplier: f32, min: f32, max: f32) -> f32;
}

/// A curve that maps one number to another, such as a noise value to a
/// height.
pub trait SplineSample {
    /// The curve's value at `x`. Past either end of the curve the value is
    /// that of the nearest end. `default` is returned only where the curve
    /// can't be sampled at all, as when it has no keys.
    fn clamped_sample(&self, x: f32, default: f32) -> f32;
}

/// Makes what all the voxels of a column share.
pub trait Generator2D<T> {
    /// The data of the column at `(x, z)`.
    fn generate_2d(&self, x: i32, z: i32) -> T;
}

/// Makes what is at a single voxel position.
pub trait Generator3D<T> {
    /// The value at `ipos`, given the data of the column that `ipos` is in.
    fn generate_3d(&self, column_data: &ColumnData, ipos: IVec3) -> T;
}

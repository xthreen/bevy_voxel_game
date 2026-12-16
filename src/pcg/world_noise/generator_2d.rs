//! The first step of generation: a column's data.

use crate::pcg::{
    Biome, ClampedNoiseValue, ColumnData, Generator2D, NoiseValue, SplineSample, WorldNoise,
    column_data::ColumnPalette,
};

/// Makes the data of a column from the 2D maps.
///
/// The height offset is the sum of what the three height maps add, each
/// read through its own spline. The peaks and valleys noise also picks the
/// squashing factor. Temperature, humidity and weirdness, with the height
/// offset, pick the biome, and the biome picks the palette.
///
/// Each map is sampled at its own scale, the multiplier in its call. With
/// the default frequencies, one cell of a map's first octave is about this
/// many voxels across: 3,600 for continents, 800 for erosion, 330 for peaks
/// and valleys, 7,500 for temperature, 5,000 for humidity and 3,800 for
/// weirdness.
impl Generator2D<ColumnData> for WorldNoise {
    fn generate_2d(&self, x: i32, z: i32) -> ColumnData {
        let continent_val = self.continents.get_value(x, z, 0.00025);

        let mut height_offset = self.continents.clamped_sample(continent_val, 0.0);

        let erosion_val = self.erosion.get_value(x, z, 0.0025);

        height_offset += self.erosion.clamped_sample(erosion_val, 0.0);

        let pv_val = self.peaks_valleys.get_value(x, z, 0.01);

        height_offset += self.peaks_valleys.clamped_sample(pv_val, 0.0);

        let squashing_factor = self.squashing_spline.clamped_sample(pv_val).unwrap_or(0.3);

        let temperature = self
            .temperature
            .get_clamped_value(x, z, 0.0006667, -1.0, 1.0);

        let humidity = self.humidity.get_clamped_value(x, z, 0.0006667, -1.0, 1.0);

        let weirdness = self.weirdness.get_clamped_value(x, z, 0.00033, -1.0, 1.0);

        let biome = Biome::get_biome(temperature, humidity, weirdness, height_offset);

        ColumnData {
            height_offset,
            squashing_factor,
            palette: ColumnPalette::from_biome(biome, weirdness),
        }
    }
}

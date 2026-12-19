//! [`HeightMap`], a 2D noise and the curve that turns it into height.

use bevy_egui::egui;
use noise::{HybridMulti, NoiseFn, Perlin, Seedable};
use splines::Spline;

use crate::{
    pcg::{NoiseGenerator, NoiseValue, SplineGenerator, SplineSample},
    ui::InspectorUi,
};

/// A 2D noise map and the spline that turns its values into heights.
///
/// The terrain's surface height is the sum of three of them, each at its own
/// scale: continents, erosion, and peaks and valleys.
#[derive(Clone, Debug)]
pub struct HeightMap {
    /// The noise itself. Its parameters are changed by making it again from
    /// a [`NoiseGenerator`], as the terrain panel does, and never by writing
    /// to its fields: see that type's conversion for why.
    pub noise: HybridMulti<Perlin>,
    /// Maps a value of the noise to the height this map adds, in voxels.
    ///
    /// A few noise values in a hundred fall past the ends of the spline,
    /// where the height stays at that of the end key.
    pub spline: Spline<f32, f32>,
}

impl HeightMap {
    /// A map over the noise that `noise` describes, with the curve that
    /// `spline` describes.
    pub fn new(noise: NoiseGenerator, spline: SplineGenerator) -> Self {
        Self {
            noise: noise.into(),
            spline: spline.into(),
        }
    }

    /// The noise at a point in the noise's own coordinates.
    fn get(&self, x: f64, z: f64) -> f32 {
        self.noise.get([x, z]) as f32
    }
}

impl From<(NoiseGenerator, SplineGenerator<'_>)> for HeightMap {
    fn from(value: (NoiseGenerator, SplineGenerator)) -> Self {
        Self::new(value.0, value.1)
    }
}

/// Rows for the seed and the four parameters of the noise. The spline has
/// no editor.
///
/// The rows edit a copy of the parameters, and a change makes the noise
/// again from them.
impl InspectorUi for HeightMap {
    fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut seed = self.noise.seed();
        let mut octaves = self.noise.octaves;
        let mut frequency = self.noise.frequency;
        let mut lacunarity = self.noise.lacunarity;
        let mut persistence = self.noise.persistence;

        let mut changed = false;
        egui::Grid::new(id.with("heightmap_grid"))
            .num_columns(2)
            .spacing([40.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label("Seed:");
                changed |= ui
                    .add(egui::DragValue::new(&mut seed).range(0..=NoiseGenerator::MAX_SEED))
                    .changed();
                ui.end_row();

                ui.label("Octaves:");
                changed |= ui
                    .add(egui::Slider::new(
                        &mut octaves,
                        1..=NoiseGenerator::MAX_OCTAVES,
                    ))
                    .changed();
                ui.end_row();

                ui.label("Frequency:");
                changed |= ui
                    .add(egui::Slider::new(&mut frequency, 0.0001..=2.0).logarithmic(true))
                    .changed();
                ui.end_row();

                ui.label("Lacunarity:");
                changed |= ui
                    .add(egui::Slider::new(&mut lacunarity, 1.0..=4.0))
                    .changed();
                ui.end_row();

                ui.label("Persistence:");
                changed |= ui
                    .add(egui::Slider::new(
                        &mut persistence,
                        NoiseGenerator::MIN_PERSISTENCE..=1.0,
                    ))
                    .changed();
                ui.end_row();
            });
        ui.separator();

        if changed {
            self.noise = NoiseGenerator::new(seed)
                .with_octaves(octaves)
                .with_frequency(frequency)
                .with_lacunarity(lacunarity)
                .with_persistence(persistence)
                .into();
        }
        changed
    }
}

impl NoiseValue for HeightMap {
    fn get_value(&self, x: i32, z: i32, multiplier: f32) -> f32 {
        self.get(x as f64 * multiplier as f64, z as f64 * multiplier as f64)
    }
}

impl SplineSample for HeightMap {
    fn clamped_sample(&self, x: f32, default: f32) -> f32 {
        self.spline.clamped_sample(x).unwrap_or(default)
    }
}

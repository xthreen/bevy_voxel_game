//! [`HeightMap`], a 2D noise and the curve that turns it into height.

use bevy_egui::egui;
use noise::{HybridMulti, NoiseFn, Perlin};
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
    /// The seed the noise was made with.
    ///
    /// The terrain panel edits this number, but nothing makes `noise` again
    /// from it, so an edit doesn't change the terrain yet.
    pub seed: u32,
    /// The noise itself. The terrain panel edits its octaves, frequency,
    /// lacunarity and persistence in place.
    pub noise: HybridMulti<Perlin>,
    /// Maps a value of the noise to the height this map adds, in voxels.
    ///
    /// The noise often goes past the ends of the spline, where the height
    /// stays at that of the end key: see
    /// [`NoiseGenerator`]'s conversion for why.
    pub spline: Spline<f32, f32>,
}

impl HeightMap {
    /// A map over the noise that `noise` describes, with the curve that
    /// `spline` describes.
    pub fn new(noise: NoiseGenerator, spline: SplineGenerator) -> Self {
        Self {
            seed: noise.seed(),
            noise: noise.into(),
            spline: spline.into(),
        }
    }

    /// The noise at a point in the noise's own coordinates.
    fn get(&self, x: f64, z: f64) -> f32 {
        self.noise.get([x, z]) as f32
    }

    /// Replaces the spline. Nothing calls it yet, hence the underscore.
    pub fn _set_spline(&mut self, spline: SplineGenerator) {
        self.spline = spline.into();
    }
}

impl From<(NoiseGenerator, SplineGenerator<'_>)> for HeightMap {
    fn from(value: (NoiseGenerator, SplineGenerator)) -> Self {
        Self::new(value.0, value.1)
    }
}

/// Rows for the seed and the four parameters of the noise. The spline has
/// no editor.
impl InspectorUi for HeightMap {
    fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut changed = false;
        egui::Grid::new(id.with("heightmap_grid"))
            .num_columns(2)
            .spacing([40.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label("Seed:");
                changed |= ui.add(egui::DragValue::new(&mut self.seed)).changed();
                ui.end_row();

                ui.label("Octaves:");
                changed |= ui
                    .add(egui::Slider::new(&mut self.noise.octaves, 1..=6))
                    .changed();
                ui.end_row();

                ui.label("Frequency:");
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.noise.frequency, 0.0001..=2.0)
                            .logarithmic(true),
                    )
                    .changed();
                ui.end_row();

                ui.label("Lacunarity:");
                changed |= ui
                    .add(egui::Slider::new(&mut self.noise.lacunarity, 1.0..=4.0))
                    .changed();
                ui.end_row();

                ui.label("Persistence:");
                changed |= ui
                    .add(egui::Slider::new(&mut self.noise.persistence, 0.0..=1.0))
                    .changed();
                ui.end_row();
            });
        ui.separator();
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

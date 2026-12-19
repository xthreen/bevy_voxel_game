//! [`BiomeMap`], a 2D noise that climate is read from.

use bevy_egui::egui;
use noise::{HybridMulti, NoiseFn, Perlin, Seedable};

use crate::{
    pcg::{ClampedNoiseValue, NoiseGenerator},
    ui::InspectorUi,
};

/// A 2D noise map that helps pick a column's biome. The world has three:
/// temperature, humidity and weirdness.
#[derive(Clone, Debug)]
pub struct BiomeMap {
    /// The noise itself. Its parameters are changed by making it again from
    /// a [`NoiseGenerator`], as the terrain panel does.
    pub noise: HybridMulti<Perlin>,
}

impl BiomeMap {
    /// A map over the noise that `noise` describes.
    pub fn new(noise: NoiseGenerator) -> Self {
        Self {
            noise: noise.into(),
        }
    }

    /// The noise at a point in the noise's own coordinates.
    fn get(&self, x: f64, z: f64) -> f32 {
        self.noise.get([x, z]) as f32
    }
}

impl From<NoiseGenerator> for BiomeMap {
    fn from(value: NoiseGenerator) -> Self {
        Self::new(value)
    }
}

/// Rows for the seed, the octaves and the frequency.
///
/// The rows edit a copy of the parameters, and a change makes the noise
/// again from them. The lacunarity and the persistence have no row and keep
/// their values.
impl InspectorUi for BiomeMap {
    fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut seed = self.noise.seed();
        let mut octaves = self.noise.octaves;
        let mut frequency = self.noise.frequency;

        let mut changed = false;
        egui::Grid::new(id.with("biomemap_grid"))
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
                    .add(egui::Slider::new(&mut frequency, 0.01..=1.0).logarithmic(true))
                    .changed();
                ui.end_row();
            });

        if changed {
            self.noise = NoiseGenerator::new(seed)
                .with_octaves(octaves)
                .with_frequency(frequency)
                .with_lacunarity(self.noise.lacunarity)
                .with_persistence(self.noise.persistence)
                .into();
        }
        changed
    }
}

impl ClampedNoiseValue for BiomeMap {
    fn get_clamped_value(&self, x: i32, z: i32, multiplier: f32, min: f32, max: f32) -> f32 {
        self.get(x as f64 * multiplier as f64, z as f64 * multiplier as f64)
            .clamp(min, max)
    }
}

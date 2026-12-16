//! [`CaveNoise`], a 3D noise for the terrain's density and its caves.

use bevy_egui::egui;
use noise::{NoiseFn, Perlin};

use crate::{
    pcg::{NoiseGenerator, NoiseValue3D},
    ui::InspectorUi,
};

/// A 3D Perlin noise of a single octave, with values from -1 to 1.
///
/// The world has five. One is the density that shapes the terrain, and the
/// other four cut caves and place ore, despite the type's name covering
/// them all.
#[derive(Clone, Debug)]
pub struct CaveNoise {
    /// The seed the noise was made with.
    ///
    /// The terrain panel edits this number, but nothing makes `noise` again
    /// from it, so an edit doesn't change the terrain yet.
    pub seed: u32,
    /// The noise itself.
    pub noise: Perlin,
}

impl CaveNoise {
    /// A noise with the seed of `noise`. Perlin noise takes no other
    /// parameter, so the rest of `noise` is ignored.
    pub fn new(noise: NoiseGenerator) -> Self {
        Self {
            seed: noise.seed(),
            noise: noise.into(),
        }
    }

    /// The noise at a point in the noise's own coordinates.
    fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        self.noise.get([x, y, z]) as f32
    }
}

impl From<NoiseGenerator> for CaveNoise {
    fn from(value: NoiseGenerator) -> Self {
        Self::new(value)
    }
}

/// A single row for the seed. Since editing the seed changes nothing yet,
/// neither does this inspector.
impl InspectorUi for CaveNoise {
    fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut changed = false;
        egui::Grid::new(id.with("cavenoise_grid"))
            .num_columns(2)
            .spacing([40.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label("Seed:");
                changed |= ui.add(egui::DragValue::new(&mut self.seed)).changed();
                ui.end_row();
            });

        changed
    }
}

impl NoiseValue3D for CaveNoise {
    fn get_value(&self, x: i32, y: i32, z: i32, multiplier: f32) -> f32 {
        self.get(
            x as f64 * multiplier as f64,
            y as f64 * multiplier as f64,
            z as f64 * multiplier as f64,
        )
    }
}

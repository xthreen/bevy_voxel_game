//! [`CaveThresholds`], the cut-offs of the cave tests.

use bevy_egui::egui;

use crate::ui::InspectorUi;

/// The cut-offs of the three cave tests that
/// [`Generator3D`](crate::pcg::Generator3D) runs on each voxel of terrain.
///
/// The tests are named after the shapes they are meant to cut. They are
/// experimental: what each one does and its cut-off are still being tuned.
/// The terrain panel shows the fields as the Cheese, Meatball and Spaghetti
/// thresholds.
#[derive(Clone, Copy, Debug)]
pub struct CaveThresholds {
    /// Cheese: the test passes where the `density_b` noise is above this.
    /// A voxel that passes it turns to ore, not air.
    pub a: f32,
    /// Meatballs: the test passes where the `density_c` noise plus the
    /// magnitude of each spaghetti noise is below this. It carves blobs of
    /// air.
    pub b: f32,
    /// Spaghetti: the test passes where the magnitudes of both spaghetti
    /// noises are below this. It carves thin tunnels of air.
    pub c: f32,
}

impl Default for CaveThresholds {
    fn default() -> Self {
        Self {
            a: 0.9813,
            b: -0.494321,
            c: 0.007654321,
        }
    }
}

/// A row for each threshold.
impl InspectorUi for CaveThresholds {
    fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut changed = false;
        egui::Grid::new(id.with("cave_thresholds_grid"))
            .num_columns(2)
            .spacing([40.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label("Cheese Threshold:");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.a).speed(0.001))
                    .changed();
                ui.end_row();

                ui.label("Meatball Threshold:");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.b).speed(0.001))
                    .changed();
                ui.end_row();

                ui.label("Spaghetti Threshold:");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.c).speed(0.001))
                    .changed();
                ui.end_row();
            });

        changed
    }
}

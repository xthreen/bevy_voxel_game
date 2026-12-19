//! The terrain panel: an egui window for tuning the terrain's noise while
//! the game runs.
//!
//! It shows whenever the menu is open. Edits go to a working copy of the
//! noise and change nothing in the world until Apply swaps the copy in and
//! regenerates the chunks. The working copy outlives the panel: closing the
//! menu and opening it again shows the same edits, still waiting. A line
//! under the buttons says whether any are.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_egui::{
    EguiContexts, EguiPrimaryContextPass,
    egui::{self, Ui},
};

use crate::{
    pcg::WorldNoise,
    ui::{DisplayUi, InspectorUi, MenuState, NavigateMenu},
    voxel::{ForceWorldRebuildEvent, TerrainWorld},
};

/// Draws the terrain panel, and opens and closes it with the menu.
pub struct TerrainConfigUiPlugin;

impl Plugin for TerrainConfigUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TerrainConfigUiResource>()
            .add_observer(menu_state_observer)
            .add_systems(EguiPrimaryContextPass, terrain_config_window_system);
    }
}

/// The state of the terrain panel.
#[derive(Resource)]
pub struct TerrainConfigUiResource {
    /// Whether the window shows. It follows the menu, and the window's own
    /// close button hides it until the menu next changes screen.
    pub open: bool,
    /// Whether the working copy has edits that aren't applied. It enables
    /// Apply and Revert, and the line under the buttons reports it.
    pub changed: bool,
    /// Whether the world still has its default noise. Reset is disabled
    /// while it does and there are no edits, since it would change nothing.
    pub default: bool,
}

impl Default for TerrainConfigUiResource {
    fn default() -> Self {
        Self {
            open: true,
            changed: false,
            default: true,
        }
    }
}

/// Shows the panel while a menu screen is open, and hides it when the menu
/// closes.
fn menu_state_observer(_on: On<NavigateMenu>, mut config: ResMut<TerrainConfigUiResource>) {
    match _on.event().0 {
        MenuState::Closed => {
            config.open = false;
        }
        _ => {
            config.open = true;
        }
    }
}

/// Draws the panel and acts on its buttons.
///
/// `pending` is the working copy of the noise: a clone of the world's,
/// taken when the panel has none, which the widgets edit. It is kept while
/// the panel is hidden, so unapplied edits last until a button deals with
/// them.
///
/// - Apply puts the working copy into [`TerrainWorld::noise`] and triggers
///   [`ForceWorldRebuildEvent`].
/// - Revert throws the unapplied edits away: the working copy goes back to
///   the world's noise, and the world isn't touched.
/// - Reset puts the default noise into the world, as Apply does with the
///   working copy.
///
/// Under the buttons, a line says whether there are unapplied edits. It is
/// what tells the player that edits made before the menu last closed are
/// still waiting.
fn terrain_config_window_system(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mut terrain: ResMut<TerrainWorld>,
    mut config: ResMut<TerrainConfigUiResource>,
    mut pending: Local<Option<WorldNoise>>,
) {
    if !config.open {
        return;
    }

    if pending.is_none() {
        *pending = Some((*terrain.noise).clone())
    }

    let new_noise = pending.as_mut().unwrap();

    let mut clear_pending: bool = false;

    let (mut open, mut changed, mut default) = (config.open, config.changed, config.default);

    egui::Window::new(new_noise.name())
        .open(&mut open)
        .title_bar(true)
        .resizable(false)
        .collapsible(false)
        .show(
            contexts.ctx_mut().expect("Context should be available."),
            |ui| {
                changed |= new_noise.ui(ui, ui.id().with("world_noise"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(changed, |ui: &mut Ui| {
                        if ui.button("Apply").clicked() {
                            terrain.noise = Arc::new(new_noise.clone());

                            commands.trigger(ForceWorldRebuildEvent);
                            changed = false;
                            default = false;
                            clear_pending = true;
                        }
                    });
                    ui.add_enabled_ui(changed, |ui: &mut Ui| {
                        if ui.button("Revert").clicked() {
                            changed = false;
                            clear_pending = true;
                        }
                    });
                    ui.add_enabled_ui(changed || !default, |ui: &mut Ui| {
                        if ui.button("Reset").clicked() {
                            terrain.noise = Arc::new(WorldNoise::default());
                            commands.trigger(ForceWorldRebuildEvent);
                            changed = false;
                            default = true;

                            clear_pending = true;
                        }
                    });
                });
                // After the buttons, so that it shows what they have just done.
                if changed {
                    ui.colored_label(ui.visuals().warn_fg_color, "Unapplied changes");
                } else {
                    ui.weak("No unapplied changes");
                }
            },
        );
    if clear_pending {
        *pending = None;
    }
    config.open = open;
    config.changed = changed;
    config.default = default;
}

//! The terrain panel: an egui window for tuning the terrain's noise while
//! the game runs.
//!
//! It shows whenever the menu is open. Edits go to a working copy of the
//! noise and change nothing in the world until Apply swaps the copy in and
//! regenerates the chunks.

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
    /// Apply.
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
/// taken when the panel has none, which the widgets edit.
///
/// - Apply puts the working copy into [`TerrainWorld::noise`] and triggers
///   [`ForceWorldRebuildEvent`].
/// - Reset does the same with the default noise.
/// - Escape, pressed while the panel shows, throws the unapplied edits
///   away.
fn terrain_config_window_system(
    mut commands: Commands,
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut terrain: ResMut<TerrainWorld>,
    mut config: ResMut<TerrainConfigUiResource>,
    mut pending: Local<Option<WorldNoise>>,
) {
    if keys.just_pressed(KeyCode::Escape) && config.open {
        *pending = Some((*terrain.noise).clone())
    }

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
            },
        );
    if clear_pending {
        *pending = None;
    }
    config.open = open;
    config.changed = changed;
    config.default = default;
}

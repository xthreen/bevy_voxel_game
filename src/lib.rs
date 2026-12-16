//! A voxel game built on Bevy and `bevy_voxel_world`. So far it is the
//! foundation of one: procedurally generated terrain, streamed around a free
//! camera, under a sky with a day cycle. Gameplay comes later.
//!
//! [`MainPlugin`] is the whole game as one plugin. It registers [`AppState`]
//! and the plugin of each module:
//!
//! - [`loading`] loads the fonts and textures, then moves the state to
//!   [`AppState::Ready`].
//! - [`voxel`] configures the voxel world and connects it to the terrain
//!   generator in [`pcg`], which has no plugin of its own.
//! - [`environment`] runs the sun, the day cycle and the fog colour.
//! - [`fly_controller`] spawns the camera and flies it.
//! - [`settings`] holds the player's settings, applies them and saves them.
//! - [`ui`] draws the menu, the terrain panel, the compass and the debug
//!   overlays.
//!
//! `docs/architecture.md` describes how the modules work together, and
//! `docs/terrain-generation.md` how the terrain is made.
//!
//! # Conventions
//!
//! One voxel is one world unit, and +Y is up. The compass and the sun agree
//! on the directions: north is +X, east +Z, south -X and west -Z. Sea level
//! is y = 0.

// Nearly everything in this crate is private, so its docs are built with
// `cargo doc --document-private-items`, where links to private items resolve.
#![allow(rustdoc::private_intra_doc_links)]

use bevy::{app::Plugin, prelude::*};

use crate::{
    environment::EnvironmentPlugin, fly_controller::FlyControllerPlugin,
    loading::AssetLoaderPlugin, settings::ConfigManagerPlugin, ui::UiPlugin, voxel::VoxelPlugin,
};

mod environment;
mod fly_controller;
mod loading;
mod pcg;
mod settings;
mod ui;
mod voxel;

/// The app's startup phase.
///
/// Systems that need the loaded assets wait for [`AppState::Ready`], and so do
/// the camera controls, the settings and the overlays. The voxel world, the
/// day cycle and the egui menu don't wait: terrain already streams in behind
/// the menu while the assets load.
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
enum AppState {
    /// The asset collections of [`loading`] are still loading.
    #[default]
    Loading,
    /// Every asset collection has loaded and is available as a resource.
    Ready,
}

/// The whole game as one plugin: [`AppState`] and the plugin of every module.
///
/// The app must also add Bevy's `DefaultPlugins` and `bevy_egui`'s
/// `EguiPlugin`, as `main.rs` does.
pub struct MainPlugin;

impl Plugin for MainPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().add_plugins((
            AssetLoaderPlugin,
            UiPlugin,
            VoxelPlugin,
            EnvironmentPlugin,
            FlyControllerPlugin,
            ConfigManagerPlugin,
        ));
    }
}

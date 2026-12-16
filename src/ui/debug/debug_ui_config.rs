//! [`DebugUiConfig`], the configuration the debug overlays share.

use core::time::Duration;

use bevy::{
    color::Color,
    ecs::{
        resource::Resource,
        system::{Res, ResMut},
    },
    text::{FontSource, TextFont},
    transform::components::{GlobalTransform, Transform},
    utils::default,
};

use crate::{
    fly_controller::{ControllerSpatialData, FlyController},
    ui::{OverlayColor, TextOptions},
};

/// How the debug overlays look, which of them show, and the camera data
/// they display.
///
/// The camera data is a copy of
/// [`ControllerSpatialData`], refreshed whenever that
/// resource changes. The copy is a leftover of an earlier design: the
/// overlays could read that resource themselves. Since each refresh writes
/// this config, the systems that run when the config changes also run on
/// every refresh, ten times a second.
#[derive(Resource, Clone)]
pub struct DebugUiConfig {
    /// The font and size of the text lines.
    pub text_config: TextFont,
    /// The colour of the text lines.
    pub text_color: Color,
    /// How long a text line stays before it is written again, in seconds.
    pub refresh_interval: f32,
    /// Whether the camera line shows. F1 toggles it.
    pub show_camera_data: bool,
    /// Whether the chunk line shows. F2 toggles it.
    pub show_chunk_data: bool,
    /// Whether the voxel line shows. F3 toggles it.
    pub show_voxel_data: bool,
    /// The camera's global transform, as of the last refresh.
    pub global_transform: GlobalTransform,
    /// The camera's local transform, as of the last refresh.
    pub transform: Transform,
    /// The camera's flight speed, as of the last refresh. Nothing reads
    /// this copy: the speed bar reads [`ControllerSpatialData`].
    pub speed: f32,
}

impl Default for DebugUiConfig {
    fn default() -> Self {
        Self {
            text_config: TextFont {
                font: FontSource::default(),
                font_size: TextOptions::DATA_TEXT_SIZE,
                ..default()
            },
            text_color: OverlayColor::GREEN,
            show_camera_data: false,
            show_chunk_data: false,
            show_voxel_data: false,
            refresh_interval: Duration::from_millis(100).as_secs_f32(),
            global_transform: GlobalTransform::IDENTITY,
            transform: Transform::IDENTITY,
            speed: FlyController::SPEED_INITIAL,
        }
    }
}

/// Copies the camera data from [`ControllerSpatialData`] into the config.
pub fn update_debug_ui_config_spatial_data(
    mut config: ResMut<DebugUiConfig>,
    spatial_data: Res<ControllerSpatialData>,
) {
    config.global_transform = spatial_data.global_transform;
    config.transform = spatial_data.transform;
    config.speed = spatial_data.speed;
}

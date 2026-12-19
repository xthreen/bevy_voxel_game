//! [`DebugUiConfig`], the configuration the debug overlays share.

use core::time::Duration;

use bevy::{
    color::Color,
    ecs::resource::Resource,
    text::{FontSource, TextFont},
    utils::default,
};

use crate::ui::{OverlayColor, TextOptions};

/// How the debug overlays look, and which of them show.
///
/// The camera data the overlays display isn't here. They read it from
/// [`ControllerSpatialData`](crate::fly_controller::ControllerSpatialData).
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
    /// Whether the outline around the camera's chunk shows. F4 toggles it.
    pub show_chunk_outline: bool,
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
            show_chunk_outline: false,
            refresh_interval: Duration::from_millis(100).as_secs_f32(),
        }
    }
}

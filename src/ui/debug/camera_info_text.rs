//! The camera line of the debug panel.

use bevy::prelude::*;

use crate::{fly_controller::ControllerSpatialData, ui::debug::debug_ui_config::DebugUiConfig};

/// Marks the camera line.
#[derive(Component)]
pub struct CameraInfoText;

/// Writes the camera line, once per refresh interval while it shows.
///
/// The line reads `Pos`, the camera's position; `Dist`, its horizontal
/// distance from the world's origin; and `Rot`, its yaw, pitch and roll in
/// radians. All three come from the camera snapshot.
pub fn update_camera_ui(
    query: Query<Entity, With<CameraInfoText>>,
    time: Res<Time>,
    config: Res<DebugUiConfig>,
    spatial_data: Res<ControllerSpatialData>,
    mut writer: TextUiWriter,
    mut elapsed: Local<f32>,
) {
    if !config.show_camera_data {
        return;
    }
    *elapsed += time.delta_secs();

    if *elapsed < config.refresh_interval {
        return;
    }
    *elapsed = 0.0;

    for entity in &query {
        let rot = spatial_data.transform.rotation.to_euler(EulerRot::YXZ);
        let position = spatial_data.transform.translation;
        let distance = (position.x.powf(2.) + position.z.powf(2.)).sqrt();
        *writer.text(entity, 1) = format!(
            "Pos: {:.2}, Dist: {:.2}, Rot: [{:.2}, {:.2}, {:.2}]",
            position, distance, rot.0, rot.1, rot.2
        );
    }
}

/// Restyles the camera line with the config's font and colour.
pub fn customize_camera_data(
    config: Res<DebugUiConfig>,
    query: Query<Entity, With<CameraInfoText>>,
    mut writer: TextUiWriter,
) {
    for entity in &query {
        writer.for_each_font(entity, |mut font| {
            *font = config.text_config.clone();
        });
        writer.for_each_color(entity, |mut color| color.0 = config.text_color);
    }
}

/// Shows or hides the camera line, as the config says. A hidden line takes
/// no room in the panel.
pub fn toggle_camera_data(
    config: Res<DebugUiConfig>,
    mut query: Query<&mut Node, With<CameraInfoText>>,
) {
    for mut node in &mut query {
        node.display = if config.show_camera_data {
            Display::Flex
        } else {
            Display::None
        }
    }
}

/// The camera line's bundle: its label, in the config's style.
#[derive(Bundle)]
pub struct CameraInfoTextNode(Text, TextColor, TextFont, CameraInfoText);

impl CameraInfoTextNode {
    /// The bundle, styled from `config`.
    pub fn setup(config: &Res<DebugUiConfig>) -> Self {
        Self(
            Text::new("Camera: "),
            TextColor(config.text_color),
            config.text_config.clone(),
            CameraInfoText,
        )
    }
}

/// The bundle of the span that holds the camera line's value.
#[derive(Bundle)]
pub struct CameraInfoTextSpanNode(TextSpan, TextColor, TextFont);

impl CameraInfoTextSpanNode {
    /// The bundle, styled from `config`.
    pub fn setup(config: &Res<DebugUiConfig>) -> Self {
        Self(
            TextSpan::default(),
            TextColor(config.text_color),
            config.text_config.clone(),
        )
    }
}

//! The panel that holds the debug text lines, and the keys that toggle the
//! overlays.

use bevy::prelude::*;

use crate::ui::{OverlayColor, debug::debug_ui_config::DebugUiConfig};

/// Marks the panel that holds the debug text lines.
#[derive(Component)]
pub struct DebugUiRoot;

/// The panel's bundle: a column of lines on a dark background, under the
/// performance readouts at the left edge of the window.
#[derive(Bundle)]
pub struct DebugUiNode(Node, BackgroundColor, DebugUiRoot);

impl Default for DebugUiNode {
    fn default() -> Self {
        Self(
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(128.0),
                left: Val::Px(10.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(OverlayColor::BG_COLOR),
            DebugUiRoot,
        )
    }
}

/// Hides the panel while none of its lines is switched on, so its
/// background doesn't show on its own.
pub fn toggle_debug_ui_root(
    config: Res<DebugUiConfig>,
    mut query: Query<&mut Visibility, With<DebugUiRoot>>,
) {
    for mut visibility in &mut query {
        *visibility = if config.show_voxel_data || config.show_chunk_data || config.show_camera_data
        {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Toggles the overlays with the function keys: F1 the camera line, F2 the
/// chunk line, F3 the voxel line and F4 the outline around the camera's
/// chunk.
pub fn debug_ui_toggle_actions(mut config: ResMut<DebugUiConfig>, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::F1) {
        config.show_camera_data = !config.show_camera_data;
    }
    if keys.just_pressed(KeyCode::F2) {
        config.show_chunk_data = !config.show_chunk_data;
    }
    if keys.just_pressed(KeyCode::F3) {
        config.show_voxel_data = !config.show_voxel_data;
    }
    if keys.just_pressed(KeyCode::F4) {
        config.show_chunk_outline = !config.show_chunk_outline;
    }
}

//! The chunk line of the debug panel.

use bevy::prelude::*;
use bevy_voxel_world::prelude::VoxelWorld;

use crate::{
    fly_controller::ControllerSpatialData, ui::debug::debug_ui_config::DebugUiConfig,
    voxel::TerrainWorld,
};

/// Marks the chunk line.
#[derive(Component)]
pub struct ChunkInfoText;

/// Writes the chunk line, once per refresh interval while it shows.
///
/// The line reads the chunk key of the camera's chunk, as its position in
/// level-0 chunks and its LOD level, then the world position of the chunk's
/// minimum corner. The camera's position comes from the camera snapshot. The
/// line keeps its last text while no chunk covers the camera.
pub fn update_chunk_data_text(
    voxel_world: VoxelWorld<TerrainWorld>,
    query: Query<Entity, With<ChunkInfoText>>,
    config: Res<DebugUiConfig>,
    spatial_data: Res<ControllerSpatialData>,
    time: Res<Time>,
    mut writer: TextUiWriter,
    mut elapsed: Local<f32>,
) {
    if !config.show_chunk_data {
        return;
    }
    *elapsed += time.delta_secs();

    if *elapsed < config.refresh_interval {
        return;
    }
    *elapsed = 0.0;

    // The finest spawned chunk covering the camera, at whatever LOD level it has.
    let camera_voxel = spatial_data.transform.translation.floor().as_ivec3();
    let Some(chunk_key) = voxel_world.chunk_at(camera_voxel) else {
        return;
    };
    let chunk_pos = chunk_key.position;
    let lod_level = chunk_key.lod_level;
    let chunk_world_pos = chunk_key.world_position();
    for entity in &query {
        *writer.text(entity, 1) = format!("{chunk_pos} L{lod_level}, {chunk_world_pos:.2}");
    }
}

/// Restyles the chunk line with the config's font and colour.
pub fn customize_chunk_data(
    config: Res<DebugUiConfig>,
    query: Query<Entity, With<ChunkInfoText>>,
    mut writer: TextUiWriter,
) {
    for entity in &query {
        writer.for_each_font(entity, |mut font| {
            *font = config.text_config.clone();
        });
        writer.for_each_color(entity, |mut color| color.0 = config.text_color);
    }
}

/// Shows or hides the chunk line, as the config says. A hidden line takes
/// no room in the panel.
pub fn toggle_chunk_data(
    config: Res<DebugUiConfig>,
    mut query: Query<&mut Node, With<ChunkInfoText>>,
) {
    for mut node in &mut query {
        node.display = if config.show_chunk_data {
            Display::Flex
        } else {
            Display::None
        }
    }
}

/// The chunk line's bundle: its label, in the config's style.
#[derive(Bundle)]
pub struct ChunkInfoTextNode(Text, TextColor, TextFont, ChunkInfoText);

impl ChunkInfoTextNode {
    /// The bundle, styled from `config`.
    pub fn setup(config: &Res<DebugUiConfig>) -> Self {
        Self(
            Text::new("Chunk: "),
            TextColor(config.text_color),
            config.text_config.clone(),
            ChunkInfoText,
        )
    }
}

/// The bundle of the span that holds the chunk line's value.
#[derive(Bundle)]
pub struct ChunkInfoTextSpanNode(TextSpan, TextColor, TextFont);

impl ChunkInfoTextSpanNode {
    /// The bundle, styled from `config`.
    pub fn setup(config: &Res<DebugUiConfig>) -> Self {
        Self(
            TextSpan::default(),
            TextColor(config.text_color),
            config.text_config.clone(),
        )
    }
}

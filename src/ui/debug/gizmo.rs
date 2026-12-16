//! The outline around the camera's chunk.

use bevy::prelude::*;
use bevy_voxel_world::prelude::{VoxelWorld, VoxelWorldCamera};

use crate::{
    ui::{OverlayColor, debug::debug_ui_config::DebugUiConfig},
    voxel::TerrainWorld,
};

/// Outlines the camera's chunk with a green wireframe cube.
///
/// A gizmo lasts one frame, so the cube is drawn every frame. The timer
/// only holds it back for the first refresh interval: it is never reset.
/// No key hides the outline.
pub fn update_current_chunk_gizmo(
    camera_query: Query<&Transform, With<VoxelWorldCamera<TerrainWorld>>>,
    voxel_world: VoxelWorld<TerrainWorld>,
    config: Res<DebugUiConfig>,
    time: Res<Time>,
    mut gizmos: Gizmos,
    mut elapsed: Local<f32>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < config.refresh_interval {
        return;
    }
    let Ok(transform) = camera_query.single() else {
        return;
    };
    // The finest spawned chunk covering the camera, at whatever LOD level it has.
    let Some(chunk_key) = voxel_world.chunk_at(transform.translation.floor().as_ivec3()) else {
        return;
    };
    // `cube` is centred on its transform, and spans the chunk's whole extent.
    gizmos.cube(
        Transform::from_translation(chunk_key.centre())
            .with_scale(Vec3::splat(chunk_key.voxel_extent() as f32)),
        OverlayColor::GREEN,
    );
}

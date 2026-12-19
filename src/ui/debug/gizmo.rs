//! The outline around the camera's chunk.

use bevy::prelude::*;
use bevy_voxel_world::prelude::{VoxelWorld, VoxelWorldCamera};

use crate::{
    ui::{OverlayColor, debug::debug_ui_config::DebugUiConfig},
    voxel::TerrainWorld,
};

/// Outlines the camera's chunk with a green wireframe cube, while the
/// outline is switched on.
///
/// A gizmo lasts one frame, so the cube is drawn every frame. It reads the
/// camera itself and not the camera snapshot, which would leave the outline
/// a moment behind as the camera crosses into the next chunk.
pub fn update_current_chunk_gizmo(
    camera_query: Query<&Transform, With<VoxelWorldCamera<TerrainWorld>>>,
    voxel_world: VoxelWorld<TerrainWorld>,
    config: Res<DebugUiConfig>,
    mut gizmos: Gizmos,
) {
    if !config.show_chunk_outline {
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

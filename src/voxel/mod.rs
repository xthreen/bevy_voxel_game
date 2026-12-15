mod get_voxel_fn;
mod terrain_world;

pub use terrain_world::TerrainWorld;

use bevy::prelude::*;
use bevy_voxel_world::prelude::*;

pub struct VoxelPlugin;

impl Plugin for VoxelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(VoxelWorldPlugin::with_config(TerrainWorld::default()))
            .add_observer(regenerate_voxel_world::<TerrainWorld>);
    }
}

#[derive(Event)]
pub struct ForceWorldRebuildEvent;

/// Regenerates every spawned chunk through the world's current voxel lookup,
/// so a change to the config's noise shows. Old meshes stay until the new
/// voxels publish.
fn regenerate_voxel_world<C: VoxelWorldConfig>(
    _on: On<ForceWorldRebuildEvent>,
    mut voxel_world: VoxelWorld<C>,
) {
    voxel_world.regenerate_chunks();
}

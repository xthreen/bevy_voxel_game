//! The voxel world: the game's configuration of `bevy_voxel_world`, and the
//! event that regenerates the world after its terrain noise changes.
//!
//! The library streams, meshes and draws the chunks. The game's part is
//! [`TerrainWorld`], which tells it how far to stream, at which LOD level,
//! and what each voxel is. That last answer comes from the terrain generator
//! in [`crate::pcg`], through the voxel lookup that `get_voxel_fn` builds
//! for each chunk.

mod get_voxel_fn;
mod terrain_world;

pub use terrain_world::TerrainWorld;

use bevy::prelude::*;
use bevy_voxel_world::prelude::*;

/// Adds `bevy_voxel_world` with a default [`TerrainWorld`] as its
/// configuration, and the observer of [`ForceWorldRebuildEvent`].
pub struct VoxelPlugin;

impl Plugin for VoxelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(VoxelWorldPlugin::with_config(TerrainWorld::default()))
            .add_observer(regenerate_voxel_world::<TerrainWorld>);
    }
}

/// Asks for every spawned chunk to be regenerated.
///
/// Trigger it after replacing [`TerrainWorld::noise`]. Chunks that spawn
/// later use the new noise anyway, but those already spawned keep the
/// terrain of the old noise until they regenerate.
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

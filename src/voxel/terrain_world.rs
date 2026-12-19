//! [`TerrainWorld`], the game's `VoxelWorldConfig`: how far chunks spawn,
//! which LOD level each one gets, where the textures are and how a chunk's
//! voxels are looked up.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_voxel_world::{
    custom_meshing::CHUNK_SIZE_F,
    prelude::{
        ChunkDespawnStrategy, ChunkKey, FillHint, LodLevel, VoxelLookupDelegate, VoxelWorldConfig,
        WorldVoxel,
    },
};

use crate::{
    pcg::{BlockMaterial, WORLD_MAX_Y, WORLD_MIN_Y, WorldNoise},
    voxel::get_voxel_fn::get_voxel_fn,
};

/// The voxel world's configuration resource, which also holds the terrain's
/// noise.
///
/// `bevy_voxel_world` asks it how to stream chunks and, through
/// [`voxel_lookup_delegate`](VoxelWorldConfig::voxel_lookup_delegate), for
/// the voxel lookup of each chunk it generates. The type also names the
/// world: the camera's `VoxelWorldCamera<TerrainWorld>` and the
/// `VoxelWorld<TerrainWorld>` system param refer to this world by it.
#[derive(Resource, Clone)]
pub struct TerrainWorld {
    /// The parameters of the terrain generator.
    ///
    /// Each chunk's voxel lookup keeps the noise it was made with. To change
    /// the terrain, put a new `Arc` here and trigger
    /// [`ForceWorldRebuildEvent`](crate::voxel::ForceWorldRebuildEvent), as
    /// the terrain panel does.
    pub noise: Arc<WorldNoise>,
}

impl Default for TerrainWorld {
    fn default() -> Self {
        let noise = WorldNoise::default();
        Self {
            noise: Arc::new(noise),
        }
    }
}

impl VoxelWorldConfig for TerrainWorld {
    type MaterialIndex = BlockMaterial;
    type ChunkUserBundle = ();

    /// Chunks in view spawn up to 16 level-0 chunks from the camera, which is
    /// 512 voxels. [`chunk_lod`](Self::chunk_lod) ends its coarsest ring
    /// there.
    fn spawning_distance(&self) -> u32 {
        16
    }

    /// The protected radius: chunks within 4 chunks of the camera spawn
    /// whether or not they are in view, and are never retired.
    fn min_despawn_distance(&self) -> u32 {
        4
    }

    /// Chunks behind the camera stay spawned, so turning around does not
    /// regenerate them; only distance despawns a chunk.
    fn chunk_despawn_strategy(&self) -> ChunkDespawnStrategy {
        ChunkDespawnStrategy::FarAway
    }

    /// Makes the voxel lookup of each chunk a chunk task generates.
    ///
    /// A chunk whose previous data was one solid voxel throughout keeps that
    /// voxel without sampling any noise. Every other chunk gets
    /// [`get_voxel_fn`] over the noise the world holds at that moment. A
    /// chunk that regenerates is given no previous data, so it always
    /// samples the noise.
    fn voxel_lookup_delegate(&self) -> VoxelLookupDelegate<Self::MaterialIndex> {
        let noise = Arc::clone(&self.noise);
        Box::new(move |chunk_pos, lod_level, previous| {
            let mut uniform_voxel = None;

            if let Some(prev_data) = &previous
                && prev_data.is_full()
                && prev_data.voxels_arc().is_none()
            {
                uniform_voxel = Some(prev_data.get_voxel(UVec3::ZERO));
            }
            if let Some(uniform) = uniform_voxel {
                return Box::new(move |_, _| uniform);
            }

            get_voxel_fn(Arc::clone(&noise), chunk_pos, lod_level)
        })
    }

    /// Each material's tiles in the texture atlas, from
    /// [`BlockMaterial::get_texture_index_map`].
    fn texture_index_mapper(&self) -> Arc<dyn Fn(Self::MaterialIndex) -> [u32; 3] + Send + Sync> {
        Arc::new(BlockMaterial::get_texture_index_map)
    }

    /// The texture atlas and its number of tiles: 21 square tiles stacked in
    /// one column.
    fn voxel_texture(&self) -> Option<(String, u32)> {
        Some(("textures/voxel_atlas.png".into(), 21))
    }

    /// The LOD level of the chunk at `chunk_position`, in level-0 chunks. A
    /// chunk at level L spans `CHUNK_SIZE << L` voxels and, with the default
    /// data and meshing shapes, samples the terrain every `1 << L` voxels.
    ///
    /// The level steps up in rings around the camera's chunk: level 0 within
    /// 8 chunks, 1 within 12, 2 within 14 and 3 out to the spawning distance
    /// of 16. Levels 4 and 5 lie past the spawning distance, so no chunk
    /// gets them unless that distance grows.
    fn chunk_lod(
        &self,
        chunk_position: IVec3,
        _previous_lod: Option<LodLevel>,
        camera_position: Vec3,
    ) -> LodLevel {
        let camera_chunk = (camera_position / CHUNK_SIZE_F).floor().as_ivec3();
        // Squared, like the ring radii it is compared with.
        let distance = chunk_position.distance_squared(camera_chunk);

        if distance < 8 * 8 {
            0
        } else if distance < 12 * 12 {
            1
        } else if distance < 14 * 14 {
            2
        } else if distance <= 16 * 16 {
            // Up to and including the spawning distance, so the edge stays at
            // level 3: a level-4 chunk there would span 512 voxels, and it
            // would pop in and out as the camera crosses a single chunk.
            3
        } else if distance < 24 * 24 {
            4
        } else {
            5
        }
    }

    /// Chunks wholly outside the terrain's height range hold one voxel
    /// throughout: air above it, and the lava of the world's floor below it.
    /// The streaming policy passes through the first and stops at the
    /// second, and generates neither.
    fn chunk_fill_hint(&self, key: ChunkKey) -> FillHint<Self::MaterialIndex> {
        let min_y = key.min_voxel().y;
        let max_y = min_y + key.voxel_extent() - 1;
        if min_y > WORLD_MAX_Y {
            FillHint::Uniform(WorldVoxel::Air)
        } else if max_y < WORLD_MIN_Y {
            FillHint::Uniform(WorldVoxel::Solid(BlockMaterial::Lava))
        } else {
            FillHint::Unknown
        }
    }

    /// Chunk entities aren't children of the world's root entity. With this
    /// many chunks streaming in and out, Bevy's transform propagation would
    /// walk the whole hierarchy on every spawn and despawn.
    fn attach_chunks_to_root(&self) -> bool {
        false
    }
}

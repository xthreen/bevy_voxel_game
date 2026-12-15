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
    pcg::{BlockMaterial, WorldNoise},
    voxel::get_voxel_fn::{WORLD_MAX_Y, WORLD_MIN_Y, get_voxel_fn},
};

#[derive(Resource, Clone)]
pub struct TerrainWorld {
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

    fn spawning_distance(&self) -> u32 {
        16
    }

    fn min_despawn_distance(&self) -> u32 {
        4
    }

    /// Chunks behind the camera stay spawned, so turning around does not
    /// regenerate them; only distance despawns a chunk.
    fn chunk_despawn_strategy(&self) -> ChunkDespawnStrategy {
        ChunkDespawnStrategy::FarAway
    }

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

            let noise = Arc::clone(&noise);
            get_voxel_fn(noise.into(), chunk_pos, lod_level)
        })
    }

    fn texture_index_mapper(&self) -> Arc<dyn Fn(Self::MaterialIndex) -> [u32; 3] + Send + Sync> {
        Arc::new(BlockMaterial::get_texture_index_map)
    }

    fn voxel_texture(&self) -> Option<(String, u32)> {
        Some(("textures/voxel_atlas.png".into(), 21))
    }

    /// The LOD level of the chunk at `chunk_position`, in level-0 chunks. A
    /// chunk at level L spans `CHUNK_SIZE << L` voxels and, with the default
    /// data and meshing shapes, samples the terrain every `1 << L` voxels.
    fn chunk_lod(
        &self,
        chunk_position: IVec3,
        _previous_lod: Option<LodLevel>,
        camera_position: Vec3,
    ) -> LodLevel {
        let camera_chunk = (camera_position / CHUNK_SIZE_F).floor().as_ivec3();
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

    /// Chunks wholly outside the terrain's height range hold only air, so the
    /// streaming policy can pass through them without generating them.
    fn chunk_fill_hint(&self, key: ChunkKey) -> FillHint<Self::MaterialIndex> {
        let min_y = key.min_voxel().y;
        let max_y = min_y + key.voxel_extent() - 1;
        if min_y > WORLD_MAX_Y || max_y < WORLD_MIN_Y {
            FillHint::Uniform(WorldVoxel::Air)
        } else {
            FillHint::Unknown
        }
    }

    fn attach_chunks_to_root(&self) -> bool {
        false
    }
}

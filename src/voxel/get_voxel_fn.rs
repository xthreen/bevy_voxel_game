//! Builds the voxel lookup of one chunk: the closure a chunk task calls for
//! every voxel it samples.
//!
//! The lookup is where the voxel world meets the terrain generator. It keeps
//! the generator to the voxels a chunk actually needs, and makes each
//! column's data once however many of the column's voxels are asked for.

use arc_swap::ArcSwap;

use bevy::math::IVec3;
use bevy_voxel_world::{
    custom_meshing::{CHUNK_SIZE_I, CHUNK_SIZE_U},
    prelude::{LodLevel, WorldVoxel},
};

use crate::pcg::{BlockMaterial, Generator2D, Generator3D, WorldNoise};

/// Voxels above this height are air.
pub const WORLD_MAX_Y: i32 = 255;
/// Voxels below this height are air.
///
/// The generator has a lava floor for these heights, which is the intended
/// bottom of the world. It doesn't show yet: the lookup returns air here
/// before it asks the generator, and the world's fill hint calls the chunks
/// below this height air as well.
pub const WORLD_MIN_Y: i32 = -255;

/// The side of the column cache: a chunk's columns plus a padding column on
/// each side.
const COLUMN_CACHE_SIDE: usize = CHUNK_SIZE_U as usize + 2;

/// A chunk's voxel lookup. Given a voxel's position and the voxel the chunk
/// held there before, if it held one, it returns the voxel at that position.
pub type VoxelBox = Box<
    dyn FnMut(IVec3, Option<WorldVoxel<BlockMaterial>>) -> WorldVoxel<BlockMaterial> + Send + Sync,
>;

/// The voxel lookup of the chunk whose minimum corner is `chunk_pos`, in
/// level-0 chunks, at LOD level `lod_level`.
///
/// A chunk at level L spans `CHUNK_SIZE << L` voxels and is sampled every
/// `1 << L` voxels, from one sample before the chunk to one past it. Its
/// sampled columns, padding included, map onto the column cache by shifting
/// their local coordinates down by L and up by one. This relies on the default
/// chunk data shape, whose sample spacing is exactly `1 << L`.
///
/// For each position the lookup answers, in this order:
///
/// 1. The voxel the chunk already had there, if it had one, so a chunk task
///    that runs again without regenerating samples no noise.
/// 2. `Unset` in the padding of a chunk above level 0, and at any column
///    outside the sampled range.
/// 3. Air above [`WORLD_MAX_Y`] and below [`WORLD_MIN_Y`].
/// 4. The generator's voxel, from the column's cached
///    [`ColumnData`](crate::pcg::ColumnData).
///
/// The lookup reads `noise_container` once, when it is built, and keeps that
/// noise for its whole life. The `ArcSwap` is a leftover: nothing swaps it,
/// and a plain `Arc` would do the same.
pub fn get_voxel_fn(
    noise_container: ArcSwap<WorldNoise>,
    chunk_pos: IVec3,
    lod_level: LodLevel,
) -> VoxelBox {
    let extent = CHUNK_SIZE_I << lod_level;
    let chunk_min = chunk_pos * CHUNK_SIZE_I;
    let chunk_max = chunk_min + IVec3::splat(extent);
    // Above level 0 the padding stays unset, so the chunk draws skirt walls on
    // every side. Level 0 gets real terrain in its padding.
    let skirt_enabled = lod_level > 0;
    // The local x and z of the sampled columns, padding included.
    let columns = -(1 << lod_level)..=extent;

    let noise = noise_container.load();

    // One slot per sampled column, filled the first time the column is asked
    // for.
    let mut column_data_cache = [None; COLUMN_CACHE_SIDE * COLUMN_CACHE_SIDE];

    Box::new(move |pos: IVec3, previous| {
        if let Some(voxel) = previous
            && !voxel.is_unset()
        {
            return voxel;
        }

        let local_x = pos.x - chunk_min.x;
        let local_z = pos.z - chunk_min.z;
        let is_sampled_column = columns.contains(&local_x) && columns.contains(&local_z);
        if skirt_enabled {
            let outside = !(chunk_min.x..chunk_max.x).contains(&pos.x)
                || !(chunk_min.y..chunk_max.y).contains(&pos.y)
                || !(chunk_min.z..chunk_max.z).contains(&pos.z);
            if outside {
                return WorldVoxel::Unset;
            }
        }
        if !is_sampled_column {
            return WorldVoxel::Unset;
        }
        if pos.y > WORLD_MAX_Y {
            return WorldVoxel::Air;
        }
        if pos.y < WORLD_MIN_Y {
            return WorldVoxel::Air;
        }

        let column_x = ((local_x >> lod_level) + 1) as usize;
        let column_z = ((local_z >> lod_level) + 1) as usize;
        let index = column_x + column_z * COLUMN_CACHE_SIDE;
        let column_data = match column_data_cache[index] {
            Some(data) => data,
            None => {
                let data = noise.generate_2d(pos.x, pos.z);
                column_data_cache[index] = Some(data);
                data
            }
        };

        noise.generate_3d(&column_data, pos)
    })
}

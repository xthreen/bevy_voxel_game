//! The second step of generation: the voxel at a position.

use bevy_voxel_world::prelude::WorldVoxel;

use crate::pcg::{
    BlockMaterial, ColumnData, Generator3D, NoiseValue3D, WORLD_MAX_Y, WORLD_MIN_Y, WorldNoise,
};

/// Makes the voxel at a position from its column's data and the 3D noises.
///
/// # Solid or not
///
/// A voxel's density is the `density_a` noise, minus its height above the
/// column's height offset times the column's squashing factor. The voxel is
/// solid where the density is above zero. So the ground lies around the
/// height offset, and the noise bends it up and down by more voxels the
/// lower the squashing factor is.
///
/// # Material
///
/// A voxel that isn't solid is air at y = 0 and above, and water below.
/// Water is a solid voxel like any other. Its top layer, at y = -1, takes
/// the palette's water surface.
///
/// A solid voxel takes its material from its density, which stands in for
/// its depth under the ground: the palette's surface below a density of 1,
/// its subsurface below 10, and stone from there down. The density grows by
/// about the squashing factor with each voxel of depth, so these layers are
/// thicker where the factor is low.
///
/// # Caves and ore
///
/// The three cave tests of [`CaveThresholds`](crate::pcg::CaveThresholds)
/// then run on ground at or below one voxel above the column's height
/// offset. Water is never carved. This part is experimental: what each test
/// does and its cut-off are still being tuned.
///
/// - Spaghetti, or meatballs without cheese, makes the voxel air, below sea
///   level too.
/// - Cheese alone makes it the palette's first ore.
/// - Cheese and meatballs together, without spaghetti, make it the second
///   ore.
///
/// # The edges of the world
///
/// Terrain exists from [`WORLD_MIN_Y`] to [`WORLD_MAX_Y`]. Every voxel below
/// that is lava, the floor of the world, and every voxel above it is air.
/// The lava shows wherever a cave reaches the bottom of the terrain.
impl Generator3D<WorldVoxel<BlockMaterial>> for WorldNoise {
    fn generate_3d(
        &self,
        column_data: &ColumnData,
        ipos: bevy::math::IVec3,
    ) -> WorldVoxel<BlockMaterial> {
        if ipos.y < WORLD_MIN_Y {
            return WorldVoxel::Solid(BlockMaterial::Lava);
        }
        if ipos.y > WORLD_MAX_Y {
            return WorldVoxel::Air;
        }

        let pos = ipos.as_vec3();

        let base_density = self.density_a.get_value(ipos.x, ipos.y, ipos.z, 0.01);

        let height_gradient = (pos.y - column_data.height_offset) * column_data.squashing_factor;

        let final_density = base_density - height_gradient;

        let is_solid = final_density > 0.0;
        let is_underwater = ipos.y < 0;

        if !is_solid && !is_underwater {
            return WorldVoxel::Air;
        }

        // The density again: it stands in for a depth in voxels.
        let depth_below_surface = base_density - height_gradient;

        let mut voxel = if is_solid {
            if depth_below_surface < 1.0 {
                WorldVoxel::Solid(column_data.palette.surface)
            } else if depth_below_surface < 10.0 {
                WorldVoxel::Solid(column_data.palette.subsurface)
            } else {
                WorldVoxel::Solid(BlockMaterial::Stone)
            }
        } else if ipos.y == -1 {
            WorldVoxel::Solid(column_data.palette.water_surface)
        } else {
            WorldVoxel::Solid(BlockMaterial::Water)
        };

        // Ground of any layer can be carved, and water can't.
        let is_carvable = voxel == WorldVoxel::Solid(BlockMaterial::Stone)
            || voxel == WorldVoxel::Solid(column_data.palette.subsurface)
            || voxel == WorldVoxel::Solid(column_data.palette.surface);

        let cave_density = self
            .density_b
            .get_value(ipos.x, ipos.y, ipos.z, 0.030_303_031);

        let cave_warp = self
            .density_c
            .get_value(ipos.x, ipos.y, ipos.z, 0.030_303_031);

        let spaghetti_a_val = self
            .spaghetti_a
            .get_value(ipos.x, ipos.y, ipos.z, 0.0025)
            .abs();

        let spaghetti_b_val = self
            .spaghetti_b
            .get_value(ipos.x, ipos.y, ipos.z, 0.0025)
            .abs();

        if is_carvable && pos.y <= column_data.height_offset + 1.0 {
            let cheese = cave_density > self.cave_thresholds.a;
            let meatballs = (cave_warp + spaghetti_a_val < self.cave_thresholds.b)
                && (cave_warp + spaghetti_b_val < self.cave_thresholds.b);
            let spaghetti = spaghetti_a_val < self.cave_thresholds.c
                && spaghetti_b_val < self.cave_thresholds.c;

            if cheese || meatballs || spaghetti {
                voxel = if cheese && !meatballs && !spaghetti {
                    WorldVoxel::Solid(column_data.palette.ore_a)
                } else if cheese && meatballs && !spaghetti {
                    WorldVoxel::Solid(column_data.palette.ore_b)
                } else {
                    WorldVoxel::Air
                };
            }
        }

        voxel
    }
}

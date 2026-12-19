//! [`ColumnData`], what the voxels of one column share.

use crate::pcg::{Biome, BlockMaterial};

/// What every voxel of a column shares. [`Generator2D`](crate::pcg::Generator2D)
/// makes it once per column, and [`Generator3D`](crate::pcg::Generator3D)
/// reads it for each voxel.
#[derive(Clone, Copy, Debug)]
pub struct ColumnData {
    /// The height the column's surface sits around, in voxels. With no
    /// density noise, the surface would be exactly here.
    pub height_offset: f32,
    /// How fast a voxel's density falls with each voxel of height.
    ///
    /// The density noise can move the surface from the height offset by at
    /// most one over this factor, in voxels. At 1 the surface keeps within a
    /// voxel of the height offset and the ground is smooth. At 0.03 the
    /// noise moves it by up to 33 voxels, and since that noise is 3D, the
    /// ground can overhang.
    pub squashing_factor: f32,
    /// The materials of the column's biome.
    pub palette: ColumnPalette,
}

/// The materials a column is made of, which its biome picks.
#[derive(Clone, Copy, Debug)]
pub struct ColumnPalette {
    /// The top layer of the ground.
    pub surface: BlockMaterial,
    /// The layer under the surface, above the stone.
    pub subsurface: BlockMaterial,
    /// The top layer of the sea.
    pub water_surface: BlockMaterial,
    /// The ore of the cheese test alone.
    pub ore_a: BlockMaterial,
    /// The ore where the cheese and meatball tests both pass.
    pub ore_b: BlockMaterial,
}

impl ColumnPalette {
    /// The palette of `biome`. `weirdness` picks the ores.
    ///
    /// Several surface materials are placeholders, chosen only so the biomes
    /// can be told apart until they get blocks of their own: leaves for
    /// Forest, coal for PineForest, wood for Taiga, gold for Savanna and
    /// platinum for ScrubDesert.
    ///
    /// The sea freezes over in the Tundra, whose water surface is ice.
    ///
    /// Both ores come from [`Biome::get_ore_for_biome`], the second at half
    /// the weirdness. Halving brings the weirdness back towards the start of
    /// the biome's list, so the second ore is the same as the first or a
    /// commoner one.
    pub fn from_biome(biome: Biome, weirdness: f32) -> Self {
        let surface = match biome {
            Biome::Grassland => BlockMaterial::Grass,
            Biome::Forest => BlockMaterial::Leaves,
            Biome::PineForest => BlockMaterial::Coal,
            Biome::Taiga => BlockMaterial::Wood,
            Biome::Desert => BlockMaterial::Sand,
            Biome::Savanna => BlockMaterial::Gold,
            Biome::ScrubDesert => BlockMaterial::Platinum,
            Biome::Tundra => BlockMaterial::Snow,
        };

        let subsurface = match biome {
            Biome::Desert => BlockMaterial::Sand,
            Biome::Taiga | Biome::Tundra => BlockMaterial::Snow,
            _ => BlockMaterial::Dirt,
        };

        let water_surface = if biome == Biome::Tundra {
            BlockMaterial::Ice
        } else {
            BlockMaterial::Water
        };

        Self {
            surface,
            subsurface,
            water_surface,
            ore_a: biome.get_ore_for_biome(weirdness),
            ore_b: biome.get_ore_for_biome(weirdness * 0.5),
        }
    }
}

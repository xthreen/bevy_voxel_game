//! [`BlockMaterial`], the materials voxels are made of.

/// The material of a solid voxel. This is the voxel world's material index,
/// so every voxel stores one.
///
/// A material's discriminant is its row in
/// [`TEXTURE_INDICES`](Self::TEXTURE_INDICES): the variants and the rows of
/// that table must stay in the same order.
///
/// The world declares no material translucent, so water, ice, leaves and
/// lava are drawn as opaque blocks like the rest.
#[repr(u8)]
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, Default)]
pub enum BlockMaterial {
    Grass,
    Dirt,
    #[default]
    Stone,
    Water,
    Marble,
    Sand,
    Snow,
    Ice,
    Wood,
    Leaves,
    Clay,
    Iron,
    Gold,
    Coal,
    Copper,
    Tin,
    Silver,
    Platinum,
    Lava,
    Adamantine,
}

impl BlockMaterial {
    /// Each material's tiles in the texture atlas, for its top, its sides
    /// and its bottom, in the order of the variants. Only grass has
    /// different tiles on different faces.
    const TEXTURE_INDICES: [[u32; 3]; 20] = [
        [0, 1, 2],    // Grass
        [2, 2, 2],    // Dirt
        [3, 3, 3],    // Stone
        [4, 4, 4],    // Water
        [5, 5, 5],    // Marble
        [6, 6, 6],    // Sand
        [7, 7, 7],    // Snow
        [8, 8, 8],    // Ice
        [9, 9, 9],    // Wood
        [10, 10, 10], // Leaves
        [11, 11, 11], // Clay
        [12, 12, 12], // Iron
        [13, 13, 13], // Gold
        [14, 14, 14], // Coal
        [15, 15, 15], // Copper
        [16, 16, 16], // Tin
        [17, 17, 17], // Silver
        [18, 18, 18], // Platinum
        [19, 19, 19], // Lava
        [20, 20, 20], // Adamantine
    ];

    /// The atlas tiles of `mat`: top, sides and bottom.
    pub fn get_texture_index_map(mat: BlockMaterial) -> [u32; 3] {
        Self::TEXTURE_INDICES[mat as usize]
    }
}

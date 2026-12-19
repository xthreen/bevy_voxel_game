//! Biomes: how a column's climate picks one, and the ores each has.

use crate::pcg::BlockMaterial;

/// The biome of a column. It decides the column's materials: see
/// [`ColumnPalette::from_biome`](super::column_data::ColumnPalette::from_biome).
///
/// The variants are grouped as [`get_ore_for_biome`](Self::get_ore_for_biome)
/// groups them. Each one's own line says where [`get_biome`](Self::get_biome)
/// puts it, where high and low mean a height offset above and below 50.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Biome {
    // Temperate biomes
    /// Temperate ground that is dry and low, or neither dry nor wet with a
    /// weirdness of zero or less.
    Grassland,
    /// Temperate ground that is wet with a weirdness of zero or less, or
    /// neither dry nor wet with a weirdness above zero.
    Forest,
    /// Wet temperate ground with a weirdness above zero, and cold ground
    /// that is high and not dry.
    PineForest,
    // Arid biomes
    /// Hot, dry, high ground.
    Desert,
    /// Hot, dry ground that isn't high.
    Savanna,
    /// Hot ground that isn't dry, and temperate ground that is dry and high.
    ScrubDesert,
    // Polar biomes
    /// Cold ground that is dry and high, or low and not dry.
    Taiga,
    /// Cold, dry, low ground.
    Tundra,
}

impl Biome {
    /// The biome of a column, from its climate and its surface height.
    ///
    /// `temperature`, `humidity` and `weirdness` are noise values from -1 to
    /// 1, and `height` is the column's height offset in voxels. Temperature
    /// picks the climate, and the rest pick the biome within it:
    ///
    /// | Climate | Dry (humidity < -0.3) | Otherwise |
    /// |---|---|---|
    /// | Hot (temperature > 0.4) | Desert above height 50, Savanna at or below it | ScrubDesert |
    /// | Cold (temperature < -0.4) | Tundra below height 50, Taiga from there up | Taiga below height 50, PineForest from there up |
    /// | Temperate | Grassland below height 50, ScrubDesert from there up | see below |
    ///
    /// A temperate column that isn't dry goes by weirdness. Where it is wet
    /// (humidity > 0.2), it is PineForest for a weirdness above zero and
    /// Forest otherwise. In between, it is Forest for a weirdness above zero
    /// and Grassland otherwise.
    pub fn get_biome(temperature: f32, humidity: f32, weirdness: f32, height: f32) -> Biome {
        if temperature > 0.4 {
            // Hot Climate
            if humidity < -0.3 {
                if height > 50.0 {
                    Biome::Desert
                } else {
                    Biome::Savanna
                }
            } else {
                Biome::ScrubDesert
            }
        } else if temperature < -0.4 {
            // Cold Climate
            if humidity < -0.3 {
                if height < 50.0 {
                    Biome::Tundra
                } else {
                    Biome::Taiga
                }
            } else if height < 50.0 {
                Biome::Taiga
            } else {
                Biome::PineForest
            }
        } else {
            // Temperate Climate (the transition zone)
            if humidity < -0.3 {
                if height < 50.0 {
                    Biome::Grassland
                } else {
                    Biome::ScrubDesert
                }
            } else if humidity > 0.2 {
                if weirdness > 0.0 {
                    Biome::PineForest
                } else {
                    Biome::Forest
                }
            } else if weirdness > 0.0 {
                Biome::Forest
            } else {
                Biome::Grassland
            }
        }
    }

    /// The ore this biome has at a given `weirdness`, a noise value from -1
    /// to 1.
    ///
    /// The temperate, arid and polar biomes each have their own list of
    /// ores. A weirdness below the list's first cut-off, which is most of
    /// the range, gives the first and commonest ore. From there a higher
    /// weirdness picks an ore further down the list:
    ///
    /// | Biomes | Ores, with the weirdness each ends at |
    /// |---|---|
    /// | Grassland, Forest, PineForest | Marble (0.6), Clay (0.68), Coal (0.76), Iron (0.8), Copper (0.88), then Silver |
    /// | Desert, Savanna, ScrubDesert | Tin (0.4), Iron (0.48), Gold (0.56), then Platinum |
    /// | Taiga, Tundra | Coal (0.4), Iron (0.6), Silver (0.68), then Adamantine |
    ///
    /// The cut-offs are placeholders that haven't been tuned. As they stand,
    /// the last ore of each list is its second commonest, since it takes
    /// every weirdness above its cut-off.
    pub fn get_ore_for_biome(&self, weirdness: f32) -> BlockMaterial {
        match self {
            Biome::Grassland | Biome::Forest | Biome::PineForest => {
                if weirdness < 0.6 {
                    BlockMaterial::Marble
                } else if weirdness < 0.68 {
                    BlockMaterial::Clay
                } else if weirdness < 0.76 {
                    BlockMaterial::Coal
                } else if weirdness < 0.8 {
                    BlockMaterial::Iron
                } else if weirdness < 0.88 {
                    BlockMaterial::Copper
                } else {
                    BlockMaterial::Silver
                }
            }
            Biome::Desert | Biome::Savanna | Biome::ScrubDesert => {
                if weirdness < 0.4 {
                    BlockMaterial::Tin
                } else if weirdness < 0.48 {
                    BlockMaterial::Iron
                } else if weirdness < 0.56 {
                    BlockMaterial::Gold
                } else {
                    BlockMaterial::Platinum
                }
            }
            Biome::Taiga | Biome::Tundra => {
                if weirdness < 0.4 {
                    BlockMaterial::Coal
                } else if weirdness < 0.6 {
                    BlockMaterial::Iron
                } else if weirdness < 0.68 {
                    BlockMaterial::Silver
                } else {
                    BlockMaterial::Adamantine
                }
            }
        }
    }
}

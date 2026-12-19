//! [`NoiseGenerator`], a builder for the `noise` crate's noise functions.

use noise::{HybridMulti, MultiFractal, Perlin, Seedable};

/// The parameters of a noise function, set one at a time.
///
/// It converts into a [`HybridMulti<Perlin>`], which takes all of them, or
/// into a [`Perlin`], which takes only the seed. A parameter left unset
/// keeps the `noise` crate's default.
///
/// The conversions go both ways, and that is how the terrain panel edits a
/// noise: it reads the parameters out, changes them and makes the noise
/// again.
pub struct NoiseGenerator {
    /// The seed, which every noise needs.
    seed: u32,
    /// The number of octaves, if set.
    octaves: Option<usize>,
    /// The frequency of the first octave, if set.
    frequency: Option<f64>,
    /// The lacunarity, if set.
    lacunarity: Option<f64>,
    /// The persistence, if set.
    persistence: Option<f64>,
}

impl NoiseGenerator {
    /// The most octaves the terrain panel offers. Each octave is one more
    /// noise sample for every column, so this is a limit of cost: the
    /// `noise` crate itself takes up to 32.
    pub const MAX_OCTAVES: usize = 8;
    /// The lowest persistence a noise is made with. At zero the `noise`
    /// crate's output scale divides by zero.
    pub const MIN_PERSISTENCE: f64 = 0.01;
    /// The highest seed a [`HybridMulti`] is made with. The `noise` crate
    /// seeds the source of each octave with the seed plus the octave's
    /// number, and past this seed that sum overflows: a panic in builds that
    /// check for overflow, as `dev` ones do.
    pub const MAX_SEED: u32 = u32::MAX - (HybridMulti::<Perlin>::MAX_OCTAVES as u32 - 1);

    /// A noise with this seed and every other parameter at its default.
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            octaves: None,
            frequency: None,
            lacunarity: None,
            persistence: None,
        }
    }

    /// Sets how many layers of noise are summed, each finer than the last.
    /// The `noise` crate keeps the number between 1 and 32.
    pub fn with_octaves(self, octaves: usize) -> Self {
        Self {
            seed: self.seed,
            octaves: Some(octaves),
            frequency: self.frequency,
            lacunarity: self.lacunarity,
            persistence: self.persistence,
        }
    }

    /// Sets the frequency of the first octave, in cycles per unit of the
    /// coordinates the noise is sampled at.
    pub fn with_frequency(self, frequency: f64) -> Self {
        Self {
            seed: self.seed,
            octaves: self.octaves,
            frequency: Some(frequency),
            lacunarity: self.lacunarity,
            persistence: self.persistence,
        }
    }

    /// Sets how many times finer each octave is than the one before it.
    pub fn with_lacunarity(self, lacunarity: f64) -> Self {
        Self {
            seed: self.seed,
            octaves: self.octaves,
            frequency: self.frequency,
            lacunarity: Some(lacunarity),
            persistence: self.persistence,
        }
    }

    /// Sets the strength of each octave as a fraction of the one before it.
    /// A higher persistence gives rougher noise. The noise is made with at
    /// least [`MIN_PERSISTENCE`](Self::MIN_PERSISTENCE).
    pub fn with_persistence(self, persistence: f64) -> Self {
        Self {
            seed: self.seed,
            octaves: self.octaves,
            frequency: self.frequency,
            lacunarity: self.lacunarity,
            persistence: Some(persistence),
        }
    }

    /// The seed.
    pub fn seed(&self) -> u32 {
        self.seed
    }
}

/// Makes the noise, with the parameters that were set.
///
/// The parameters go through the noise's setters, not straight to its public
/// fields. The setters keep the rest of the noise in step: the number of
/// noise sources follows the octaves, and the output scale follows the
/// octaves and the persistence. Written to the fields, a persistence above
/// the crate's default would leave the output several times too large, and
/// more than six octaves would panic.
///
/// The crate's scale brings nearly all values into the range -1 to 1. It
/// isn't a hard bound: the scale counts on Perlin noise seldom nearing its
/// own limits, so a few values in a hundred still fall outside. With the
/// default world's height maps that is 2% to 5% of them.
///
/// The noise is made with a seed of at most
/// [`MAX_SEED`](NoiseGenerator::MAX_SEED), since the crate overflows on a
/// higher one.
impl From<NoiseGenerator> for HybridMulti<Perlin> {
    fn from(value: NoiseGenerator) -> Self {
        let mut noise = HybridMulti::<Perlin>::new(value.seed.min(NoiseGenerator::MAX_SEED));
        if let Some(octaves) = value.octaves {
            noise = noise.set_octaves(octaves);
        }
        if let Some(frequency) = value.frequency {
            noise = noise.set_frequency(frequency);
        }
        if let Some(lacunarity) = value.lacunarity {
            noise = noise.set_lacunarity(lacunarity);
        }
        if let Some(persistence) = value.persistence {
            noise = noise.set_persistence(persistence.max(NoiseGenerator::MIN_PERSISTENCE));
        }
        noise
    }
}

/// Reads the parameters back out of a noise.
impl From<&HybridMulti<Perlin>> for NoiseGenerator {
    fn from(value: &HybridMulti<Perlin>) -> Self {
        Self {
            seed: value.seed(),
            octaves: Some(value.octaves),
            frequency: Some(value.frequency),
            lacunarity: Some(value.lacunarity),
            persistence: Some(value.persistence),
        }
    }
}

/// Makes the noise from the seed, the only parameter Perlin noise takes.
impl From<NoiseGenerator> for Perlin {
    fn from(value: NoiseGenerator) -> Self {
        Perlin::new(value.seed)
    }
}

/// Reads the seed back out of a noise.
impl From<&Perlin> for NoiseGenerator {
    fn from(value: &Perlin) -> Self {
        Self {
            seed: value.seed(),
            octaves: None,
            frequency: None,
            lacunarity: None,
            persistence: None,
        }
    }
}

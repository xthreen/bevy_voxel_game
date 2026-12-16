//! [`NoiseGenerator`], a builder for the `noise` crate's noise functions.

use noise::{HybridMulti, Perlin, Seedable};

/// The parameters of a noise function, set one at a time.
///
/// It converts into a [`HybridMulti<Perlin>`], which takes all of them, or
/// into a [`Perlin`], which takes only the seed. A parameter left unset
/// keeps the `noise` crate's default.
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
    ///
    /// Use six at most. The conversion to [`HybridMulti`] doesn't build the
    /// noise sources that more octaves need, so sampling such a noise
    /// panics.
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
    /// A higher persistence gives rougher noise.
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
/// The parameters are written straight to the noise's public fields, not
/// through its setters, and that has two effects:
///
/// - The noise keeps the output scale the crate worked out for its default
///   parameters, so its values aren't confined to -1 to 1. With the world's
///   default height maps, between an eighth and more than a third of all
///   values fall outside that range. Splines sampled with these values hold
///   their end keys there.
/// - The noise keeps its six default noise sources, so it can't have more
///   than six octaves.
impl From<NoiseGenerator> for HybridMulti<Perlin> {
    fn from(value: NoiseGenerator) -> Self {
        let mut perlin = HybridMulti::<Perlin>::new(value.seed);
        if let Some(octaves) = value.octaves {
            perlin.octaves = octaves;
        }
        if let Some(freq) = value.frequency {
            perlin.frequency = freq;
        }
        if let Some(lac) = value.lacunarity {
            perlin.lacunarity = lac;
        }
        if let Some(pers) = value.persistence {
            perlin.persistence = pers;
        }
        perlin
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

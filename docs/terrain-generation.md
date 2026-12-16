# Terrain generation

This guide explains how the game decides what the voxel at any position is. The code is in `src/pcg/`, and the part of the voxel world that calls it is `src/voxel/get_voxel_fn.rs`. [architecture.md](architecture.md) covers how chunks are streamed and when they generate.

The terrain is a pure function of position. `WorldNoise` holds every noise and curve it is made from, and nothing else goes in: no state is kept from one voxel to the next. That lets chunk tasks generate any chunk on any thread, in any order, and get the same world.

The implementation is derived from Henrik Kniberg's talks on how Minecraft generates its terrain, including [Reinventing Minecraft world generation](https://www.youtube.com/watch?v=ob3VwY4JyzE). The model and its vocabulary come from them: continents, erosion, peaks and valleys, weirdness, the squashing factor, cheese and spaghetti caves.

## The pipeline

A voxel is made in two steps:

1. **The column.** From `x` and `z` alone, `Generator2D` works out what every voxel of the column shares, its `ColumnData`:
   - the **height offset**, the height the ground sits around;
   - the **squashing factor**, how tightly the ground keeps to that height;
   - the **palette**, the materials of the column's biome.
2. **The voxel.** From the column's data and the full position, `Generator3D` works out the voxel: whether it is solid, which material it is, and whether a cave or an ore pocket replaces it.

The split is for speed. A chunk asks for 34 voxels in each of its columns, and the voxel lookup makes each column's data once and keeps it for all of them.

## Step one: the column

### Height offset

Three 2D noise maps each add to the height. Each is sampled at its own scale and passed through its own spline, which turns the noise value into a number of voxels. The height offset is the sum of the three.

| Map | Seed | Octaves | Frequency | Lacunarity | Persistence | Multiplier | First octave's cell | Adds |
|---|---|---|---|---|---|---|---|---|
| Continents | 1234 | 5 | 1.1 | 2.8 | 0.4 | 0.00025 | about 3,600 voxels | -128 to 96 |
| Erosion | 5678 | 3 | 0.5 | 2.0 | 0.3 | 0.0025 | 800 voxels | 48 to -48 |
| Peaks and valleys | 7890 | 4 | 0.3 | 2.0 | 0.5 | 0.01 | about 330 voxels | -10 to 20 |

The multiplier is applied to the voxel position before the noise is sampled, in `generate_2d`. Together with the noise's own frequency it sets the size of the features: one cell of the first octave is `1 / (multiplier × frequency)` voxels across. So continents shape the world over thousands of voxels, erosion over hundreds, and peaks and valleys add the hills.

The splines are piecewise linear. Each pair below is a noise value and the height it gives:

- **Continents**: (-1, -128), (-0.96, -96), (-0.91, -80), (-0.8, -64), (-0.7, -60), (-0.5, -50), (-0.4, -40), (-0.3, -36), (-0.2, -30), (-0.1, -26), (0, -20), (0.1, -16), (0.2, 10), (0.7, 10), (0.8, 64), (0.9, 80), (1, 96). It has two steep steps, from -16 to 10 and from 10 to 64, with a flat stretch between them.
- **Erosion**: (-1, 48), (0, 36), (0.667, 6), (1, -48.01). Low erosion adds height, and only the highest values take it away.
- **Peaks and valleys**: (-1, -10), (0, 10), (1, 20).

A noise value past the end of a spline gets the height of the end key. That happens often: see [How the noise behaves](#how-the-noise-behaves).

### Squashing factor

The peaks and valleys noise is used a second time. A fourth spline turns its value into the column's squashing factor: (-1, 1), (0, 0.4), (1, 0.03).

The factor says how fast a voxel's density falls with each voxel of height, which step two explains. In effect it sets how far the ground may stray from the height offset: by at most one voxel where the factor is 1, and by up to 33 voxels where it is 0.03. Low ground in the peaks and valleys map is therefore smooth, and high ground is free to bulge and overhang.

### Climate and biome

Three more 2D maps describe the climate. Their values are clamped to the range -1 to 1.

| Map | Seed | Octaves | Frequency | Multiplier | First octave's cell |
|---|---|---|---|---|---|
| Temperature | 2233 | 1 | 0.2 | 0.0006667 | 7,500 voxels |
| Humidity | 4455 | 2 | 0.3 | 0.0006667 | 5,000 voxels |
| Weirdness | 6677 | 3 | 0.8 | 0.00033 | about 3,800 voxels |

`Biome::get_biome` picks the biome from the three values and the height offset. Temperature picks the climate: hot above 0.4, cold below -0.4, temperate between. A column is dry where its humidity is below -0.3.

| Climate | Dry | Not dry |
|---|---|---|
| Hot | Desert above a height offset of 50, Savanna otherwise | ScrubDesert |
| Cold | Tundra below 50, Taiga from 50 up | Taiga below 50, PineForest from 50 up |
| Temperate | Grassland below 50, ScrubDesert from 50 up | By humidity and weirdness, see below |

A temperate column that isn't dry is wet where its humidity is above 0.2. There a weirdness above zero gives PineForest, and Forest otherwise. Between dry and wet, a weirdness above zero gives Forest, and Grassland otherwise.

### Palette

The biome gives the column its materials:

| Biome | Surface | Subsurface | Water surface |
|---|---|---|---|
| Grassland | Grass | Dirt | Water |
| Forest | Leaves (placeholder) | Dirt | Water |
| PineForest | Coal (placeholder) | Dirt | Water |
| Desert | Sand | Sand | Water |
| Savanna | Gold (placeholder) | Dirt | Water |
| ScrubDesert | Platinum (placeholder) | Dirt | Water |
| Taiga | Wood (placeholder) | Snow | Water |
| Tundra | Snow | Snow | Ice |

The placeholders stand in until those biomes have surface blocks of their own. They were picked only so that the biomes can be told apart at a glance.

The palette also holds two ores, from `Biome::get_ore_for_biome`. Each group of biomes has a list, and a higher weirdness picks an ore further along it:

| Biomes | Ores, with the weirdness each ends at |
|---|---|
| Grassland, Forest, PineForest | Marble (15), Clay (17), Coal (19), Iron (20), Copper (22), then Silver |
| Desert, Savanna, ScrubDesert | Tin (10), Iron (12), Gold (14), then Platinum |
| Taiga, Tundra | Coal (10), Iron (15), Silver (17), then Adamantine |

These lists don't work yet. They expect a weirdness on a scale of tens, and the weirdness they are given lies between -1 and 1. So every column gets the first ore of its list, for both of its ores.

## Step two: the voxel

### Solid or not

A voxel's density is:

```text
density = density_a(x, y, z) − (y − height offset) × squashing factor
```

The voxel is solid where the density is above zero. `density_a` is a 3D Perlin noise with values from -1 to 1, sampled at a multiplier of 0.01, so its cells are 100 voxels across.

Without the noise, the ground would end exactly at the height offset. The noise shifts that by its value divided by the squashing factor: by a voxel at most where the factor is 1, and by up to 33 voxels where it is 0.03. Because the noise is 3D, the shift differs from one height to the next, and with a low factor the ground can fold over itself.

### Water and layers

- A voxel that isn't solid is **air** at y = 0 and above, and **water** below. Sea level is y = 0.
- The top layer of water, at y = -1, is the palette's water surface, which is ice in the Tundra.
- A solid voxel takes its material from its density, which stands in for its depth under the ground: the palette's **surface** below a density of 1, its **subsurface** below 10, and **stone** beyond.

Water is a solid voxel as far as the voxel world is concerned, and so are ice and lava. None of them is translucent.

Because density grows by about the squashing factor with each voxel of depth, the layers are as thick as the factor is low. With a factor of 1 the surface is one voxel thick and stone starts ten voxels down. With a factor of 0.03 the surface layer is about 33 voxels thick, and stone starts at least 300 voxels below the height offset. Where the height offset is under 45, that is below the bottom of the world, and the column holds no stone at all.

### Caves and ore

This part is experimental. What each test does and its cut-off are still being tuned, so take this as a description of the code today.

Three tests run on ground that is at most one voxel above the column's height offset. Water is never carved. The tests use four more 3D Perlin noises and the three numbers of `CaveThresholds`:

| Test | Passes where | Default cut-off | Noise cells |
|---|---|---|---|
| Cheese | `density_b` is above cut-off `a` | 0.9813 | 33 voxels |
| Meatballs | `density_c` plus the magnitude of `spaghetti_a` is below cut-off `b`, and so is `density_c` plus the magnitude of `spaghetti_b` | -0.494321 | 33 and 400 voxels |
| Spaghetti | the magnitudes of `spaghetti_a` and `spaghetti_b` are both below cut-off `c` | 0.007654321 | 400 voxels |

What happens to a voxel depends on which tests it passes:

- **Spaghetti**, with or without the others: air. Each spaghetti noise is near zero along a thin sheet, and two sheets cross along a line, so this carves thin winding tunnels.
- **Meatballs without cheese**: air. This carves blobs.
- **Cheese alone**: the palette's first ore.
- **Cheese and meatballs**: the palette's second ore.

So the cheese test doesn't carve at all for now. It places ore.

A carved voxel is air wherever it is, so a cave below sea level is dry even where it opens into the sea.

### The edges of the world

The voxel lookup answers air above y = 255 and below y = -255 without asking the generator, and the world's fill hint tells the streaming policy the same, so chunks out there are never generated.

The generator itself returns lava below y = -255. That lava floor is the intended bottom of the world, but the lookup's answer comes first, so it doesn't show. Bringing it back means changing the lookup's lower bound and the fill hint together.

## The default world in numbers

These figures come from sampling the default world: 160,801 columns on a grid over a square 200,000 voxels wide around the origin, and 31 million positions for the cave tests.

| Measure | Value |
|---|---|
| Height offset | -186 to 164, with a median of 16 |
| Columns with a height offset below sea level | 40% |
| Squashing factor | 0.03 in 19% of columns, 1 in 19%, with a median of 0.4 |
| Climate | 69% temperate, 16% cold, 15% hot |
| Positions passing the cheese test | 0.005% |
| Positions passing the meatball test | 0.5% |
| Positions passing the spaghetti test | 0.06% |

| Biome | Share of columns |
|---|---|
| Grassland | 26% |
| Forest | 25% |
| ScrubDesert | 17% |
| PineForest | 16% |
| Taiga | 9% |
| Tundra | 3% |
| Savanna | 3% |
| Desert | 1% |

The ground itself reaches about 33 voxels past the height offset at most, so it stays well inside the world's 255 voxels above and below sea level.

## How the noise behaves

The 2D maps are `HybridMulti<Perlin>` noises from the `noise` crate. `NoiseGenerator` builds them, and it sets their parameters straight on the noise's public fields and not through the crate's setters. Two things follow, and both matter when tuning:

- **Values aren't confined to -1 to 1.** The crate rescales a noise's output when its octaves or persistence are set through the setters. Set on the fields, they leave the scale at the one for the crate's default parameters. In the default world, 26% of continents values fall outside -1 to 1, 12% of erosion values and 37% of peaks and valleys values.
- **A noise has six octaves at most.** The crate builds six noise sources by default and more only through its setter. Sampling a noise set to seven octaves panics.

The first point shapes the default world more than its splines suggest. Since a spline holds its end value past its last key, 13% of columns get the continents' lowest height of -128 and another 13% its highest of 96. The squashing factor sits at one of its two extremes in over a third of columns.

It also means that raising a map's octaves or persistence makes its values larger as well as rougher, which pushes more columns to the ends of its spline.

The climate maps are clamped to -1 to 1 after sampling. Temperature has a single octave and stays within about ±0.86.

The five 3D noises are plain `Perlin` noises of one octave, with values from -1 to 1.

## The terrain panel

The terrain panel edits the noise while the game runs. It is an egui window titled "World Noise" that shows whenever the menu is open. Its own close button hides it until the menu next changes screen.

A combo box picks one part of the generator, and the rows below it edit that part:

| Parts | Rows | Effect |
|---|---|---|
| Continents, Erosion, Peaks & Valleys | Seed, Octaves (1 to 6), Frequency, Lacunarity, Persistence | All but the seed work |
| Temperature, Humidity, Weirdness | Seed, Octaves (1 to 6), Frequency | All but the seed work |
| Density A, B and C, Spaghetti A and B | Seed | None |
| Cave Thresholds | Cheese, Meatball and Spaghetti thresholds | All work |

The Seed rows have no effect yet: they change a number stored beside the noise, and nothing builds the noise again from it. The splines and the sample multipliers have no editor.

Edits go to a working copy, and the world doesn't change until a button is clicked:

- **Apply** puts the working copy in place as the world's noise and regenerates every spawned chunk. The old terrain stays on screen until each chunk's new voxels are ready.
- **Reset** does the same with the default world.

Pressing Escape while the panel shows drops the edits that weren't applied. Applied edits last until the game exits: nothing saves them.

## Limitations

In one place, the things above that don't work as intended yet:

- The Seed rows of the terrain panel change nothing.
- Every column gets the first ore of its list, so ores don't vary within a climate.
- The lava floor is hidden by the lookup's lower bound.
- Five biomes have placeholder surfaces.
- The cave tests are experimental, and caves below sea level are dry.
- Noise values leave the range -1 to 1, and a noise can't have more than six octaves.
- Water, ice, leaves and lava are opaque.

## Terrain parameters from a file

Loading the terrain's parameters from a file is planned. `assets/world_params.ron` is an early sketch of that file, and nothing reads it yet. For each 2D map it lists the seed, octaves, frequency, lacunarity and persistence, and for four of the 3D noises a seed.

The sketch doesn't describe the default world exactly. It gives the three climate maps zero octaves where the code uses 1, 2 and 3, it has no seed for `density_c`, and it has no splines or cave thresholds. The default world is the one in `src/pcg/world_noise/default.rs`.

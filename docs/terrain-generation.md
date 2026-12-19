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

A noise value past the end of a spline gets the height of the end key. That happens to a few values in a hundred: see [How the noise behaves](#how-the-noise-behaves).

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

The palette also holds two ores, from `Biome::get_ore_for_biome`. Each group of biomes has a list. A weirdness below the list's first cut-off gives its first ore, and from there a higher weirdness picks an ore further along:

| Biomes | Ores, with the weirdness each ends at |
|---|---|
| Grassland, Forest, PineForest | Marble (0.6), Clay (0.68), Coal (0.76), Iron (0.8), Copper (0.88), then Silver |
| Desert, Savanna, ScrubDesert | Tin (0.4), Iron (0.48), Gold (0.56), then Platinum |
| Taiga, Tundra | Coal (0.4), Iron (0.6), Silver (0.68), then Adamantine |

The first ore of a column is picked with the column's weirdness, and the second with half of it. Halving moves the weirdness back towards the start of the list, so the second ore is the same as the first or a commoner one.

Most of the weirdness range lies below the first cut-offs, so the first ore of each list is the common one: it is the first ore of five columns in six. The rest are found where the weirdness runs high.

The cut-offs are placeholders that haven't been tuned. Sampling the weirdness of two million columns of the default world, picked at random in a square 200,000 voxels wide around the origin, gives each ore this share of the columns as their first ore:

| Biomes | Shares, in the order of the list |
|---|---|
| Grassland, Forest, PineForest | Marble 86.9%, Clay 3.1%, Coal 2.5%, Iron 1.1%, Copper 1.8%, Silver 4.7% |
| Desert, Savanna, ScrubDesert | Tin 77.1%, Iron 4.3%, Gold 3.8%, Platinum 14.9% |
| Taiga, Tundra | Coal 77.1%, Iron 9.8%, Silver 3.1%, Adamantine 10.1% |

The last ore of each list is its second commonest. It takes every weirdness above its cut-off, and that includes the 2.8% of columns whose weirdness is clamped at 1. As a second ore it never appears, since half a weirdness is 0.5 at most. For the same reason the second ore of a Grassland, Forest or PineForest column is always marble.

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

Terrain exists from y = -255 to y = 255. Below that every voxel is lava, the floor of the world, and above it every voxel is air. The lava shows wherever a cave reaches the bottom of the terrain, which it does in about one column in 250.

The generator gives those answers itself. Two shortcuts repeat them, so that nothing is generated where the answer is already known:

- The voxel lookup answers air above y = 255 and lava below y = -255 without making the column's data.
- The world's fill hint tells the streaming policy that a chunk wholly above the terrain is air and one wholly below it is lava, and neither is generated.

All three read the same two limits, `WORLD_MIN_Y` and `WORLD_MAX_Y` in `src/pcg/mod.rs`.

## The default world in numbers

These figures come from sampling the default world: 400,000 columns picked at random in a square 200,000 voxels wide around the origin, and 40 million positions picked at random in the same square for the cave tests.

| Measure | Value |
|---|---|
| Height offset | -186 to 164, with a median of 20. Nine columns in ten lie between -55 and 89 |
| Columns with a height offset below sea level | 30% |
| Squashing factor | A median of 0.4, with half of all columns between 0.29 and 0.58. It is 0.03 in 1% of columns and 1 in 1% |
| Climate | 67% temperate, 17% cold, 16% hot |
| Positions passing the cheese test | 0.005% |
| Positions passing the meatball test | 0.5% |
| Positions passing the spaghetti test | 0.05% |

| Biome | Share of columns |
|---|---|
| Grassland | 27% |
| Forest | 24% |
| ScrubDesert | 16% |
| PineForest | 15% |
| Taiga | 10% |
| Tundra | 4% |
| Savanna | 4% |
| Desert | 1% |

The ground itself reaches about 33 voxels past the height offset at most, so it stays well inside the world's 255 voxels above and below sea level.

## How the noise behaves

The 2D maps are `HybridMulti<Perlin>` noises from the `noise` crate. `NoiseGenerator` builds them through the crate's setters, which keep two things in step with the parameters: the number of noise sources follows the octaves, and the output scale follows the octaves and the persistence. The terrain panel changes a noise the same way, by building it again. Writing a parameter straight to the noise's public fields would skip both: the values would come out several times too large, and a seventh octave would panic.

The scale brings nearly all values into the range -1 to 1, but it isn't a hard bound. It counts on Perlin noise seldom nearing its own limits, so a few values in a hundred fall outside. In the default world that is 3% of continents values, 5% of erosion values and 2% of peaks and valleys values.

A spline holds its end value past its last key, so those values sit on the ends of the splines: 1.7% of columns get the continents' lowest height of -128 and another 1.7% its highest of 96, and the squashing factor is at one of its two extremes in 2% of columns.

Because the scale follows the parameters, raising a map's octaves or persistence makes its values rougher without making them larger.

The climate maps are clamped to -1 to 1 after sampling, which catches between 5% and 6% of humidity and weirdness values. Temperature has a single octave and stays within about ±0.89.

The five 3D noises are plain `Perlin` noises of one octave, with values from -1 to 1.

## The terrain panel

The terrain panel edits the noise while the game runs. It is an egui window titled "World Noise" that shows whenever the menu is open. Its own close button hides it until the menu next changes screen.

A combo box picks one part of the generator, and the rows below it edit that part:

| Parts | Rows |
|---|---|
| Continents, Erosion, Peaks & Valleys | Seed, Octaves (1 to 8), Frequency, Lacunarity, Persistence |
| Temperature, Humidity, Weirdness | Seed, Octaves (1 to 8), Frequency |
| Density A, B and C, Spaghetti A and B | Seed |
| Cave Thresholds | Cheese, Meatball and Spaghetti thresholds |

A change to a row makes that noise again from its seed and parameters. The seed of a 2D map stops at 4,294,967,264, which is 31 short of the largest seed there is: the `noise` crate adds each octave's number to the seed, and a larger one would overflow. The splines and the sample multipliers have no editor.

Edits go to a working copy, and the world doesn't change until a button is clicked:

- **Apply** puts the working copy in place as the world's noise and regenerates every spawned chunk. The old terrain stays on screen until each chunk's new voxels are ready.
- **Revert** throws the unapplied edits away and leaves the world as it is.
- **Reset** puts the default world in place, as Apply does with the working copy.

Unapplied edits wait in the working copy while the menu is closed, and are there when the panel next shows. A line under the buttons says which it is: "Unapplied changes" or "No unapplied changes". Applied edits last until the game exits: nothing saves them.

## Limitations

In one place, the things above that don't work as intended yet:

- The numbers of the default world are placeholders that haven't been tuned. Among the results, the last ore of each list is its second commonest.
- Five biomes have placeholder surfaces.
- The cave tests are experimental, and caves below sea level are dry.
- Water, ice, leaves and lava are opaque.

## Terrain parameters from a file

Loading the terrain's parameters from a file is planned. `assets/world_params.ron` is an early sketch of that file, and nothing reads it yet. For each 2D map it lists the seed, octaves, frequency, lacunarity and persistence, and for four of the 3D noises a seed.

The sketch doesn't describe the default world exactly. It gives the three climate maps zero octaves where the code uses 1, 2 and 3, it has no seed for `density_c`, and it has no splines or cave thresholds. The default world is the one in `src/pcg/world_noise/default.rs`.

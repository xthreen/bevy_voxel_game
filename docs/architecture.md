# Architecture

This guide describes how the game is put together: its modules, when their systems run, and how data moves between them. It also lists what is unfinished. For any single type or function, read the code's own documentation (`cargo doc --no-deps --document-private-items --open`). For how the terrain is made, read [terrain-generation.md](terrain-generation.md).

## The two repositories

The game is one crate, `gcd_voxel_game`. It leaves everything about chunks to a library, `bevy_voxel_world`: deciding which chunks exist, generating them off the main thread, meshing and drawing them. The library is a fork kept in a sibling checkout, `../bevy_voxel_world`, on its `gcd-0.20` branch.

The game doesn't change the library. It works through the library's public API, mainly the `VoxelWorldConfig` trait and the `VoxelWorld` system param. This guide uses the library's vocabulary, which `../bevy_voxel_world/GLOSSARY.md` defines: chunk key, LOD level, regenerate, publish, protected radius, fill hint.

## Startup and app state

`main.rs` builds the app from Bevy's `DefaultPlugins`, bevy_egui's `EguiPlugin` and the game's `MainPlugin`, and sets the window icon. `MainPlugin`, in `lib.rs`, is the whole game: it registers `AppState` and adds one plugin for each module.

`AppState` has two values:

- `Loading`, the initial state. `bevy_asset_loader` loads the font and the compass texture.
- `Ready`, entered once both have loaded. Nothing leaves it.

Not everything waits for `Ready`. The camera, the sun and the voxel world start at once, so terrain streams in behind the menu while the assets load. What waits is whatever needs the assets or drives the camera: the controls, the settings, the compass, the debug overlays, and egui's font and style.

## Modules

| Module | Plugin | What it owns |
|---|---|---|
| `loading` | `AssetLoaderPlugin` | The `FontAssets` and `TextureAssets` collections, the move to `Ready`, and the compass's `CompassMaterial` |
| `voxel` | `VoxelPlugin` | `TerrainWorld`, the voxel world's configuration, and `ForceWorldRebuildEvent` |
| `pcg` | none | Terrain generation: `WorldNoise` and its parts. Plain data and functions that the voxel lookup calls |
| `environment` | `EnvironmentPlugin` | The sun, the `TimeOfDay` clock, the ambient light and the fog's colour |
| `fly_controller` | `FlyControllerPlugin` | The camera entity, its `FlyController` and the `ControllerSpatialData` snapshot |
| `settings` | `ConfigManagerPlugin` | `GameSettings`, applying it, and its file |
| `ui` | `UiPlugin` | `MenuState` and everything on screen, through five plugins of its own: menu, terrain panel, compass, performance readouts, debug overlays |

The modules depend on each other in a few places only:

- `voxel` calls `pcg` for every voxel.
- `ui`'s terrain panel edits `TerrainWorld::noise` and triggers `ForceWorldRebuildEvent`.
- `ui`'s menu and `fly_controller` pass the cursor between them.
- `ui`'s settings screen writes `GameSettings`, which `fly_controller` reads for the mouse sensitivity.
- `ui`'s debug overlays read `fly_controller`'s snapshot of the camera, and ask the voxel world about chunks and voxels.
- The parts of `pcg`'s generator implement `ui::InspectorUi`, so that each draws its own rows in the terrain panel.

## When systems run

| When | What runs |
|---|---|
| `Startup` | The window icon is set. The sun, the atmosphere, the camera and the frame time label spawn. |
| `OnEnter(Ready)` | Settings load from their file. The compass, the debug panel and the speed bar spawn. The overlays and egui get the VT323 font, and egui its style. |
| `PreUpdate`, in `Ready` | The camera snapshot refreshes, every 100 ms, and is copied on to the debug overlays' config. |
| `Update`, always | The day cycle turns the sun and recolours the fog. The frame time label updates. |
| `Update`, in `Ready` | Cursor capture and the camera's controls. Settings are applied when they change. The compass, the debug lines and the speed bar update. The frame rate text is coloured. |
| `EguiPrimaryContextPass`, always | The Escape key steps the menu. The menu and the terrain panel are drawn. |
| The library's own schedule | Chunks spawn, generate, mesh and retire. |

Four events connect systems that don't run in a fixed order. All four are handled by observers, in the frame that triggers them:

| Event | Triggered by | Handled by |
|---|---|---|
| `NavigateMenu(MenuState)` | The Escape key and the menu's buttons | `handle_menu_navigation`, which sets `MenuState` and moves the cursor between menu and camera; and the terrain panel, which opens and closes with the menu |
| `ConfigUpdate` | `settings_application_system`, after applying the settings | `config_save_dispatcher`, which decides whether to save now |
| `SaveSettings` | `config_save_dispatcher`, and the settings screen's Save button | `handle_save_settings`, which writes the file on an IO task |
| `ForceWorldRebuildEvent` | The terrain panel's Apply and Reset buttons | `regenerate_voxel_world`, which regenerates every spawned chunk |

## The voxel world

### Configuration

`TerrainWorld` is the resource that configures the voxel world. It implements the library's `VoxelWorldConfig`, and the type also names the world: the camera carries a `VoxelWorldCamera<TerrainWorld>`, and systems reach the world through `VoxelWorld<TerrainWorld>`.

| Setting | Value | Meaning |
|---|---|---|
| Spawning distance | 16 chunks | Chunks in view spawn up to 512 voxels from the camera |
| Protected radius | 4 chunks | Chunks this close spawn in or out of view, and are never retired |
| Despawn strategy | `FarAway` | Only distance retires a chunk, so turning around regenerates nothing |
| LOD level | Rings, see below | Coarser chunks farther out |
| Fill hint | Air above y = 255 and below y = -255 | The streaming policy passes through those chunks without generating them |
| Material | `BlockMaterial` | Twenty materials, one byte each |
| Texture | `textures/voxel_atlas.png`, 21 tiles | One tile per material, plus a top and a side for grass |
| Chunks under the world root | No | Saves transform propagation over a large, busy hierarchy |

The game enables none of the library's optional features. In particular there is no light propagation, so the terrain is lit by Bevy's lights alone, and no material is declared translucent, so water and leaves are opaque blocks.

### From a chunk to its voxels

1. The library's streaming policy decides that a chunk should exist and starts a chunk task for it, off the main thread.
2. The task asks `TerrainWorld::voxel_lookup_delegate` for the chunk's voxel lookup. The delegate clones the `Arc` of the world's noise as it is at that moment.
3. The delegate returns `get_voxel_fn`'s closure for the chunk. If the chunk was generated before and was one solid material throughout, it returns a closure that repeats that material instead.
4. The task calls the lookup for every voxel it samples, the chunk's padding included. For each one the lookup answers, in order:
   - the voxel the chunk already had there, if any;
   - `Unset`, in the padding of a chunk above LOD level 0;
   - air, above y = 255 and below y = -255;
   - otherwise, the generator's voxel.
5. For the last case, the lookup makes the column's `ColumnData` with `Generator2D` the first time it meets the column, and keeps it in a per-chunk cache. It then calls `Generator3D` with the column's data and the position.

The cache is why generation is split in two. A chunk samples 34 heights in each of its columns, and all of them share one `ColumnData`, which holds the expensive part: six 2D noise samples and the biome.

### Levels of detail

A chunk at LOD level L spans `32 << L` voxels and holds the same number of samples as a level-0 chunk, taken every `1 << L` voxels. `TerrainWorld::chunk_lod` gives each chunk a level from its distance to the camera's chunk, measured in level-0 chunks:

| Distance | LOD level | Chunk spans | One sample every |
|---|---|---|---|
| under 8 chunks | 0 | 32 voxels | voxel |
| 8 to under 12 | 1 | 64 voxels | 2 voxels |
| 12 to under 14 | 2 | 128 voxels | 4 voxels |
| 14 to 16 | 3 | 256 voxels | 8 voxels |

The function also returns levels 4 and 5 for greater distances, but those lie beyond the spawning distance, so no chunk gets them unless that distance grows. Level 3 reaches up to the spawning distance on purpose: a level-4 chunk at the edge would span 512 voxels and pop in and out as the camera crossed a single chunk.

Above level 0 the lookup leaves a chunk's padding `Unset`, which makes the mesher draw skirt walls down the chunk's sides. They cover the cracks where chunks of different levels meet. Level-0 chunks get real terrain in their padding, so neighbours join without walls between them.

`get_voxel_fn` relies on the library's default chunk data shape, where the sample spacing is exactly `1 << L`. A different shape would need a different column cache.

### Changing the terrain at run time

Each lookup keeps the noise it was built with, so the noise is never changed in place. To change the terrain:

1. Put a new `Arc<WorldNoise>` into `TerrainWorld::noise`. Chunks that spawn from then on use it.
2. Trigger `ForceWorldRebuildEvent`. Its observer calls `VoxelWorld::regenerate_chunks`, and every spawned chunk regenerates. The old meshes stay on screen until the new voxels are published.

The terrain panel does exactly this.

## The camera and the cursor

`fly_controller` spawns one entity that is the camera, the voxel world's streaming camera and the carrier of the atmosphere, fog, bloom and tone mapping. Its `FlyController` component holds the flight speed, the yaw and pitch, and `captured`: whether the cursor is locked to the window and the controls are live.

The cursor belongs either to the menu or to the camera:

- The game starts with the menu open and the cursor free.
- Closing the menu (the Resume button, or Escape on the main screen) locks the cursor and sets `captured`.
- Escape while flying frees the cursor and opens the menu.

A left click also captures the cursor when no menu is open and egui doesn't want the pointer. It predates the menu, which now covers the same case.

Movement follows the camera's own axes, so Space rises along the top of the view and not along world +Y. There is no collision and no gravity.

## Sky and light

`environment` keeps a `TimeOfDay` resource: a fraction of the day, advanced by real time, with a full day lasting twenty minutes and starting at 09:00. Each frame it turns the sun, a directional light, to match. The sun rises in the east (+Z), crosses the southern sky and sets in the west.

The sun's light is white. Bevy's atmosphere, which the camera renders, reddens it near the horizon and lights the terrain from the sky. A dim, cool ambient light keeps the terrain readable at night. The fog is distance fog on the camera, and `environment` blends its colour between night, sunset and day colours by the sun's elevation.

## Settings

`GameSettings` is a resource holding the field of view, the mouse sensitivity, a master volume and the window mode. It lives in `settings.ron` in the platform's configuration folder (`~/.config/gcd_voxel_game/` on Linux), written as RON.

1. On entering `Ready`, the file is loaded over the defaults. A file that is missing, unreadable or doesn't parse leaves the defaults in place.
2. Whenever the resource changes, `settings_application_system` applies the field of view to the camera and the window mode to the window, then triggers `ConfigUpdate`.
3. `config_save_dispatcher` answers with `SaveSettings`, unless a save is running or one started in the last ten seconds.
4. `handle_save_settings` serialises the settings and writes them on the IO task pool: to a temporary file first, which is then renamed over `settings.ron`, so a failed write leaves the old file whole.

Saving on change is the intended design, and the settings screen's Save button is a leftover from before it. The design isn't complete, though:

- **A skipped save isn't retried.** A change made within ten seconds of the last save is written only when the settings change again later, or when Save is clicked. Change a setting and quit within ten seconds, and the change can be lost.
- **The settings screen marks the settings changed every frame.** It takes the resource mutably each frame it is open, and Bevy counts that as a change. While the screen shows, the settings are applied every frame and saved every ten seconds, changed or not. This masks the first problem for as long as the screen stays open.
- **The master volume does nothing.** There is no audio yet.
- **Every field is required in the file.** After a field is added to `GameSettings`, older files no longer parse, and the game starts from the defaults.

## Interface

The interface is of two kinds. The menu and the terrain panel are egui windows. The compass, the performance readouts and the debug overlays are Bevy UI nodes, most of them text in the VT323 font.

- **Menu** (`ui/menu.rs`). `MenuState` says which screen shows: `Closed`, `Main` or `Settings`. Screens change only through `NavigateMenu`, never by writing the state, because the observer of that event also moves the cursor. The world keeps running behind the menu.
- **Terrain panel** (`ui/terrain_config.rs`). An egui window that shows whenever the menu is open. [The terrain guide](terrain-generation.md#the-terrain-panel) describes it.
- **Compass** (`ui/compass.rs`). A strip of texture across the top, drawn by a UI material whose shader scrolls it to the camera's yaw. North is +X.
- **Performance readouts** (`ui/instrument.rs`). Bevy's FPS overlay, coloured by the frame rate, and a frame time label built the same way and placed beside the overlay's graph.
- **Debug overlays** (`ui/debug/`). Three text lines toggled by F1 to F3 (camera, chunk, voxel under the centre of the view), a speed bar and an outline around the camera's chunk.

The debug overlays don't read the camera directly. `fly_controller` copies the camera's transforms and speed into `ControllerSpatialData` every 100 ms, and the debug UI copies that again into its own `DebugUiConfig`. The second copy is a leftover: the overlays could read the first.

A value becomes editable in the terrain panel by implementing `ui::InspectorUi`, whose one method draws the value's egui widgets and returns whether it changed. `ui::DisplayUi` adds a window title and a list of named parts.

## Conventions

- One voxel is one world unit. +Y is up.
- North is +X, east +Z, south -X and west -Z. The compass and the sun's path agree on this.
- The camera's yaw is zero looking along -Z, which is west, and grows as it turns left.
- Sea level is y = 0. Terrain exists from y = -255 to y = 255.
- A chunk is 32 voxels on a side at LOD level 0.

## Known limitations

These are the places where the code doesn't yet do what it is meant to. Each is also noted on the item concerned in the code's documentation.

Terrain:

- **Seeds can't be changed in the terrain panel.** Its Seed fields edit a number that nothing builds the noise from. For the five 3D noises the seed is the only field, so their entries do nothing.
- **Ores don't vary.** The ore lists step at weirdness values from 10 to 22, but the weirdness passed in lies between -1 and 1. Every temperate biome gets marble, every arid one tin and every polar one coal.
- **The lava floor doesn't show.** The generator makes lava below y = -255, the intended floor of the world, but the voxel lookup and the fill hint both answer air there first.
- **Several biomes have placeholder surfaces**, picked only to tell the biomes apart: leaves, coal, wood, gold and platinum.
- **The cave tests are experimental.** What each does and its cut-off are still being tuned. Caves carved below sea level are air, not water.
- **Noise values leave the range -1 to 1**, because the noise parameters are set without the `noise` crate rescaling its output. The splines hold their end values there. The same shortcut caps a noise at six octaves: a seventh panics.
- **Water, ice, leaves and lava are opaque**, as no material is declared translucent.

Settings: see [Settings](#settings) above.

Leftovers, which work but serve no purpose now:

- The `ArcSwap` around the noise in `get_voxel_fn`. A plain `Arc` would do.
- The second copy of the camera snapshot, into `DebugUiConfig`, and that config's `speed` field, which nothing reads.
- `ConfigUpdateTracker::last_update`, written but never read, and `HeightMap::_set_spline`, never called.
- The left click that captures the cursor.
- `assets/textures/smol_voxel_atlas.png` and most of `assets/icons/`, which no code refers to.

Smaller things:

- The outline around the camera's chunk can't be switched off.
- Pressing Escape with the terrain panel open drops its unapplied edits.
- The window's title, "BevyCraft", is a placeholder.

## Planned

- Gameplay. What exists is the world to put it in.
- Terrain parameters loaded from a file. `assets/world_params.ron` is an early sketch of it that nothing reads yet.
- Web and Android builds. The window settings, the `webgl2` feature and the size-optimised `release` profile are in place for them. The page and the packaging are not.
- Proper surface blocks for every biome, and the lava floor.
- Settings that always reach their file without a Save button.

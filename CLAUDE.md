# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Repository and its dependency

This repo is the game (`xthreen/bevy_voxel_game`): edition 2024, Bevy 0.20. It depends by path on a sibling checkout, `../bevy_voxel_world` (a fork, `xthreen/bevy_voxel_world`, branch `gcd-0.20`, of the `splashdust/bevy_voxel_world` plugin). The two are separate git repos with their own `Cargo.lock` and `target/`; the parent directory is neither a git repo nor a Cargo workspace.

**Do not change anything in `../bevy_voxel_world` unless it becomes critical.** Solve problems in the game: through `VoxelWorldConfig`, the `VoxelWorld` system param and the library's other public API. If a library change seems unavoidable, stop and raise it with the user before editing there.

## Commands

```bash
cargo run --features dev     # dynamic linking for fast rebuilds
cargo run --release
cargo build --profile dist   # distribution build
cargo clippy --all-targets
cargo fmt
cargo doc --no-deps --document-private-items   # nearly every item is private
```

There are no tests. The `dev` feature turns on `bevy/dynamic_linking` and must leave the mimalloc global allocator off (see the comment in `src/main.rs`).

To see a change working in the running game, use the `run-gcd-voxel-game` skill (`.claude/skills/run-gcd-voxel-game/`). Its driver runs the game in a hidden desktop session, sends it keys and mouse input and saves screenshots, without opening a window on the user's desktop or touching their settings file.

## Architecture

`main.rs` builds the app and adds `MainPlugin` (`lib.rs`), which registers `AppState { Loading, Ready }` and one plugin per module: asset loading (`bevy_asset_loader`, moves the state to `Ready`), UI (egui menus, terrain config panel, debug overlays, compass), voxel world, environment, fly camera, and settings.

- `voxel/terrain_world.rs` is the game's `VoxelWorldConfig`: spawn distances, LOD choice, texture atlas and the voxel lookup delegate. `voxel/get_voxel_fn.rs` builds the per-chunk lookup closure, caching per-column data; it assumes the library's default chunk data shape (sample spacing `1 << lod_level`) and leaves padding unset above level 0 so those chunks draw skirts.
- `pcg/` is terrain generation: `WorldNoise` bundles the height maps (continents, erosion, peaks/valleys), biome maps and cave noises; `Generator2D` produces per-column data and `Generator3D` the voxel at a position. `TerrainWorld` holds it as `Arc<WorldNoise>`.
- Changing noise at runtime (the terrain config UI) triggers `ForceWorldRebuildEvent`, whose observer calls `VoxelWorld::regenerate_chunks`.
- `settings.rs` loads and saves `GameSettings` as RON at the platform config dir (`settings.ron`). It saves on an IO task once the settings have gone a second without changing, and once more as the app exits. There is no save button.

## Documentation

Every module and item has rustdoc. `README.md` covers building, controls and settings; `docs/architecture.md` covers how the modules fit together and lists the known limitations and leftovers; `docs/terrain-generation.md` covers the terrain pipeline with its numbers. When a change alters behaviour that these describe, update them in the same change, and remove a limitation from the lists once it is fixed.

## Reading bevy_voxel_world (reference only)

- `../bevy_voxel_world/GLOSSARY.md` defines the library's vocabulary (chunk key, LOD level, regenerate vs. remesh, face group, and so on); use its terms when talking about the library. `README.md` and the `examples/` show the public API in use.
- A game implements `VoxelWorldConfig` on a resource type `C` and adds `VoxelWorldPlugin::<C>::with_config(...)`; voxels are read and edited through the `VoxelWorld<C>` system param. The public surface is the re-exports in `src/lib.rs` (`prelude`, `custom_meshing`, `rendering`, `debug`, `edits`).
- Optional features the game can enable on the dependency: `light_propagation`, `sub_grids`, `dislodged_fragments`, `serde`, `navigation`, `trace`, `trace_tracy`. The game currently enables none.
- Inside: `streaming_policy.rs` decides which chunks to spawn and retire and at which LOD level; `chunk_lifecycle.rs` runs chunk tasks off the main thread (generate via the config's `voxel_lookup_delegate`, light, mesh) and publishes them; `voxel_edits.rs` stores edits and marks chunks stale; `meshing.rs` builds the meshes.

# gcd_voxel_game

A voxel game in the making, built on [Bevy](https://bevyengine.org) 0.20 and a fork of [`bevy_voxel_world`](https://github.com/splashdust/bevy_voxel_world).

So far it is the foundation of a game: procedurally generated terrain with biomes and caves, streamed around a free-flying camera at several levels of detail, under a sky with a day and night cycle. Gameplay is still to come. The name is a working title.

## Getting the code

The game depends on its voxel library by path, so the two repositories must sit side by side. The library is the fork [`xthreen/bevy_voxel_world`](https://github.com/xthreen/bevy_voxel_world) on its `gcd-0.20` branch, and its folder must be named `bevy_voxel_world`:

```bash
git clone https://github.com/xthreen/bevy_voxel_game.git gcd_voxel_game
git clone -b gcd-0.20 https://github.com/xthreen/bevy_voxel_world.git bevy_voxel_world
```

You need Rust 1.97.1 or later, which Bevy 0.20.1 requires, and the [system packages Bevy needs](https://bevyengine.org/learn/quick-start/getting-started/setup/) on your platform.

## Building and running

```bash
cargo run --features dev     # fastest rebuilds: links Bevy dynamically
cargo run --release          # optimised build
cargo build --profile dist   # distribution build
```

- `--features dev` is for development. It turns on Bevy's dynamic linking and leaves out the mimalloc allocator, which can't be combined with it.
- The `release` profile optimises for size, because it is the profile that web and Android builds will use. The `dist` profile optimises for speed.
- Under `cargo run` the game finds the `assets` folder in the repository. An executable run on its own needs the `assets` folder beside it.

Web and Android builds are planned. The window setup and the `release` profile are ready for them, but the repository doesn't hold an `index.html` or any packaging configuration yet.

## Controls

The game opens on its menu. **Resume** closes it and gives the mouse to the camera.

| Input | Action |
|---|---|
| Mouse | Look around |
| W, A, S, D | Fly forward, left, back and right |
| Space, Left Shift | Fly up and down, as the camera sees them |
| Mouse wheel | Change the flight speed, from 2 to 100 voxels per second |
| Esc | Open the menu and free the mouse. In the menu: back one screen, or close it |
| F1 | Show or hide the camera's position and rotation |
| F2 | Show or hide the chunk the camera is in |
| F3 | Show or hide the voxel under the centre of the view |
| F4 | Show or hide the outline around the chunk the camera is in |

The camera flies through terrain: there is no collision and no gravity yet.

## What is on screen

- A **compass** along the top. North is +X.
- The **frame rate** and **frame time** in the top left corner. The frame rate turns yellow under 60 and red under 30.
- A **speed bar** on the left edge.
- A green **outline** around the chunk the camera is in, once F4 switches it on.
- The **menu**, with a settings screen.
- The **terrain panel**, which shows whenever the menu is open. It edits the terrain's noise while the game runs: change a value, then **Apply** to regenerate the world with it, **Revert** to drop the change, or **Reset** to return to the default. A line under the buttons says whether changes are waiting to be applied. See [the terrain guide](docs/terrain-generation.md#the-terrain-panel).

## Settings

The settings screen sets the field of view, the mouse sensitivity, the window mode and a master volume, which does nothing yet since the game has no sound.

Settings take effect as you change them and save themselves: a second after the last change, and again as the game exits if anything is still unsaved. There is no Save button. They go to `settings.ron` in your platform's configuration folder. On Linux that is `~/.config/gcd_voxel_game/settings.ron`:

```ron
(
    fov: 45.0,
    mouse_sensitivity: 0.15,
    master_volume: 50.0,
    window_mode: Windowed,
)
```

The file is yours to edit. The game writes it with the defaults the first time it runs, so there is always one to read, and a setting left out of it takes its default. The game never writes over a file it can't read: when a setting next changes, it renames that file to `settings.ron.bak` and writes a new one. [The architecture guide](docs/architecture.md#settings) describes how saving works.

## Documentation

- [docs/architecture.md](docs/architecture.md): how the game is put together, and its known limitations.
- [docs/terrain-generation.md](docs/terrain-generation.md): how the terrain is made, with its numbers.
- The code's own documentation, which covers every module and item:

  ```bash
  cargo doc --no-deps --document-private-items --open
  ```

  Nearly everything in the crate is private, so `--document-private-items` is needed to see more than one page.

## Layout

```text
src/
  main.rs            the executable: window, Bevy's plugins, the icon
  lib.rs             MainPlugin and the app's state
  loading.rs         asset loading, and the compass's material
  environment.rs     sun, day cycle and fog colour
  fly_controller.rs  the camera and its controls
  settings.rs        the player's settings and their file
  voxel/             the voxel world's configuration and voxel lookup
  pcg/               terrain generation
  ui/                menu, terrain panel, compass, readouts, debug overlays
assets/
  fonts/             VT323, the game's font
  shaders/           the compass's shader
  textures/          the voxel texture atlas and the compass strip
  icons/             the window icon, and icons that nothing uses yet
  world_params.ron   terrain parameters, not read yet (see the terrain guide)
docs/                the guides
```

## Licence

The repository is under CC0 1.0 Universal: see [LICENSE](LICENSE). The VT323 font has its own licence, the SIL Open Font License, in [assets/fonts/VT323/OFL.txt](assets/fonts/VT323/OFL.txt).

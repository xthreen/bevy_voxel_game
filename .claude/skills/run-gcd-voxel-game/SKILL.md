---
name: run-gcd-voxel-game
description: Build, run and drive gcd_voxel_game, the Bevy voxel game. Use when asked to run, start or launch the game, take a screenshot of it, click through its menu, settings screen or terrain panel, press its keys, fly the camera, or check that a change works in the running game.
---

The game is a windowed Bevy app that needs a GPU and real keyboard and mouse input. Drive it with `.claude/skills/run-gcd-voxel-game/driver.py`. The driver runs the game in a hidden KWin session with an X server of its own, sends keys and mouse input to it, and saves the window as PNG files. Nothing shows on the desktop of whoever is logged in, their pointer isn't moved, and their real settings file isn't touched.

All paths are relative to the repository root.

## Prerequisites

The driver needs `kwin_wayland`, `Xwayland`, `dbus-run-session` and `python3`, plus the libX11 and libXtst libraries. It uses no Python packages. Nothing had to be installed for it on the machine it was written on: Ubuntu 26.04 with KDE Plasma 6.6, an NVIDIA GPU and Rust 1.97. There the tools come from the packages `kwin-wayland`, `xwayland`, `dbus-daemon`, `libx11-6` and `libxtst6`.

```bash
command -v kwin_wayland Xwayland dbus-run-session python3 cargo
```

The game depends by path on a sibling checkout, `../bevy_voxel_world` (see `CLAUDE.md`).

## Run (agent path)

Build, start the hidden session and launch the game. `--fresh` empties the game's scratch settings folder first, so every run starts from the defaults.

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py start --fresh
```

`start` returns once the assets have loaded, which takes about two seconds when the build is up to date. The terrain keeps streaming in for a few seconds after that. Then send input and take screenshots:

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py do "wait 2" "ss opening"
```

`ss` prints the PNG's path. **Read the PNG**: it is the only way to see what the game did.

Several commands run in one go from stdin, one a line:

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py do - <<'EOF'
key Escape        # close the menu: the camera takes the mouse
look 660 -110     # turn right and up, to face the camera's own chunk
key F4            # chunk outline on
key F1            # camera line on
hold w 1.5        # fly forward
scroll 3          # speed up
wait 0.5
ss flying
EOF
```

A single command needs no `do`:

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py key Escape
python3 .claude/skills/run-gcd-voxel-game/driver.py status
python3 .claude/skills/run-gcd-voxel-game/driver.py log 5
```

Stop everything when done. This closes the game as its window's close button would, and ends the hidden session:

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py stop
```

| Command | What it does |
|---|---|
| `start [--fresh] [--no-build]` | `cargo build --features dev`, start the session, launch the game, wait for it to load |
| `stop` | Close the game and end the session |
| `quit` | Close the game only. The session stays up |
| `launch [--fresh] [--no-build]` | Launch the game again in the running session |
| `status`, `log [N]` | What is running; the last N lines of the game's output |
| `do "<cmd>" ...`, `do -` | Run input commands in order |
| `key K`, `hold K SECS`, `keydown K`, `keyup K` | Keys, by X keysym name: `Escape`, `F4`, `w`, `space`, `Shift_L` |
| `click X Y`, `drag X1 Y1 X2 Y2`, `move X Y` | Pointer, in pixels from the window's top left corner |
| `look DX DY` | Relative mouse motion, which turns the camera |
| `scroll N` | Wheel steps: up, or down if negative |
| `wait SECS`, `ss [NAME]`, `waitlog REGEX [SECS]` | Pause; screenshot; wait for the game's log to match |

Everything lands in `target/run-skill/`, which git ignores:

- `shots/` holds the screenshots.
- `game.log` is the game's output and `kwin.log` the hidden session's.
- `config/gcd_voxel_game/settings.ron` is the game's settings file.

### Where things are

The window is 1280 by 720. These positions were clicked in the build this was written against. Take a screenshot first, since they move when the UI changes.

| Screen | Control | Position |
|---|---|---|
| Main menu | Resume, Settings, Quit to Desktop | (640, 323), (640, 360), (640, 417) |
| Settings | Field of View slider | y = 305, from x = 691 to 791 |
| Settings | Back | (450, 494) |
| Terrain panel | Octaves slider | y = 182, from x = 217 to 317 |
| Terrain panel | Apply, Revert, Reset | (59, 353), (145, 353), (231, 353) |

### Settings file checks

To test how the game loads a settings file, close the game, write the file, and launch again without `--fresh`:

```bash
python3 .claude/skills/run-gcd-voxel-game/driver.py quit
printf 'not ron at all' > target/run-skill/config/gcd_voxel_game/settings.ron
python3 .claude/skills/run-gcd-voxel-game/driver.py launch --no-build
python3 .claude/skills/run-gcd-voxel-game/driver.py do "waitlog 'parse the settings'" "click 640 360" "wait 0.5" "drag 701 305 760 305" "waitlog 'Settings saved'"
ls target/run-skill/config/gcd_voxel_game/
```

## Run (human path)

`cargo run --features dev` opens the window on your own desktop, on the menu. Resume or Escape gives the mouse to the camera, and Quit to Desktop ends it. `README.md` has the controls.

## Checks

There are no tests. These are the checks:

```bash
cargo fmt --check
cargo clippy --all-targets
cargo doc --no-deps --document-private-items
```

## Gotchas

- **The game opens on its menu.** `look`, the movement keys and `scroll` do nothing until the menu is closed with `key Escape`. Escape again opens it.
- **The chunk outline (F4) starts out of view.** The camera starts at (0, 64, 0), which is a corner of its chunk, looking west, away from the chunk. Turn towards it with `look 660 -110` before judging whether the outline shows.
- **The frame rate reads about 60.** The hidden screen refreshes at 60 Hz. It is not a slowdown.
- **The game writes `settings.ron` a second after it loads** when there is none. A check that needs "no file" has about a second to look.
- **`waitlog` matches the whole log since launch.** A line from an earlier step satisfies it at once. Each `launch` starts the log afresh.
- **Keys and buttons are released when a `do` ends.** To hold one across several steps, keep the steps in one `do`, or use `hold`.
- **Don't run the game on the live desktop to check a change.** With plain `cargo run`, the window opens in front of the user and their clicks land in it: while this skill was being written, the menu closed and the settings screen opened between two screenshots. The driver sends nothing to the desktop's own X display, on purpose.

## Troubleshooting

- **`the hidden session's X server on :1 didn't answer`**, with `kwin_xwl: Xwayland process failed to start` in `target/run-skill/kwin.log`: the session's runtime folder has too long a path. KWin makes a socket in it, and a socket's path can't pass 107 bytes. The driver uses a short folder inside `$XDG_RUNTIME_DIR`. If that variable is unset or long, set `RUN_RUNTIME_DIR` to a folder with a path of 70 bytes or less.
- **`kwin.log` is full of `xdg-desktop-portal` and Qt platform plugin errors**: harmless. The portal's helpers try to open windows and can't in the hidden session.
- **`error setting XSETTINGS` in the game's log**: harmless.
- **`the game is already running`** from `start` or `launch`: an earlier run is still up. `quit` or `stop` it first.

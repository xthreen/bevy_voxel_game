//! The player's settings: the [`GameSettings`] resource, applying it to the
//! camera and the window, and keeping its file up to date.
//!
//! The settings load once, on entering [`AppState::Ready`]. From then on a
//! change to the resource is applied by the next frame and reaches the file
//! without being asked. There is no save button.
//!
//! 1. [`apply_settings`] runs whenever [`GameSettings`] has changed. It
//!    applies the settings and schedules a save.
//! 2. [`autosave_settings`] writes the file on the IO task pool once the
//!    settings have gone [`SAVE_DELAY`] without another change. Dragging a
//!    slider therefore writes the file once, when the dragging stops.
//! 3. [`save_settings_on_exit`] writes whatever is still unsaved as the app
//!    exits, so a change made just before quitting isn't lost.
//!
//! [`SettingsFile`] remembers what the file holds, and a save is skipped
//! when the settings already match it.
//!
//! A file the game can't read or parse is never written over, since the
//! player may have written it by hand. The save that would replace it moves
//! it aside first, to `settings.ron.bak`.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use bevy::{
    app::OnAppExitSystems,
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, futures::check_ready},
    window::{PrimaryWindow, WindowMode},
};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::{AppState, fly_controller::FlyController};

/// How long the settings must go unchanged before they are saved.
const SAVE_DELAY: Duration = Duration::from_secs(1);
/// How long to wait before trying again after a save has failed.
const SAVE_RETRY_DELAY: Duration = Duration::from_secs(10);

/// Adds the [`GameSettings`] resource, its load on entering
/// [`AppState::Ready`], and the systems that apply and save it.
///
/// None of them runs before [`AppState::Ready`]. Until the file has been
/// loaded the resource holds the defaults, and saving those would overwrite
/// the player's settings.
pub struct ConfigManagerPlugin;

impl Plugin for ConfigManagerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameSettings::default())
            .init_resource::<SettingsFile>()
            .add_systems(OnEnter(AppState::Ready), load_settings)
            .add_systems(
                Update,
                (
                    apply_settings.run_if(resource_changed::<GameSettings>),
                    autosave_settings,
                )
                    .run_if(in_state(AppState::Ready)),
            )
            .add_systems(
                Last,
                save_settings_on_exit
                    .in_set(OnAppExitSystems)
                    .run_if(on_message::<AppExit>)
                    .run_if(in_state(AppState::Ready)),
            );
    }
}

/// What the game knows of the settings file, and the save in progress.
#[derive(Resource, Default)]
struct SettingsFile {
    /// The settings the file holds: the ones last read from it or written to
    /// it. `None` when there is no file, in which case the first save writes
    /// one. A file that couldn't be read or parsed counts as holding the
    /// defaults, which keeps it from being replaced until a setting changes.
    on_disk: Option<GameSettings>,
    /// Whether the file is one that couldn't be read or parsed. The next
    /// save moves such a file aside before it writes, and a save that worked
    /// clears this.
    unloaded: bool,
    /// When to save next, as a time on the [`Real`] clock. A change to the
    /// settings sets it, and so does a save that failed.
    save_at: Option<Duration>,
    /// The save that is running, with the settings it is writing. The task
    /// returns whether the write worked.
    saving: Option<(Task<bool>, GameSettings)>,
}

/// Replaces the default settings with the ones in the settings file, if
/// there is one.
///
/// A field the file leaves out takes its default, so a file from before a
/// setting was added still loads. A file that can't be read or parsed is
/// ignored, and the defaults stay. Such a file may hold settings worth
/// rescuing, as a file written by hand with a slip in it does, so it is never
/// written over. It is recorded as holding the defaults, so it stays where
/// it is until a setting changes, and the save that follows the change moves
/// it aside before writing the new file.
///
/// Either way the settings are marked as changed. Their change from being
/// inserted has long gone unseen by now, since [`apply_settings`] doesn't
/// run while the assets load. Without the mark, a game that found no file
/// would never apply its defaults, or write them to a file.
fn load_settings(mut settings: ResMut<GameSettings>, mut file: ResMut<SettingsFile>) {
    settings.set_changed();

    let path = settings_path();
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => {
            warn!("Couldn't read the settings at {path:?}, so the defaults stay: {e}");
            file.on_disk = Some(GameSettings::default());
            file.unloaded = true;
            return;
        }
    };
    match ron::from_str::<GameSettings>(&contents) {
        Ok(loaded) => {
            info!("Settings loaded from {path:?}");
            *settings = loaded;
            file.on_disk = Some(loaded);
        }
        Err(e) => {
            warn!("Couldn't parse the settings at {path:?}, so the defaults stay: {e}");
            file.on_disk = Some(GameSettings::default());
            file.unloaded = true;
        }
    }
}

/// Applies the settings and schedules a save: the field of view goes to the
/// camera's perspective projection and the window mode to the primary
/// window.
///
/// The other settings need no applying. The camera reads the mouse
/// sensitivity as it turns, and nothing uses the master volume.
///
/// Each run puts the save [`SAVE_DELAY`] ahead of now, which is what holds
/// the save back while a setting keeps changing.
fn apply_settings(
    settings: Res<GameSettings>,
    time: Res<Time<Real>>,
    mut file: ResMut<SettingsFile>,
    mut camera_query: Query<&mut Projection>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Ok(mut projection) = camera_query.single_mut()
        && let Projection::Perspective(ref mut perspective) = *projection
    {
        perspective.fov = settings.fov.to_radians();
    }

    if let Ok(mut window) = windows.single_mut() {
        window.mode = settings.window_mode.into();
    }

    file.save_at = Some(time.elapsed() + SAVE_DELAY);
}

/// Saves the settings once the scheduled time has come, on the IO task pool.
///
/// Only one save runs at a time. A save that falls due while another runs
/// waits for it, and a save that fails is tried again after
/// [`SAVE_RETRY_DELAY`]. Nothing is written when the settings already match
/// the file.
fn autosave_settings(
    settings: Res<GameSettings>,
    time: Res<Time<Real>>,
    mut file: ResMut<SettingsFile>,
) {
    if let Some((task, written)) = &mut file.saving {
        let Some(saved) = check_ready(task) else {
            return;
        };
        let written = *written;
        file.saving = None;
        if saved {
            file.on_disk = Some(written);
            file.unloaded = false;
        } else {
            file.save_at = Some(time.elapsed() + SAVE_RETRY_DELAY);
        }
    }

    if file.save_at.is_none_or(|save_at| time.elapsed() < save_at) {
        return;
    }
    file.save_at = None;

    let to_write = *settings;
    if file.on_disk == Some(to_write) {
        return;
    }
    let keep_old = file.unloaded;
    let task = IoTaskPool::get().spawn(async move { write_settings(&to_write, keep_old) });
    file.saving = Some((task, to_write));
}

/// Writes the settings before the app exits, if the file doesn't have them
/// yet. It runs in the frame an [`AppExit`] is written, after the systems
/// that write one when the window closes.
///
/// It waits for a save that is still running, then writes on the main
/// thread, since the IO task pool may not get to run another task before
/// the process ends.
fn save_settings_on_exit(settings: Res<GameSettings>, mut file: ResMut<SettingsFile>) {
    if let Some((task, written)) = file.saving.take()
        && block_on(task)
    {
        file.on_disk = Some(written);
        file.unloaded = false;
    }
    if file.on_disk != Some(*settings) && write_settings(&settings, file.unloaded) {
        file.on_disk = Some(*settings);
        file.unloaded = false;
    }
}

/// Writes `settings` to the settings file as pretty-printed RON, and returns
/// whether that worked. A failure is logged.
///
/// The text goes to a temporary file beside the settings file, which is then
/// renamed over it. A write that fails part-way therefore leaves the old
/// file whole.
///
/// With `keep_old`, the file that is there now isn't written over: it is
/// moved aside first, by [`move_aside`]. If it can't be moved, nothing is
/// written.
fn write_settings(settings: &GameSettings, keep_old: bool) -> bool {
    let path = settings_path();
    let write = || -> io::Result<()> {
        let contents = ron::ser::to_string_pretty(settings, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?;
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::other("the settings path has no parent directory"))?;
        fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        file.write_all(contents.as_bytes())?;
        if keep_old {
            move_aside(&path)?;
        }
        file.persist(&path).map_err(|e| e.error)?;
        Ok(())
    };
    match write() {
        Ok(()) => {
            info!("Settings saved at {path:?}");
            true
        }
        Err(e) => {
            error!("Failed to save the settings at {path:?}: {e}");
            false
        }
    }
}

/// Renames the file at `path` out of the way and logs its new name. Does
/// nothing when there is no such file.
///
/// The new name is the old one with `.bak` added. Where a file moved aside
/// earlier has that name, it is `.bak.1`, then `.bak.2` and so on, so that
/// file isn't written over either.
fn move_aside(path: &Path) -> io::Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    let mut number = 0;
    let aside = loop {
        let mut name = path.as_os_str().to_owned();
        name.push(".bak");
        if number > 0 {
            name.push(format!(".{number}"));
        }
        let aside = PathBuf::from(name);
        if !aside.try_exists()? {
            break aside;
        }
        number += 1;
    };
    fs::rename(path, &aside)?;
    warn!("The settings at {path:?} couldn't be loaded, so that file is kept as {aside:?}");
    Ok(())
}

/// A window mode that can be saved: Bevy's [`WindowMode`] without its choice
/// of monitor and video mode.
///
/// Converting back to a [`WindowMode`] picks the monitor the window is on
/// and that monitor's current video mode.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum LocalWindowMode {
    /// An ordinary window.
    #[default]
    Windowed,
    /// A borderless window that covers the monitor.
    BorderlessFullscreen,
    /// Exclusive fullscreen.
    Fullscreen,
}

impl From<WindowMode> for LocalWindowMode {
    fn from(value: WindowMode) -> Self {
        match value {
            WindowMode::Windowed => LocalWindowMode::Windowed,
            WindowMode::BorderlessFullscreen(_) => LocalWindowMode::BorderlessFullscreen,
            WindowMode::Fullscreen(..) => LocalWindowMode::Fullscreen,
        }
    }
}

impl From<LocalWindowMode> for WindowMode {
    fn from(value: LocalWindowMode) -> Self {
        match value {
            LocalWindowMode::Windowed => WindowMode::Windowed,
            LocalWindowMode::BorderlessFullscreen => {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            }
            LocalWindowMode::Fullscreen => {
                WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current)
            }
        }
    }
}

/// The player's settings, as the game holds them and as `settings.ron`
/// stores them.
///
/// A field the file leaves out takes its default from
/// [`GameSettings::default`], so a file written before a field was added
/// still loads.
#[derive(Asset, Clone, Copy, Debug, TypePath, Resource, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GameSettings {
    /// The camera's vertical field of view, in degrees.
    pub fov: f32,
    /// How fast the mouse turns the camera: hundredths of a radian for each
    /// unit of mouse motion.
    pub mouse_sensitivity: f32,
    /// The master volume, in percent. Not used yet: the game has no audio.
    pub master_volume: f32,
    /// How the window fills the screen.
    pub window_mode: LocalWindowMode,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            fov: 45.0,
            mouse_sensitivity: FlyController::MOUSE_SENSITIVITY,
            master_volume: 50.0,
            window_mode: WindowMode::Windowed.into(),
        }
    }
}

/// The path of the settings file.
///
/// It is `settings.ron` in the platform's config directory for this package,
/// which on Linux is `~/.config/gcd_voxel_game/`. Where the platform has no
/// such directory, it is `assets/settings.ron` under the working directory.
fn settings_path() -> PathBuf {
    ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))
        .map(|proj_dirs| proj_dirs.config_dir().join("settings.ron"))
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("assets")
                .join("settings.ron")
        })
}

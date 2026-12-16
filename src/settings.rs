//! The player's settings: the [`GameSettings`] resource, applying it to the
//! camera and the window, and keeping its file up to date.
//!
//! The settings load once, on entering [`AppState::Ready`]. From then on a
//! change to the resource is applied by the next frame and saved without
//! being asked, through a chain of events:
//!
//! 1. [`settings_application_system`] runs whenever [`GameSettings`] has
//!    changed. It applies the settings and triggers [`ConfigUpdate`].
//! 2. [`config_save_dispatcher`] answers that with [`SaveSettings`], unless a
//!    save is running or one started in the last ten seconds.
//! 3. [`handle_save_settings`] writes the file on the IO task pool.
//!
//! Saving on change is the intended design. The Save button in the settings
//! menu, which triggers [`SaveSettings`] itself, is a leftover.
//!
//! # Known limitations
//!
//! - A change made within ten seconds of the last save isn't written until
//!   the settings change again, since nothing retries a skipped save. Until
//!   that is fixed, the Save button is the only way to write such a change
//!   at once.
//! - Bevy counts any mutable access as a change, and the settings menu takes
//!   one every frame it is open. So while that menu shows, the settings are
//!   applied every frame and saved every ten seconds, changed or not.
//! - [`GameSettings::master_volume`] is saved and shown but does nothing:
//!   the game has no audio yet.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy::{
    prelude::*,
    tasks::IoTaskPool,
    window::{PrimaryWindow, WindowMode},
};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::{AppState, fly_controller::FlyController};

/// Adds the [`GameSettings`] resource, its load on entering
/// [`AppState::Ready`], and the systems and observers that apply and save
/// it.
pub struct ConfigManagerPlugin;

impl Plugin for ConfigManagerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameSettings::default())
            .insert_resource(ConfigUpdateTracker {
                last_update: None,
                last_saved: None,
                pending_save: Arc::new(AtomicBool::new(false)),
            })
            .add_observer(handle_save_settings)
            .add_observer(config_update_observer)
            .add_observer(config_save_dispatcher)
            .add_systems(OnEnter(AppState::Ready), setup)
            .add_systems(
                Update,
                (settings_application_system.run_if(resource_changed::<GameSettings>))
                    .run_if(in_state(AppState::Ready)),
            );
    }
}

/// Replaces the default settings with the ones in the settings file, if
/// there is one.
///
/// A file that can't be read or parsed is ignored: the defaults stay, and
/// the next save writes them over it.
fn setup(mut settings: ResMut<GameSettings>) {
    let path = get_settings_path();
    if !path.exists() {
        return;
    }
    info!("Settings found at path: {:?}", &path);
    if let Ok(contents) = fs::read_to_string(path)
        && let Ok(config) = ron::from_str::<GameSettings>(&contents)
    {
        *settings = config;
    }
}

/// Applies the settings, then triggers [`ConfigUpdate`]: the field of view
/// goes to the camera's perspective projection and the window mode to the
/// primary window.
///
/// The other settings need no applying. The camera reads the mouse
/// sensitivity as it turns, and nothing uses the master volume.
pub fn settings_application_system(
    settings: Res<GameSettings>,
    mut camera_query: Query<&mut Projection>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    if let Ok(mut projection) = camera_query.single_mut()
        && let Projection::Perspective(ref mut perspective) = *projection
    {
        perspective.fov = settings.fov.to_radians();
    }

    if let Ok(mut window) = windows.single_mut() {
        window.mode = settings.window_mode.into();
    }

    commands.trigger(ConfigUpdate)
}

/// Asks for the settings to be written to their file now.
///
/// [`config_save_dispatcher`] triggers it after a change to the settings,
/// and the settings menu's Save button triggers it directly.
#[derive(Event)]
pub struct SaveSettings;

/// Writes the settings file on the IO task pool.
///
/// It does nothing when the settings haven't changed since this observer
/// last ran, or while an earlier write is still running. The task writes a
/// temporary file beside the settings file and renames it over it, so a
/// write that fails part-way leaves the old file whole.
pub fn handle_save_settings(
    _on: On<SaveSettings>,
    settings: Res<GameSettings>,
    mut tracker: ResMut<ConfigUpdateTracker>,
    mut is_saving_opt: Local<Option<Arc<AtomicBool>>>,
    mut dirty: Local<bool>,
) {
    *dirty = settings.is_changed();
    // The flag the save task clears when it finishes. The tracker gets the
    // same flag, so the dispatcher can see a save in progress.
    let is_saving = is_saving_opt.get_or_insert_with(|| Arc::new(AtomicBool::new(false)));
    tracker.pending_save = is_saving.clone();

    // Save only if the settings need it and no save task is running.
    if *dirty && !is_saving.load(Ordering::Relaxed) {
        *dirty = false;
        is_saving.store(true, Ordering::Relaxed); // Lock

        let is_saving_clone = is_saving.clone();
        tracker.last_saved = Some(std::time::Instant::now());
        let contents = settings.to_string();

        // The task owns everything it needs, so it can outlive this system.
        IoTaskPool::get()
            .spawn(async move {
                let path_in = get_settings_path();
                let parent = path_in.parent().unwrap();

                // Gracefully handle temp file creation failure
                let path = match tempfile::NamedTempFile::new_in(parent) {
                    Ok(f) => f.into_temp_path(),
                    Err(e) => {
                        error!("Failed to create temporary file: {}", e);
                        is_saving_clone.store(false, Ordering::Relaxed); // Release lock
                        return;
                    }
                };

                let tmp = fs::write(&path, contents).map_err(|e| {
                    error!("Failed to write settings to temporary file: {}", e);
                    e
                });

                if tmp.is_ok()
                    && let Err(e) = fs::rename(&path, &path_in)
                {
                    error!("Failed to rename temporary settings file: {}", e);
                }

                info!("Settings saved at path: {:?}", &path_in);
                // Release lock when finished
                is_saving_clone.store(false, Ordering::Relaxed);
            })
            .detach();
    }
}

/// Triggered once the settings have been applied: the cue to consider
/// saving them.
#[derive(Event)]
struct ConfigUpdate;

/// What the save chain remembers from one event to the next.
#[derive(Resource)]
pub struct ConfigUpdateTracker {
    /// When the settings were last applied. Written, but nothing reads it
    /// yet.
    last_update: Option<std::time::Instant>,
    /// When the last save started.
    last_saved: Option<std::time::Instant>,
    /// True while a save task is running.
    pending_save: Arc<AtomicBool>,
}

/// Records when the settings were last applied.
fn config_update_observer(_on: On<ConfigUpdate>, mut tracker: ResMut<ConfigUpdateTracker>) {
    tracker.last_update = Some(std::time::Instant::now());
}

/// Triggers [`SaveSettings`] after the settings were applied, at most once
/// every ten seconds and never while a save is running.
///
/// A skipped save isn't retried: see the limitations in the
/// [module docs](self).
fn config_save_dispatcher(
    _on: On<ConfigUpdate>,
    tracker: Res<ConfigUpdateTracker>,
    mut commands: Commands,
) {
    // If there's a pending save, we skip dispatching a new one
    if tracker.pending_save.load(Ordering::Relaxed) {
        return;
    }

    // If the last save started less than ten seconds ago, we skip this one
    if let Some(last_saved) = tracker.last_saved
        && last_saved.elapsed() < std::time::Duration::from_secs(10)
    {
        return;
    }

    // Otherwise, we trigger a save
    commands.trigger(SaveSettings);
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
/// Every field is required in the file: after a field is added here, an
/// older file no longer parses, and the game starts from the defaults.
#[derive(Asset, Clone, Copy, Debug, TypePath, Resource, Serialize, Deserialize, PartialEq)]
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

/// Formats the settings as pretty-printed RON, the text of the settings
/// file. Settings that fail to serialise format as an empty string.
impl std::fmt::Display for GameSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s =
            ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).unwrap_or_default();
        write!(f, "{}", s)
    }
}

/// The path of the settings file, after creating its directory if needed.
///
/// It is `settings.ron` in the platform's config directory for this package,
/// which on Linux is `~/.config/gcd_voxel_game/`. Where the platform has no
/// such directory, it is `assets/settings.ron` under the working directory.
fn get_settings_path() -> PathBuf {
    let path = ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))
        .map(|proj_dirs| proj_dirs.config_dir().join("settings.ron"))
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("assets")
                .join("settings.ron")
        });

    if let Some(parent) = path.parent()
        && let Err(e) = fs::create_dir_all(parent)
    {
        error!("Failed to create settings directory: {}", e);
    }

    path
}

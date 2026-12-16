//! The camera and its free-flight controls.
//!
//! The camera is the one the voxel world streams chunks around, and it
//! carries the atmosphere, the fog and the post-processing.
//!
//! The controls are live while the cursor is captured: the mouse looks
//! around, W, A, S and D move, Space and Left Shift go up and down, and the
//! mouse wheel changes the speed. Closing the menu captures the cursor, and
//! Escape releases it as it opens the menu (see [`crate::ui`]). A left click
//! captures it too, whenever no menu is open and it is free.
//!
//! There is no collision and no gravity: the camera flies through terrain.

use core::time::Duration;

use bevy::{
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{MouseMotion, MouseWheel},
    light::{Atmosphere, AtmosphereEnvironmentMapLight, atmosphere::ScatteringMedium},
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use bevy_egui::EguiContexts;
use bevy_voxel_world::prelude::VoxelWorldCamera;

use crate::{AppState, settings::GameSettings, ui::MenuState, voxel::TerrainWorld};

/// Spawns the camera at startup and, from [`AppState::Ready`] on, runs its
/// controls and keeps [`ControllerSpatialData`] fresh.
pub struct FlyControllerPlugin;

impl Plugin for FlyControllerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ControllerSpatialData::default())
            .add_systems(Startup, setup)
            .add_systems(
                PreUpdate,
                (update_controller_transforms, update_controller_speed)
                    .run_if(in_state(AppState::Ready)),
            )
            .add_systems(
                Update,
                (
                    mouse_capture,
                    (camera_look, camera_move, camera_speed).run_if(is_camera_captured),
                )
                    .run_if(in_state(AppState::Ready)),
            );
    }
}

/// A snapshot of the camera's transforms and speed, taken every
/// `refresh_interval` instead of every frame.
///
/// The debug overlays show this snapshot, so they change ten times a second
/// instead of every frame. They don't read it here, though: the debug UI
/// copies it into its own config first, a second step left over from an
/// earlier design.
#[derive(Resource)]
pub struct ControllerSpatialData {
    /// The camera's global transform at the last refresh.
    pub global_transform: GlobalTransform,
    /// The camera's local transform at the last refresh. The camera has no
    /// parent, so it places the camera in the world too.
    pub transform: Transform,
    /// The controller's speed at the last refresh, in voxels per second.
    pub speed: f32,
    /// The time between refreshes, in seconds.
    refresh_interval: f32,
}

impl Default for ControllerSpatialData {
    fn default() -> Self {
        Self {
            global_transform: GlobalTransform::IDENTITY,
            transform: Transform::IDENTITY,
            speed: FlyController::SPEED_INITIAL,
            refresh_interval: Duration::from_millis(100).as_secs_f32(),
        }
    }
}

/// Run condition: whether the fly controller has captured the cursor.
fn is_camera_captured(query: Query<&FlyController>) -> bool {
    query.single().map(|c| c.captured).unwrap_or(false)
}

/// Copies the camera's transforms into [`ControllerSpatialData`], once per
/// refresh interval.
fn update_controller_transforms(
    camera_query: Query<(&GlobalTransform, &Transform), With<VoxelWorldCamera<TerrainWorld>>>,
    time: Res<Time>,
    mut spatial_data: ResMut<ControllerSpatialData>,
    mut elapsed: Local<f32>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < spatial_data.refresh_interval {
        return;
    }
    *elapsed = 0.0;

    let Ok((cam_gtf, cam_transform)) = camera_query.single() else {
        return;
    };

    spatial_data.global_transform = *cam_gtf;
    spatial_data.transform = *cam_transform;
}

/// Copies the controller's speed into [`ControllerSpatialData`], once per
/// refresh interval.
fn update_controller_speed(
    query: Query<&FlyController, With<Camera3d>>,
    time: Res<Time>,
    mut spatial_data: ResMut<ControllerSpatialData>,
    mut elapsed: Local<f32>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < spatial_data.refresh_interval {
        return;
    }
    *elapsed = 0.0;

    let Ok(controller) = query.single() else {
        return;
    };

    spatial_data.speed = controller.speed;
}

/// The state of the fly controls, on the camera entity.
#[derive(Component)]
pub struct FlyController {
    /// The flight speed, in voxels per second.
    pub speed: f32,
    /// Whether the cursor is locked to the window and the controls are live.
    /// The menu sets it too, as it opens and closes.
    pub captured: bool,
    /// The heading in radians, about +Y. At zero the camera looks along -Z,
    /// which is west, and the angle grows as the camera turns left.
    pub yaw: f32,
    /// The angle above the horizon in radians, kept within about 88° of
    /// level so the camera never flips over.
    pub pitch: f32,
}

impl FlyController {
    /// The default of
    /// [`GameSettings::mouse_sensitivity`](crate::settings::GameSettings::mouse_sensitivity).
    pub const MOUSE_SENSITIVITY: f32 = 0.15;
    /// The slowest flight speed, in voxels per second.
    pub const SPEED_MIN: f32 = 2.0;
    /// The fastest flight speed, in voxels per second.
    pub const SPEED_MAX: f32 = 100.0;
    /// How much one unit of mouse wheel scroll changes the speed, in voxels
    /// per second.
    pub const SPEED_STEP: f32 = 2.0;
    /// The flight speed at startup, in voxels per second.
    pub const SPEED_INITIAL: f32 = 10.0;
}

impl Default for FlyController {
    fn default() -> Self {
        FlyController {
            speed: FlyController::SPEED_INITIAL,
            captured: false,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

/// Spawns the atmosphere and the camera, 64 voxels above the world's origin
/// and looking west.
fn setup(mut commands: Commands, mut scattering_mediums: ResMut<Assets<ScatteringMedium>>) {
    // The atmosphere is a planet entity of its own, which its hook centres
    // below the origin. Cameras with `AtmosphereSettings` render it.
    commands.spawn(Atmosphere::earth(
        scattering_mediums.add(ScatteringMedium::earth(256, 256)),
    ));
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 64.0, 0.0),
        VoxelWorldCamera::<TerrainWorld>::default(),
        FlyController::default(),
        Msaa::Sample4,
        AtmosphereSettings::default(),
        // Ambient light and reflections from the sky, which follow the sun.
        AtmosphereEnvironmentMapLight::default(),
        // The environment plugin sets its colour from the time of day.
        DistanceFog {
            falloff: FogFalloff::Atmospheric {
                extinction: Vec3::new(1.0, 1.0, 1.0) * 0.00025,
                inscattering: Vec3::new(0.5, 0.6, 0.8) * 0.00025,
            },
            ..default()
        },
        Exposure::SUNLIGHT,
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
    ));
}

/// Captures the cursor on a left click that neither egui nor an open menu
/// claims, and releases it on Escape.
fn mouse_capture(
    mouse_button_input: Res<ButtonInput<MouseButton>>,
    key_input: Res<ButtonInput<KeyCode>>,
    menu_state: Res<MenuState>,
    mut primary_cursor_options: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut query: Query<&mut FlyController>,
    mut contexts: EguiContexts,
) {
    let mut camera = query
        .single_mut()
        .expect("A FlyController component should be present before mouse_capture_system is run");

    let ctx = contexts.ctx_mut().expect("Context should be available");

    let ui_wants_input = ctx.egui_wants_pointer_input() || ctx.egui_wants_keyboard_input();
    // The menu's dimmed backdrop does not make egui want the pointer, so a
    // click on it must not capture the cursor either.
    let menu_open = *menu_state != MenuState::Closed;

    if mouse_button_input.just_pressed(MouseButton::Left)
        && !camera.captured
        && !ui_wants_input
        && !menu_open
    {
        primary_cursor_options.visible = false;
        primary_cursor_options.grab_mode = CursorGrabMode::Locked;
        camera.captured = true;
    }

    if key_input.just_pressed(KeyCode::Escape) && camera.captured {
        primary_cursor_options.visible = true;
        primary_cursor_options.grab_mode = CursorGrabMode::None;
        camera.captured = false;
    }
}

/// Turns the camera by the frame's mouse motion.
///
/// The camera turns a hundredth of a radian for each unit of motion, times
/// the mouse sensitivity setting.
fn camera_look(
    mut query: Query<(&mut FlyController, &mut Transform), With<VoxelWorldCamera<TerrainWorld>>>,
    mut mouse_motion_events: MessageReader<MouseMotion>,
    settings: Res<GameSettings>,
) {
    let (mut camera, mut transform) = query
        .single_mut()
        .expect("A FlyController component should be present before camera_look_system is run");
    if !camera.captured {
        return;
    }
    let mut delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta += event.delta;
    }
    if delta != Vec2::ZERO {
        camera.yaw -= delta.x * settings.mouse_sensitivity * 0.01;
        camera.pitch -= delta.y * settings.mouse_sensitivity * 0.01;
        camera.pitch = camera.pitch.clamp(-1.54, 1.54); // ~89 deg
        let rot = Quat::from_axis_angle(Vec3::Y, camera.yaw)
            * Quat::from_axis_angle(Vec3::X, camera.pitch);
        transform.rotation = rot;
    }
}

/// Moves the camera at its flight speed: W and S along its view, A and D
/// sideways, Space and Left Shift up and down.
///
/// Every direction is the camera's own, so up is the top of the view and not
/// the world's +Y, and looking down while pressing W descends.
fn camera_move(
    time: Res<Time>,
    key_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&FlyController, &mut Transform), With<VoxelWorldCamera<TerrainWorld>>>,
) {
    let (camera, mut transform) = query
        .single_mut()
        .expect("A FlyController component should be present before camera_move_system is run");
    if !camera.captured {
        return;
    }
    let mut direction = Vec3::ZERO;
    if key_input.pressed(KeyCode::KeyW) {
        direction += *transform.forward();
    }
    if key_input.pressed(KeyCode::KeyS) {
        direction -= *transform.forward();
    }
    if key_input.pressed(KeyCode::KeyA) {
        direction -= *transform.right();
    }
    if key_input.pressed(KeyCode::KeyD) {
        direction += *transform.right();
    }
    if key_input.pressed(KeyCode::Space) {
        direction += *transform.up();
    }
    if key_input.pressed(KeyCode::ShiftLeft) {
        direction -= *transform.up();
    }
    if direction != Vec3::ZERO {
        transform.translation += direction.normalize() * camera.speed * time.delta_secs();
    }
}

/// Changes the flight speed with the mouse wheel, within
/// [`FlyController::SPEED_MIN`] and [`FlyController::SPEED_MAX`].
fn camera_speed(
    mut query: Query<&mut FlyController>,
    mut mouse_wheel_events: MessageReader<MouseWheel>,
) {
    let mut camera = query
        .single_mut()
        .expect("A FlyController component should be present before camera_speed_system is run");
    for event in mouse_wheel_events.read() {
        camera.speed = speed_clamped(camera.speed, event.y);
    }
}

/// `speed` after `delta` units of wheel scroll, kept within the speed limits.
#[inline(always)]
const fn speed_clamped(speed: f32, delta: f32) -> f32 {
    (speed + delta * FlyController::SPEED_STEP)
        .clamp(FlyController::SPEED_MIN, FlyController::SPEED_MAX)
}

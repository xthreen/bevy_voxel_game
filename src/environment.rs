//! The sky's light: the sun, the day cycle that moves it and the fog colour
//! that follows it.
//!
//! The atmosphere and the fog themselves are parts of the camera, which
//! [`fly_controller`](crate::fly_controller) spawns. This module only turns
//! the sun and recolours the fog.

use std::f32::consts::{FRAC_PI_6, TAU};

use bevy::{
    light::{CascadeShadowConfigBuilder, light_consts::lux},
    prelude::*,
};

/// Spawns the sun and the ambient light, and runs the day cycle from the
/// first frame, whatever the app state.
pub struct EnvironmentPlugin;

impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TimeOfDay>()
            .add_systems(Startup, setup_environment)
            .add_systems(Update, (daylight_cycle, fog_cycle).chain());
    }
}

/// Spawns the sun where the starting time of day puts it, and sets the
/// ambient light.
fn setup_environment(mut commands: Commands, time_of_day: Res<TimeOfDay>) {
    let shadow_cfg = CascadeShadowConfigBuilder { ..default() }.build();
    commands.spawn((
        // White: the atmosphere colours the sunlight, reddening it near the
        // horizon and cutting it off below.
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: lux::RAW_SUNLIGHT,
            ..default()
        },
        Transform::from_rotation(time_of_day.sun_rotation()),
        shadow_cfg,
        Sun,
    ));

    // The sky lights the terrain through the camera's
    // `AtmosphereEnvironmentMapLight`. This is only a floor under it, a cool
    // moonlight that keeps the terrain readable once the sky goes dark; by
    // day the sun and sky outshine it.
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: 12000.0,
        affects_lightmapped_meshes: true,
    });
}

/// Marks the directional light that [`daylight_cycle`] turns.
#[derive(Component)]
struct Sun;

/// The in-game clock, which places the sun.
#[derive(Resource)]
pub struct TimeOfDay {
    /// How far through the day it is, in `0.0..1.0`: 0.0 is midnight, 0.25
    /// sunrise, 0.5 noon and 0.75 sunset.
    pub fraction: f32,
    /// How long a whole in-game day lasts, in real seconds.
    pub day_length_secs: f32,
}

impl TimeOfDay {
    /// How far the sun's path leans south from the zenith, like a latitude at
    /// an equinox: at noon the sun stands 90° minus this above the horizon.
    const SUN_PATH_TILT: f32 = FRAC_PI_6;

    /// Moves the clock on by `delta_secs` real seconds, wrapping at midnight.
    fn advance(&mut self, delta_secs: f32) {
        self.fraction = (self.fraction + delta_secs / self.day_length_secs).rem_euclid(1.0);
    }

    /// The sun's angle along its path: 0 at sunrise, a quarter turn at noon
    /// and a half turn at sunset.
    fn path_angle(&self) -> f32 {
        (self.fraction - 0.25) * TAU
    }

    /// The sun's rotation at this time of day. The sun rises in the east
    /// (+Z, as the compass reads it), crosses the southern sky (-X) and sets
    /// in the west (-Z), and spends the other half of the day below the
    /// horizon.
    fn sun_rotation(&self) -> Quat {
        // A light shines along its -Z. Turning about X raises that from the
        // eastern horizon over the zenith; turning about Z then leans the
        // path south, leaving sunrise and sunset where they are.
        Quat::from_rotation_z(Self::SUN_PATH_TILT) * Quat::from_rotation_x(-self.path_angle())
    }

    /// The sun's elevation above the horizon, in radians, negative at night.
    fn sun_elevation(&self) -> f32 {
        (self.path_angle().sin() * Self::SUN_PATH_TILT.cos()).asin()
    }
}

impl Default for TimeOfDay {
    /// 09:00, with a day that lasts twenty real minutes.
    fn default() -> Self {
        Self {
            // 09:00.
            fraction: 9.0 / 24.0,
            day_length_secs: 20.0 * 60.0,
        }
    }
}

/// Advances the clock by the frame's time and turns the sun to match.
fn daylight_cycle(
    time: Res<Time>,
    mut time_of_day: ResMut<TimeOfDay>,
    mut suns: Query<&mut Transform, With<Sun>>,
) {
    time_of_day.advance(time.delta_secs());
    let rotation = time_of_day.sun_rotation();
    for mut transform in &mut suns {
        transform.rotation = rotation;
    }
}

/// The fog's colour by day. The camera's fog inscatters blue more than red,
/// so on screen this and the two colours below read bluer than their values.
const FOG_DAY: Srgba = Srgba::rgb(0.5, 0.6, 0.8);
/// The fog's colour while the sun is at the horizon, at sunrise and sunset.
const FOG_SUNSET: Srgba = Srgba::rgb(0.85, 0.55, 0.4);
/// The fog's colour by night.
const FOG_NIGHT: Srgba = Srgba::rgb(0.03, 0.04, 0.07);

/// Colours the fog for the sun's elevation. It warms as the sun nears the
/// horizon, and darkens to the night colour by the end of nautical twilight,
/// 12° below it.
fn fog_cycle(time_of_day: Res<TimeOfDay>, mut fogs: Query<&mut DistanceFog>) {
    let elevation = time_of_day.sun_elevation().to_degrees();
    let dusk = smoothstep(-12.0, 0.0, elevation);
    let day = smoothstep(0.0, 12.0, elevation);
    let colour = FOG_NIGHT.mix(&FOG_SUNSET, dusk).mix(&FOG_DAY, day);
    for mut fog in &mut fogs {
        fog.color = colour.into();
    }
}

/// 0 below `low`, 1 above `high`, and a smooth S-curve between them.
fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

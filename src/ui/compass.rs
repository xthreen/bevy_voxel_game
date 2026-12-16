//! The compass: a strip along the top of the screen that shows which way
//! the camera faces.
//!
//! North is +X, east +Z, south -X and west -Z. The strip is a
//! [`CompassMaterial`], whose shader scrolls the compass texture to the
//! heading this module gives it.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::{
    AppState,
    loading::{CompassMaterial, TextureAssets},
};

/// Spawns the compass on entering [`AppState::Ready`], and turns it with
/// the camera from then on.
pub struct CompassPlugin;

impl Plugin for CompassPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Ready), setup)
            .add_systems(Update, update.run_if(in_state(AppState::Ready)));
    }
}

/// Spawns the compass: a row across the top of the window, with the dial
/// centred in it at the size of its texture, 1080 by 38 pixels.
///
/// The dial's `north` is the yaw at which the camera faces +X: a quarter
/// turn to the right of zero.
fn setup(
    mut commands: Commands,
    mut compass_mat: ResMut<Assets<CompassMaterial>>,
    textures: Res<TextureAssets>,
) {
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            width: Val::Vw(100.0),
            height: Val::Px(38.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|parent| {
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(1080.0),
                    height: Val::Px(38.0),
                    ..default()
                },
                MaterialNode(compass_mat.add(CompassMaterial {
                    texture: textures.compass.clone(),
                    north: -1.570_796_4,
                    dir: 0.0,
                    alpha: 0.8,
                    tau: TAU,
                    fade_width: 0.336,
                })),
            ));
        });
}

/// The camera's yaw with its wraps taken out.
///
/// The yaw read from the camera jumps between π and -π as the camera turns
/// through east. Adding up the small changes from frame to frame gives an
/// angle that keeps counting instead, which the dial can ease towards
/// without spinning the long way round.
#[derive(Default)]
struct CompassTracker {
    /// The camera's yaw on the last frame.
    last_camera_yaw: f32,
    /// The unwrapped yaw: the angle the dial eases towards.
    accumulated_yaw: f32,
    /// False until the first frame has set the other two fields.
    initialized: bool,
}

/// Eases the dial towards the camera's heading.
///
/// Each frame the dial closes a part of the gap to the unwrapped yaw. The
/// part depends on the frame's length, so the dial settles at the same pace
/// at any frame rate: about two thirds of the way in a tenth of a second.
fn update(
    mut mat: ResMut<Assets<CompassMaterial>>,
    camera_query: Query<&Transform, With<Camera3d>>,
    handle_query: Query<&MaterialNode<CompassMaterial>>,
    time: Res<Time>,
    mut tracker: Local<CompassTracker>, // Injects our persistent state tracking
) {
    for transform in &camera_query {
        let current_yaw = transform.rotation.to_euler(EulerRot::YXZ).0;

        // On the very first frame, snap our tracker to the current camera yaw
        // so the compass doesn't wildly spin to catch up.
        if !tracker.initialized {
            tracker.last_camera_yaw = current_yaw;
            tracker.accumulated_yaw = current_yaw;
            tracker.initialized = true;
        }

        // 1. Calculate how much the camera rotated this frame
        let mut delta = current_yaw - tracker.last_camera_yaw;

        // 2. Force the delta to be the shortest path (handle wrapping from -PI to PI)
        if delta > PI {
            delta -= TAU;
        } else if delta < -PI {
            delta += TAU;
        }

        // 3. Accumulate this raw change into our continuous target
        tracker.accumulated_yaw += delta;
        tracker.last_camera_yaw = current_yaw;

        // 4. Update the shader for all compass handles
        for handle in &handle_query {
            let Some(dir) = mat.get(handle).map(|shader| shader.dir) else {
                continue;
            };
            let lerp_weight = 1.0 - (-10.0 * time.delta_secs()).exp();

            // 5. Standard linear lerp. No wrapping logic here!
            let mut new_dir = dir + (tracker.accumulated_yaw - dir) * lerp_weight;
            // Settle on the target once close, so the dial stops being written.
            if (tracker.accumulated_yaw - new_dir).abs() < 1e-4 {
                new_dir = tracker.accumulated_yaw;
            }

            // 6. Optional: floating point precision safety
            // If a player spins in a circle 10,000 times, the float might lose precision.
            // We shift both the target and the current visual dir back by TAU to stay near 0.
            if tracker.accumulated_yaw.abs() > 1000.0 {
                let shift = (tracker.accumulated_yaw / TAU).floor() * TAU;
                tracker.accumulated_yaw -= shift;
                new_dir -= shift;
            }

            // Writing through `get_mut` makes the material be prepared again,
            // so only write when the dial moves.
            if new_dir != dir
                && let Some(mut shader) = mat.get_mut(handle)
            {
                shader.dir = new_dir;
            }
        }
    }
}

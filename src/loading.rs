//! Asset loading: the collections the game waits for before it is
//! [`AppState::Ready`], and the compass's UI material.
//!
//! The voxel texture atlas isn't loaded here. `bevy_voxel_world` loads it
//! from the path that [`TerrainWorld`](crate::voxel::TerrainWorld) gives it.

use bevy::{prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
use bevy_asset_loader::prelude::*;

use crate::AppState;

/// Loads [`FontAssets`] and [`TextureAssets`] during [`AppState::Loading`],
/// then moves the state to [`AppState::Ready`]. Also registers
/// [`CompassMaterial`] as a UI material.
pub struct AssetLoaderPlugin;

impl Plugin for AssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.add_loading_state(
            LoadingState::new(AppState::Loading)
                .continue_to_state(AppState::Ready)
                .load_collection::<FontAssets>()
                .load_collection::<TextureAssets>(),
        )
        .add_plugins(UiMaterialPlugin::<CompassMaterial>::default());
    }
}

/// The game's fonts. The resource exists from [`AppState::Ready`] on.
#[derive(AssetCollection, Resource)]
pub struct FontAssets {
    /// VT323, the pixel font of all the game's text: the overlays and egui.
    #[asset(path = "fonts/VT323/VT323-Regular.ttf")]
    pub vt323_regular: Handle<Font>,
}

/// The UI's textures. The resource exists from [`AppState::Ready`] on.
#[derive(AssetCollection, Resource)]
pub struct TextureAssets {
    /// The compass strip: the letters of the four directions spread over one
    /// full turn, with north in the middle and south at the two ends.
    #[asset(path = "textures/compass.png")]
    pub compass: Handle<Image>,
}

/// The compass's material: a view of the compass strip, scrolled to the
/// camera's heading and faded out towards its left and right edges.
///
/// `assets/shaders/compass.wesl` draws it, and [`crate::ui`]'s compass module
/// spawns and updates it. The angles are in radians.
#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
pub struct CompassMaterial {
    /// The compass strip, one full turn wide. It wraps around.
    #[texture(0)]
    #[sampler(1)]
    pub texture: Handle<Image>,
    /// The yaw at which north is at the middle of the dial.
    #[uniform(2)]
    pub north: f32,
    /// The yaw the dial shows. It isn't wrapped to one turn, so the dial can
    /// ease across the point where the camera's yaw wraps.
    #[uniform(3)]
    pub dir: f32,
    /// The opacity of the whole dial.
    #[uniform(4)]
    pub alpha: f32,
    /// A full turn. The shader divides an angle by it to get an offset along
    /// the strip.
    #[uniform(5)]
    pub tau: f32,
    /// The fraction of the dial's width, at each end, over which it fades to
    /// nothing.
    #[uniform(6)]
    pub fade_width: f32,
}

impl UiMaterial for CompassMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/compass.wesl".into()
    }
}

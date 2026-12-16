//! The game's executable: builds the Bevy app, adds [`MainPlugin`] and sets
//! the window icon.
//!
//! The game itself lives in the library crate, as that one plugin. This file
//! holds only what belongs to the process and its window.

// Not with `dev`: under `bevy/dynamic_linking` Bevy is a dylib that allocates
// with the system allocator, and memory it allocates is freed by code inlined
// into this binary, so a custom global allocator here frees foreign pointers.
/// The process's global allocator: mimalloc, in every build but `dev` ones.
#[cfg(not(feature = "dev"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use bevy::{
    asset::AssetMetaCheck, ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow,
    winit::WINIT_WINDOWS,
};
use bevy_egui::EguiPlugin;
use std::io::Cursor;
use winit::window::Icon;

use gcd_voxel_game::MainPlugin;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "BevyCraft".to_string(), // ToDo
                        // Bind to canvas included in `index.html`
                        canvas: Some("#bevy".to_owned()),
                        fit_canvas_to_parent: true,
                        // Tells wasm not to override default event handling, like F5 and Ctrl+R
                        prevent_default_event_handling: false,
                        ..default()
                    }),
                    ..default()
                })
                // The assets ship without `.meta` files, so the asset server
                // shouldn't look for them: on the web each lookup would be a
                // failed request.
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .add_plugins(MainPlugin)
        .add_systems(Startup, set_window_icon)
        .run();
}

/// Sets the primary window's icon from the PNG compiled into the binary.
///
/// Winit keeps its windows in a thread-local on the main thread, so the system
/// takes a [`NonSendMarker`] to run there. Does nothing where there is no
/// primary window or the icon fails to decode.
fn set_window_icon(
    _non_send_marker: NonSendMarker,
    primary_window: Query<Entity, With<PrimaryWindow>>,
) {
    let Ok(primary_entity) = primary_window.single() else {
        return;
    };
    WINIT_WINDOWS.with_borrow_mut(|windows| {
        let Some(primary) = windows.get_window(primary_entity) else {
            return;
        };
        let icon_buf = Cursor::new(include_bytes!("../assets/icons/gcd-logo-2025-small.png"));
        if let Ok(image) = image::load(icon_buf, image::ImageFormat::Png) {
            let image = image.into_rgba8();
            let (width, height) = image.dimensions();
            let rgba = image.into_raw();
            let icon = Icon::from_rgba(rgba, width, height).unwrap();
            primary.set_window_icon(Some(icon));
        };
    });
}

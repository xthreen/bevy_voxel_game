//! Debug overlays: lines of text about the camera, its chunk and the voxel
//! in its sights, a speed bar, and an outline around the camera's chunk.
//!
//! F1, F2 and F3 switch the camera, chunk and voxel lines on and off, and
//! F4 the chunk outline. All four start off. The speed bar always shows.
//!
//! The overlays take the camera's position from
//! [`ControllerSpatialData`](crate::fly_controller::ControllerSpatialData),
//! a snapshot refreshed ten times a second, so their text stays readable
//! while the camera moves.
//!
//! [`plugin`] wires the parts together and `debug_ui_config` holds their
//! shared configuration. Each text line has a module of its own, and the
//! three follow one pattern: a marker component, a system that writes the
//! line, one that restyles it and one that shows or hides it, and two
//! bundles that spawn the line and the span its value goes in.

mod camera_info_text;
mod camera_velocity_bar;
mod chunk_info_text;
mod debug_ui_config;
mod debug_ui_root;
mod gizmo;
pub mod plugin;
mod voxel_info_text;

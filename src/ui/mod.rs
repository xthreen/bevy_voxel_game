//! The game's interface, in two kinds.
//!
//! The menu and the terrain panel are egui windows, drawn in bevy_egui's
//! `EguiPrimaryContextPass` schedule. The compass, the performance readouts
//! and the debug overlays are Bevy UI nodes.
//!
//! This module holds what they share: the menu's state and its Escape key,
//! egui's fonts and style, the overlays' colours, and the two traits a
//! value implements to be edited in the terrain panel.

use std::sync::Arc;

use bevy::{app::Plugin, prelude::*};
use bevy_egui::{
    EguiContexts, EguiPrimaryContextPass,
    egui::{self, Id},
};

use crate::{
    AppState,
    loading::FontAssets,
    ui::{
        compass::CompassPlugin, debug::plugin::DebugUiPlugin, instrument::InstrumentPlugin,
        menu::MenuPlugin, terrain_config::TerrainConfigUiPlugin,
    },
};

mod compass;
mod debug;
mod instrument;
mod menu;
mod terrain_config;

/// A value that draws the egui widgets that edit it.
pub trait InspectorUi {
    /// Draws the widgets into `ui` and returns whether one of them changed
    /// the value this frame.
    ///
    /// `id` is a base for the ids of the widgets, so that two values of the
    /// same type drawn in one window don't share ids.
    fn ui(&mut self, ui: &mut egui::Ui, id: Id) -> bool;
}

/// A value shown in a window of its own: it has a title, and parts that are
/// each an [`InspectorUi`].
pub trait DisplayUi
where
    Self: Sized + InspectorUi,
{
    /// The title of the window.
    fn name(&self) -> &'static str;
    /// The parts of the value, each with the name it is listed under.
    fn fields(&mut self) -> Box<[(&'static str, &mut dyn InspectorUi)]>;
}

/// The colours of the overlays.
pub struct OverlayColor;

impl OverlayColor {
    /// A poor reading, such as a frame rate under 30.
    pub const RED: Color = Color::srgba(1.0, 0.0, 0.0, 0.7);
    /// A middling reading, such as a frame rate under 60.
    pub const YELLOW: Color = Color::srgba(1.0, 1.0, 0.0, 0.7);
    /// A good reading, and the overlays' usual text colour.
    pub const GREEN: Color = Color::srgba(0.0, 1.0, 0.0, 0.7);
    /// The background of the overlays' panels.
    pub const BG_COLOR: Color = Color::srgba(0.1, 0.1, 0.15, 0.85);
}

/// The text sizes of the overlays.
pub struct TextOptions;

impl TextOptions {
    /// The size of the readouts: the frame time and the debug lines.
    pub const DATA_TEXT_SIZE: FontSize = FontSize::Px(24.0);
}

/// Adds every part of the interface, the [`MenuState`] and the menu's
/// Escape key, and gives egui its fonts and style once the assets have
/// loaded.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.add_plugins((
            InstrumentPlugin,
            DebugUiPlugin::default(),
            CompassPlugin,
            MenuPlugin,
            TerrainConfigUiPlugin,
        ))
        .insert_resource(MenuState::default())
        .add_systems(
            OnEnter(AppState::Ready),
            (configure_egui_style, configure_egui_fonts),
        )
        .add_systems(EguiPrimaryContextPass, toggle_menu_hotkey);
    }
}

/// Which screen of the menu shows. The game starts on the main screen.
///
/// Don't write it directly: trigger [`NavigateMenu`], whose observer also
/// passes the cursor between the menu and the camera.
#[derive(Resource, Default, Clone, Copy, Eq, PartialEq, Debug)]
pub(crate) enum MenuState {
    /// No menu shows, and the camera has the cursor.
    Closed,
    /// The main screen: Resume, Settings and Quit.
    #[default]
    Main,
    /// The settings screen.
    Settings,
}

/// Asks for the menu to change to the given screen, or to close.
#[derive(Event)]
struct NavigateMenu(pub MenuState);

/// Makes VT323 egui's first choice of font, for proportional and monospace
/// text alike.
pub fn configure_egui_fonts(
    mut contexts: EguiContexts,
    font_assets: Res<FontAssets>,
    fonts: Res<Assets<Font>>,
) {
    if !font_assets.is_changed() {
        return;
    }

    let Some(bevy_font) = fonts.get(&font_assets.vt323_regular) else {
        error!("VT323 font failed to load before egui configuration.");
        return;
    };

    let mut font_defs = egui::FontDefinitions::default();

    font_defs.font_data.insert(
        "vt323".to_owned(),
        Arc::new(egui::FontData::from_owned(bevy_font.data.data().to_vec())),
    );

    font_defs
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "vt323".to_owned());

    font_defs
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "vt323".to_owned());

    contexts.ctx_mut().unwrap().set_fonts(font_defs);
}

/// Gives egui the game's look: large text sizes that suit the pixel font,
/// and green text on dark windows.
pub fn configure_egui_style(mut contexts: EguiContexts) {
    let ctx = contexts.ctx_mut().unwrap();

    let mut style = (*ctx.global_style()).clone();

    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(48.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(32.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(24.0, egui::FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(24.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(18.0, egui::FontFamily::Proportional),
        ),
    ]
    .into();

    let mut visuals = egui::Visuals::dark();

    visuals.override_text_color = Some(egui::Color32::from_rgb(0, 248, 24));
    visuals.window_fill = egui::Color32::from_rgb(25, 25, 25);

    style.visuals = visuals;

    ctx.set_global_style(style);
}

/// Escape steps the menu: it opens the main screen when the menu is closed,
/// closes the menu from the main screen, and goes back to the main screen
/// from the settings.
fn toggle_menu_hotkey(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<MenuState>,
    mut commands: Commands,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        let target_state = match *state {
            MenuState::Closed => MenuState::Main,
            MenuState::Main => MenuState::Closed,
            MenuState::Settings => MenuState::Main, // Escaping settings goes back a layer
        };
        commands.trigger(NavigateMenu(target_state));
    }
}

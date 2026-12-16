//! The menu: a main screen and a settings screen, drawn with egui over a
//! dimmed view of the world.
//!
//! The world keeps running behind it. Which screen shows is the
//! [`MenuState`], and every change of screen goes through [`NavigateMenu`].

use bevy::app::{AppExit, Plugin};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowMode};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

use crate::fly_controller::FlyController;

use crate::settings::{GameSettings, SaveSettings};
use crate::ui::{MenuState, NavigateMenu};

/// Draws the menu and handles [`NavigateMenu`].
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(handle_menu_navigation)
            .add_systems(EguiPrimaryContextPass, render_menu_system);
    }
}

/// Draws the backdrop and the window of the current screen, unless the menu
/// is closed.
///
/// `dirty` is whether a setting has changed since Save was last clicked,
/// which is what enables the Save button.
fn render_menu_system(
    mut contexts: EguiContexts,
    state: Res<MenuState>,
    mut settings: ResMut<GameSettings>,
    mut commands: Commands,
    dirty: Local<bool>,
) {
    if *state == MenuState::Closed {
        return;
    }

    let ctx = contexts.ctx_mut().expect("Context should be available.");

    // Dim the whole viewport behind the menu. Panels show inside a `Ui`, so the
    // backdrop gets a root `Ui` of its own on the background layer.
    let mut backdrop_ui = egui::Ui::new(
        ctx.clone(),
        "menu_backdrop".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(egui::Color32::from_black_alpha(150)))
        .show(&mut backdrop_ui, |_| {});

    // The actual menu window
    egui::Window::new("System Menu")
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .show(ctx, |ui| {
            ui.add_space(10.0);

            // Route rendering based on the current ECS state
            match *state {
                MenuState::Main => render_main_menu(ui, &mut commands),
                MenuState::Settings => {
                    render_settings_menu(ui, &mut settings, &mut commands, dirty)
                }
                MenuState::Closed => unreachable!(),
            }

            ui.add_space(10.0);
        });
}

/// The main screen: Resume closes the menu, Settings opens the settings
/// screen and Quit to Desktop exits the app.
fn render_main_menu(ui: &mut egui::Ui, commands: &mut Commands) {
    ui.vertical_centered(|ui| {
        ui.add_space(20.0);

        if ui.button("Resume").clicked() {
            commands.trigger(NavigateMenu(MenuState::Closed));
        }

        if ui.button("Settings").clicked() {
            commands.trigger(NavigateMenu(MenuState::Settings));
        }

        ui.add_space(20.0);

        if ui.button("Quit to Desktop").clicked() {
            commands.write_message(AppExit::Success);
        }
    });
}

/// The settings screen: a control for each of the [`GameSettings`], with
/// Back and Save buttons.
///
/// The controls write straight to the settings, which take effect and save
/// themselves as [`crate::settings`] describes. The Save button is a
/// leftover from before the settings did that.
///
/// The caller passes the settings by mutable reference every frame, which
/// Bevy counts as a change to them whether or not a control moved.
fn render_settings_menu(
    ui: &mut egui::Ui,
    settings: &mut GameSettings,
    commands: &mut Commands,
    mut dirty: Local<bool>,
) {
    ui.vertical_centered(|ui| {
        ui.heading("SETTINGS");
        ui.add_space(20.0);
    });

    egui::Grid::new("settings_grid")
        .num_columns(2)
        .spacing([40.0, 10.0])
        .show(ui, |ui| {
            ui.label("Field of View:");
            if ui
                .add(egui::Slider::new(&mut settings.fov, 45.0..=120.0).suffix("°"))
                .changed()
            {
                *dirty = true;
            }
            ui.end_row();

            ui.label("Mouse Sensitivity:");
            if ui
                .add(egui::Slider::new(
                    &mut settings.mouse_sensitivity,
                    0.1..=5.0,
                ))
                .changed()
            {
                *dirty = true;
            }
            ui.end_row();

            ui.label("Master Volume:");
            if ui
                .add(egui::Slider::new(&mut settings.master_volume, 0.0..=100.0).suffix("%"))
                .changed()
            {
                *dirty = true;
            }
            ui.end_row();

            let mode_text = match settings.window_mode.into() {
                WindowMode::Windowed => "Windowed",
                WindowMode::BorderlessFullscreen(_) => "Borderless Fullscreen",
                WindowMode::Fullscreen(_, _) => "Exclusive Fullscreen",
            };

            egui::ComboBox::from_id_salt("window_mode_combo")
                .selected_text(mode_text)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(
                            &mut settings.window_mode,
                            WindowMode::Windowed.into(),
                            "Windowed",
                        )
                        .changed()
                    {
                        *dirty = true;
                    }
                    if ui
                        .selectable_value(
                            &mut settings.window_mode,
                            WindowMode::BorderlessFullscreen(MonitorSelection::Current).into(),
                            "Borderless Fullscreen",
                        )
                        .changed()
                    {
                        *dirty = true;
                    }
                    if ui
                        .selectable_value(
                            &mut settings.window_mode,
                            WindowMode::Fullscreen(
                                MonitorSelection::Current,
                                VideoModeSelection::Current,
                            )
                            .into(),
                            "Exclusive Fullscreen",
                        )
                        .changed()
                    {
                        *dirty = true;
                    }
                });
            ui.end_row();
        });

    ui.add_space(30.0);

    ui.horizontal(|ui| {
        if ui.button("Back").clicked() {
            commands.trigger(NavigateMenu(MenuState::Main));
        }

        // Push the save button to the far right
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(*dirty, |ui| {
                if ui.button("Save").clicked() {
                    *dirty = false;
                    commands.trigger(SaveSettings);
                }
            });
        });
    });
}

/// Changes the menu's screen, and passes the cursor between the menu and
/// the camera.
///
/// Opening the menu frees the cursor and takes it from the fly controller.
/// Closing the menu locks the cursor and gives it back, so the controls are
/// live straight away.
fn handle_menu_navigation(
    on: On<NavigateMenu>,
    mut state: ResMut<MenuState>,
    mut primary_cursor_options: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut fly_controller: Single<&mut FlyController>,
) {
    let target = on.event().0;

    // Only process hardware lock/unlock if we are transitioning into or out of the Closed state
    if *state == MenuState::Closed && target != MenuState::Closed {
        // Menu Opening: Unlock the cursor so egui can use it
        primary_cursor_options.visible = true;
        primary_cursor_options.grab_mode = CursorGrabMode::None;
        fly_controller.captured = false;
    } else if *state != MenuState::Closed && target == MenuState::Closed {
        // Menu Closing: Lock the cursor so the game resumes
        primary_cursor_options.visible = false;
        primary_cursor_options.grab_mode = CursorGrabMode::Locked;
        fly_controller.captured = true;
    }

    *state = target;
}

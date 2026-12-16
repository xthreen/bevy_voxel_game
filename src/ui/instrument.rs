//! The performance readouts in the top left corner: Bevy's FPS overlay,
//! coloured by the frame rate, and a frame time label of the game's own.

use crate::{
    AppState,
    loading::FontAssets,
    ui::{OverlayColor, TextOptions},
};
use bevy::{
    dev_tools::fps_overlay::{FPS_OVERLAY_ZINDEX, FpsOverlayConfig, FpsOverlayPlugin},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    text::RemSize,
    ui::ComputedUiRenderTargetInfo,
};
use core::time::Duration;

/// Adds Bevy's FPS overlay and the [`FrameTimeOverlayPlugin`], gives both
/// the game's font, and colours the FPS text by the frame rate.
pub struct InstrumentPlugin;

impl Plugin for InstrumentPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FpsOverlayPlugin::default(),
            FrameTimeOverlayPlugin::default(),
        ))
        .add_systems(OnEnter(AppState::Ready), set_font)
        .add_systems(
            Update,
            modulate_color_by_fps_value.run_if(in_state(AppState::Ready)),
        );
    }
}

/// Gives both overlays the VT323 font, once it has loaded.
fn set_font(
    mut fps_overlay: ResMut<FpsOverlayConfig>,
    mut ft_overlay: ResMut<FrameTimeOverlayConfig>,
    fonts: Res<FontAssets>,
) {
    // Only the font changes: the FPS overlay keeps its 32 px default size and
    // the FT overlay its `DATA_TEXT_SIZE`.
    fps_overlay.text_config.font = FontSource::Handle(fonts.vt323_regular.clone());
    ft_overlay.text_config.font = FontSource::Handle(fonts.vt323_regular.clone());
}

/// Colours the FPS text by the smoothed frame rate: red under 30, yellow
/// under 60 and green from there up.
fn modulate_color_by_fps_value(
    mut overlay: ResMut<FpsOverlayConfig>,
    diagnostic: Res<DiagnosticsStore>,
) {
    if let Some(fps) = diagnostic.get(&FrameTimeDiagnosticsPlugin::FPS)
        && let Some(value) = fps.smoothed()
    {
        let color = if value < 30.0 {
            OverlayColor::RED
        } else if value < 60.0 {
            OverlayColor::YELLOW
        } else {
            OverlayColor::GREEN
        };
        // Any write marks the config changed, which restyles the overlay text.
        if overlay.text_color != color {
            overlay.text_color = color;
        }
    }
}

/// A frame time label, "FT:" and the smoothed frame time in milliseconds,
/// placed beside the FPS overlay's graph.
///
/// It is built like Bevy's FPS overlay: a config resource, and systems that
/// restyle, show or hide the label when that config changes.
#[derive(Default)]
struct FrameTimeOverlayPlugin {
    /// The label's starting configuration.
    config: FrameTimeOverlayConfig,
}

impl Plugin for FrameTimeOverlayPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
            app.add_plugins(FrameTimeDiagnosticsPlugin::default());
        }
        app.insert_resource(self.config.clone())
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    (customize_text, toggle_display)
                        .run_if(resource_changed::<FrameTimeOverlayConfig>),
                    place_label.run_if(
                        resource_changed::<FpsOverlayConfig>
                            .or_else(resource_changed::<FrameTimeOverlayConfig>),
                    ),
                    update_text,
                ),
            );
    }
}

/// The FPS overlay's layout, in its font size: a line of text at Bevy's
/// default line height, over a frame-time graph six font sizes wide (the
/// overlay's private `FRAME_TIME_GRAPH_WIDTH_SCALE`).
const FPS_LINE_HEIGHT_EM: f32 = 1.2;
/// The width of the FPS overlay's graph, in its font size: see
/// [`FPS_LINE_HEIGHT_EM`].
const FPS_GRAPH_WIDTH_EM: f32 = 6.0;

/// Marks the node that positions the frame time label.
#[derive(Component)]
struct FrameTimeRoot;

/// Marks the label's text. Its first child span holds the number.
#[derive(Component)]
struct FrameTimeText;

/// How the frame time label looks and behaves. A change to it takes effect
/// on the next frame.
#[derive(Resource, Clone)]
struct FrameTimeOverlayConfig {
    /// The label's font and size.
    text_config: TextFont,
    /// The label's colour.
    text_color: Color,
    /// How long the number stays before it is written again.
    refresh_interval: Duration,
    /// Whether the label shows.
    enabled: bool,
}

impl Default for FrameTimeOverlayConfig {
    fn default() -> Self {
        Self {
            text_config: TextFont {
                font: FontSource::default(),
                font_size: TextOptions::DATA_TEXT_SIZE,
                ..default()
            },
            text_color: OverlayColor::GREEN,
            enabled: true,
            refresh_interval: Duration::from_millis(100),
        }
    }
}

/// Spawns the label: a root node at the FPS overlay's depth, holding the
/// text "FT: " and an empty span for the number.
fn setup(mut commands: Commands, config: Res<FrameTimeOverlayConfig>) {
    commands
        .spawn((
            // `place_label` sets its offsets before the first layout.
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            GlobalZIndex(FPS_OVERLAY_ZINDEX),
            FrameTimeRoot,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Text::new("FT: "),
                    config.text_config.clone(),
                    TextColor(config.text_color),
                    FrameTimeText,
                ))
                .with_child((TextSpan::default(), config.text_config.clone()));
        });
}

/// Puts the FT label under the FPS label, beside the frame-time graph, at
/// whatever sizes the two overlays use. That keeps it out of the top row,
/// which the compass crosses in narrow windows.
fn place_label(
    fps_config: Res<FpsOverlayConfig>,
    config: Res<FrameTimeOverlayConfig>,
    rem_size: Res<RemSize>,
    root: Single<(&mut Node, &ComputedUiRenderTargetInfo), With<FrameTimeRoot>>,
) {
    let (mut node, target) = root.into_inner();
    let viewport = target.logical_size();
    let fps_size = fps_config.text_config.font_size.eval(viewport, *rem_size);
    let ft_size = config.text_config.font_size.eval(viewport, *rem_size);

    let graph_width = if fps_config.frame_time_graph_config.enabled {
        fps_size * FPS_GRAPH_WIDTH_EM
    } else {
        0.0
    };
    let left = Val::Px(graph_width + ft_size * 0.5);
    let top = Val::Px(fps_size * FPS_LINE_HEIGHT_EM);
    // The FPS colour changes this config too: only a real move relayouts.
    if node.left != left || node.top != top {
        node.left = left;
        node.top = top;
    }
}

/// Restyles the label with the config's font and colour.
fn customize_text(
    overlay_config: Res<FrameTimeOverlayConfig>,
    query: Query<Entity, With<FrameTimeText>>,
    mut writer: TextUiWriter,
) {
    for entity in &query {
        writer.for_each_font(entity, |mut font| {
            *font = overlay_config.text_config.clone();
        });
        writer.for_each_color(entity, |mut color| color.0 = overlay_config.text_color);
    }
}

/// Shows or hides the label, as the config's `enabled` says.
fn toggle_display(
    overlay_config: Res<FrameTimeOverlayConfig>,
    mut query: Query<&mut Visibility, With<FrameTimeText>>,
) {
    for mut visibility in &mut query {
        visibility.set_if_neq(match overlay_config.enabled {
            true => Visibility::Visible,
            false => Visibility::Hidden,
        });
    }
}

/// Writes the smoothed frame time into the label, once per refresh
/// interval.
fn update_text(
    diagnostic: Res<DiagnosticsStore>,
    query: Query<Entity, With<FrameTimeText>>,
    mut writer: TextUiWriter,
    time: Res<Time>,
    config: Res<FrameTimeOverlayConfig>,
    mut time_since_rerender: Local<Duration>,
) {
    *time_since_rerender += time.delta();
    if *time_since_rerender >= config.refresh_interval {
        *time_since_rerender = Duration::ZERO;
        for entity in &query {
            if let Some(frame_time) = diagnostic.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
                && let Some(value) = frame_time.smoothed()
            {
                *writer.text(entity, 1) = format!("{value:.2}");
            }
        }
    }
}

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

#[derive(Default)]
struct FrameTimeOverlayPlugin {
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
const FPS_GRAPH_WIDTH_EM: f32 = 6.0;

#[derive(Component)]
struct FrameTimeRoot;

#[derive(Component)]
struct FrameTimeText;

#[derive(Resource, Clone)]
struct FrameTimeOverlayConfig {
    text_config: TextFont,
    text_color: Color,
    refresh_interval: Duration,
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

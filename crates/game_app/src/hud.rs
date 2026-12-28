use bevy::prelude::*;
use big_space::prelude::*;
use platform_adapter::{publish_telemetry, RuntimeTelemetry};
use render_foundation::{ActiveQualityState, AtmosphereAndWeatherState, GraphicsCapabilities};
use world_core::WorldConfig;

use crate::{
    world_runtime::{ChunkEntityManager, ExplorerCamera},
    BootConfigResource, WorldGeneratorResource,
};

#[derive(Component)]
pub struct HudStatsText;

pub fn setup_hud(mut commands: Commands, config: Res<WorldConfig>) {
    // Top-left compact telemetry & world-state readout
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.11, 0.72)),
            BorderColor::all(Color::srgba(0.75, 0.80, 0.88, 0.25)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(format!("{}\nInitializing renderer...", config.world_name)),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgb(0.93, 0.94, 0.96)),
                HudStatsText,
            ));
        });

    // Bottom-left exploration controls legend
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                left: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.11, 0.62)),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("WASD Move | Drag/Arrows Look | F1-F4 Regions | 1-4 Quality | M Weather | T Sun | G Walk/Fly"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgba(0.84, 0.87, 0.92, 0.9)),
            ));
        });
}

pub fn update_hud_and_telemetry_system(
    time: Res<Time>,
    boot: Res<BootConfigResource>,
    config: Res<WorldConfig>,
    gen_res: Res<WorldGeneratorResource>,
    caps_opt: Option<Res<GraphicsCapabilities>>,
    mut quality_opt: Option<ResMut<ActiveQualityState>>,
    weather_opt: Option<Res<AtmosphereAndWeatherState>>,
    chunk_mgr: Res<ChunkEntityManager>,
    root_grid_query: Query<&Grid, With<BigSpace>>,
    cam_query: Query<(&CellCoord, &Transform, &ExplorerCamera), With<FloatingOrigin>>,
    mut hud_text: Query<&mut Text, With<HudStatsText>>,
    mut cam_proj_query: Query<&mut Camera, With<FloatingOrigin>>,
    mut frame_counter: Local<u64>,
) {
    *frame_counter += 1;

    let Some(ref mut quality) = quality_opt else {
        return;
    };
    quality.monitor.record_frame_seconds(time.delta_secs());

    // Adaptive dynamic resolution scale check once every 1.5s
    let now = time.elapsed_secs();
    if quality.adaptive_resolution_enabled && now - quality.last_scale_adjust_time > 1.5 {
        quality.last_scale_adjust_time = now;
        let next_scale = quality
            .monitor
            .recommend_render_scale(quality.dynamic_render_scale, quality.profile.target_frame_time_ms);
        if (next_scale - quality.dynamic_render_scale).abs() > 0.01 {
            quality.dynamic_render_scale = next_scale;
            // Apply viewport resolution scaling gracefully via Camera viewport/target or record active scale
            let _ = &mut cam_proj_query;
        }
    }

    if *frame_counter % 10 != 0 && *frame_counter > 2 {
        return;
    }

    let Some(grid) = root_grid_query.iter().next() else {
        return;
    };
    let Some((cam_cell, cam_tf, cam)) = cam_query.iter().next() else {
        return;
    };

    let world_pos = grid.grid_position_double(cam_cell, cam_tf);
    let sample = gen_res.0.sample_terrain(world_pos.x, world_pos.z);
    let region_meta = sample.region.metadata();
    let metrics = quality.monitor.metrics();

    let backend_str = caps_opt
        .as_ref()
        .map(|c| c.backend.as_str())
        .unwrap_or("Probing...");
    let adapter_name = caps_opt
        .as_ref()
        .map(|c| c.adapter_name.as_str())
        .unwrap_or("Unknown");
    let device_type = caps_opt
        .as_ref()
        .map(|c| c.device_type.as_str())
        .unwrap_or("Unknown");
    let weather_str = weather_opt
        .as_ref()
        .map(|w| w.weather.as_str())
        .unwrap_or("Clear");

    let acmr_avg = if chunk_mgr.meshopt_chunk_samples > 0 {
        chunk_mgr.total_meshopt_acmr_after / chunk_mgr.meshopt_chunk_samples as f64
    } else {
        0.0
    };

    let mode_str = if cam.walk_mode { "Walk" } else { "Fly" };

    if let Some(mut text) = hud_text.iter_mut().next() {
        text.0 = format!(
            "{}  [{}]\nRegion: {} | Biome: {}\nBackend: {} ({}) | Quality: {} ({:.0}% scale)\nFPS: {:.1} | Frame P50/P95: {:.2} / {:.2} ms | Weather: {}\nChunks: {} ({} KiB) | ACMR: {:.3} | Mode: {}\nPos: ({:.1}m, {:.1}m, {:.1}m) | Cell: ({}, {}, {})",
            config.world_name,
            boot.0.platform_name,
            region_meta.name,
            sample.biome.display_name(),
            backend_str,
            device_type,
            quality.profile.tier.as_str(),
            quality.dynamic_render_scale * 100.0,
            metrics.avg_fps,
            metrics.p50_ms,
            metrics.p95_ms,
            weather_str,
            chunk_mgr.planner.resident_count(),
            chunk_mgr.planner.total_memory_kib(),
            acmr_avg,
            mode_str,
            world_pos.x,
            world_pos.y,
            world_pos.z,
            cam_cell.x,
            cam_cell.y,
            cam_cell.z,
        );
    }

    let telemetry = RuntimeTelemetry {
        platform: boot.0.platform_name.to_string(),
        graphics_backend: backend_str.to_string(),
        adapter_name: adapter_name.to_string(),
        device_type: device_type.to_string(),
        quality_tier: quality.profile.tier.as_str().to_string(),
        render_scale: quality.dynamic_render_scale,
        region_name: region_meta.name.to_string(),
        biome_name: sample.biome.display_name().to_string(),
        world_pos_meters: [world_pos.x, world_pos.y, world_pos.z],
        big_space_cell: [cam_cell.x as i64, cam_cell.y as i64, cam_cell.z as i64],
        big_space_local: [cam_tf.translation.x, cam_tf.translation.y, cam_tf.translation.z],
        resident_chunks: chunk_mgr.planner.resident_count(),
        streaming_memory_kib: chunk_mgr.planner.total_memory_kib(),
        avg_fps: metrics.avg_fps,
        p50_ms: metrics.p50_ms,
        p95_ms: metrics.p95_ms,
        p99_ms: metrics.p99_ms,
        total_frames: metrics.total_frames,
        supports_compute: caps_opt.as_ref().map(|c| c.supports_compute).unwrap_or(false),
        supports_indirect: caps_opt.as_ref().map(|c| c.supports_indirect).unwrap_or(false),
        supports_atmosphere: caps_opt
            .as_ref()
            .map(|c| c.supports_atmosphere_scattering)
            .unwrap_or(false),
    };
    publish_telemetry(&telemetry);
}

mod hud;
mod world_runtime;

use bevy::app::AppExit;
use bevy::prelude::*;
use big_space::prelude::*;
use platform_adapter::{detect_boot_config, PlatformBootConfig};
use render_foundation::{
    follow_camera_water_system, probe_capabilities_system, setup_lighting_and_sky,
    sync_atmosphere_and_weather_system, RequestedQualityTier,
};
use world_core::{WorldConfig, WorldGenerator};

#[derive(Resource, Clone)]
pub struct BootConfigResource(pub PlatformBootConfig);

#[derive(Resource, Clone)]
pub struct WorldGeneratorResource(pub WorldGenerator);

fn main() {
    let boot = detect_boot_config();
    let world_config = WorldConfig::default();
    world_config
        .validate()
        .expect("default WorldConfig must pass validation");
    let generator = WorldGenerator::new(world_config.clone());

    let mut window = Window {
        title: format!("{} — Bevy/wgpu Open World", world_config.world_name),
        resolution: (1280, 720).into(),
        ..default()
    };
    #[cfg(target_arch = "wasm32")]
    {
        window.fit_canvas_to_parent = true;
        window.prevent_default_event_handling = false;
    }

    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.42, 0.65, 0.88)))
        .insert_resource(BootConfigResource(boot.clone()))
        .insert_resource(RequestedQualityTier(boot.requested_quality))
        .insert_resource(world_config)
        .insert_resource(WorldGeneratorResource(generator))
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                .build()
                .disable::<TransformPlugin>(),
            BigSpaceDefaultPlugins,
        ))
        .add_systems(
            Startup,
            (
                setup_lighting_and_sky,
                world_runtime::setup_world_space,
                hud::setup_hud,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                probe_capabilities_system,
                world_runtime::explorer_camera_system,
                world_runtime::stream_world_chunks_system,
                world_runtime::update_clipmap_rings_system,
                sync_atmosphere_and_weather_system,
                follow_camera_water_system,
                hud::update_hud_and_telemetry_system,
                smoke_exit_system,
            ),
        );

    app.run();
}

fn smoke_exit_system(
    boot: Res<BootConfigResource>,
    mut frame_count: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame_count += 1;
    if let Some(limit) = boot.0.headless_smoke_frames {
        if *frame_count >= limit && !boot.0.is_browser {
            info!("Completed native smoke run ({} frames), exiting cleanly.", limit);
            exit.write(AppExit::Success);
        }
    }
}

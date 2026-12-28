use std::collections::HashMap;

use bevy::camera::ScalingMode;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::DVec3;
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use big_space::prelude::*;
use render_foundation::{
    build_clipmap_ring_mesh, build_terrain_chunk_mesh, compute_distance_fog,
    spawn_landmark_children, spawn_vegetation_children, spawn_water_plane, ActiveQualityState,
    AtmosphereAndWeatherState, SharedScenePalette, WeatherCondition,
};
use world_core::{
    default_region_waypoints, populate_chunk_content, ChunkId, ChunkStreamingPlanner, TerrainLod,
    WorldConfig,
};

use crate::{BootConfigResource, WorldGeneratorResource};

#[derive(Resource)]
pub struct BigSpaceRootEntity(pub Entity);

#[derive(Resource, Default)]
pub struct ChunkEntityManager {
    pub planner: ChunkStreamingPlanner,
    pub spawned: HashMap<ChunkId, (Entity, TerrainLod)>,
    pub total_meshopt_acmr_before: f64,
    pub total_meshopt_acmr_after: f64,
    pub meshopt_chunk_samples: usize,
}

#[derive(Component)]
pub struct ExplorerCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub walk_mode: bool,
    pub speed_mps: f32,
    pub active_waypoint: usize,
}

#[derive(Component)]
pub struct ClipmapRing {
    pub ring_index: usize,
    pub inner_half_extent: f64,
    pub outer_half_extent: f64,
    pub snap_step: f64,
    pub last_snap: [i64; 2],
}

pub fn setup_world_space(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<WorldConfig>,
    gen_res: Res<WorldGeneratorResource>,
    boot: Res<BootConfigResource>,
) {
    let palette = SharedScenePalette::init(&mut meshes, &mut materials);
    spawn_water_plane(&mut commands, &mut meshes, &palette, &config);
    commands.insert_resource(palette.clone());
    commands.insert_resource(ChunkEntityManager::default());

    let waypoints = default_region_waypoints(&config);
    let wp_idx = boot.0.initial_waypoint.min(waypoints.len() - 1);
    let wp = waypoints[wp_idx];
    let ground_h = gen_res.0.sample_height(wp.world_xz[0], wp.world_xz[1]);
    let start_pos = DVec3::new(
        wp.world_xz[0],
        (ground_h + 28.0).max(config.sea_level_meters + 12.0) as f64,
        wp.world_xz[1],
    );

    let cell_size = config.chunk_size_meters as f32;
    let grid = Grid::new(cell_size, 8.0);
    let (cam_cell, cam_local) = grid.translation_to_grid(start_pos);
    let yaw = wp.look_yaw_deg.to_radians();
    let pitch = -0.22f32;
    let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);

    let mut root_entity = Entity::PLACEHOLDER;
    commands.spawn_big_space(grid, |root_grid| {
        root_entity = root_grid.id();

        // Spawn camera as FloatingOrigin inside the 64m integer grid
        root_grid.spawn_spatial((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: 58.0_f32.to_radians(),
                near: 0.25,
                far: 24_000.0,
                ..default()
            }),
            Transform::from_translation(cam_local).with_rotation(rot),
            cam_cell,
            FloatingOrigin,
            compute_distance_fog(WeatherCondition::ClearGoldenHour, 0.45),
            ExplorerCamera {
                yaw,
                pitch,
                walk_mode: false,
                speed_mps: 55.0,
                active_waypoint: wp_idx,
            },
        ));
    });

    // Spawn 5 concentric geometry clipmap rings covering 512m -> 16,384m
    let ring_specs: [(f64, f64, f64); 5] = [
        (480.0, 1024.0, 128.0),
        (960.0, 2048.0, 256.0),
        (1920.0, 4096.0, 512.0),
        (3840.0, 8192.0, 1024.0),
        (7680.0, 16384.0, 2048.0),
    ];

    commands.entity(root_entity).with_children(|parent| {
        for (idx, (inner, outer, snap)) in ring_specs.iter().enumerate() {
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.01, 0.01, 0.01))),
                MeshMaterial3d(palette.clipmap_mat.clone()),
                Transform::default(),
                CellCoord::ZERO,
                Visibility::Hidden,
                ClipmapRing {
                    ring_index: idx,
                    inner_half_extent: *inner,
                    outer_half_extent: *outer,
                    snap_step: *snap,
                    last_snap: [i64::MAX, i64::MAX],
                },
            ));
        }
    });

    commands.insert_resource(BigSpaceRootEntity(root_entity));
}

pub fn explorer_camera_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    config: Res<WorldConfig>,
    gen_res: Res<WorldGeneratorResource>,
    root_grid_query: Query<&Grid, With<BigSpace>>,
    mut cam_query: Query<(&mut Transform, &mut CellCoord, &mut ExplorerCamera), With<FloatingOrigin>>,
    mut quality_opt: Option<ResMut<ActiveQualityState>>,
    caps_opt: Option<Res<render_foundation::GraphicsCapabilities>>,
    mut weather_opt: Option<ResMut<AtmosphereAndWeatherState>>,
) {
    let Some(grid) = root_grid_query.iter().next() else {
        return;
    };
    let Some((mut tf, mut cell, mut cam)) = cam_query.iter_mut().next() else {
        return;
    };

    // Quality tier hotkeys (1-4)
    if let Some(ref mut quality) = quality_opt {
        let supports_atmo = caps_opt
            .as_ref()
            .map(|c| c.supports_atmosphere_scattering)
            .unwrap_or(false);
        if keys.just_pressed(KeyCode::Digit1) {
            quality.set_tier(world_core::QualityTier::Entry, supports_atmo);
        } else if keys.just_pressed(KeyCode::Digit2) {
            quality.set_tier(world_core::QualityTier::Balanced, supports_atmo);
        } else if keys.just_pressed(KeyCode::Digit3) {
            quality.set_tier(world_core::QualityTier::High, supports_atmo);
        } else if keys.just_pressed(KeyCode::Digit4) {
            quality.set_tier(world_core::QualityTier::Ultra, supports_atmo);
        } else if keys.just_pressed(KeyCode::KeyV) {
            quality.adaptive_resolution_enabled = !quality.adaptive_resolution_enabled;
        }
    }

    if let Some(ref mut weather) = weather_opt {
        if keys.just_pressed(KeyCode::KeyM) {
            weather.weather = weather.weather.next();
        }
        if keys.just_pressed(KeyCode::KeyT) {
            weather.cycle_sun = !weather.cycle_sun;
        }
    }

    if keys.just_pressed(KeyCode::KeyG) {
        cam.walk_mode = !cam.walk_mode;
    }

    // Region teleports (F1-F4) exercising BigSpace cross-region floating origin
    let teleport_idx = if keys.just_pressed(KeyCode::F1) {
        Some(0)
    } else if keys.just_pressed(KeyCode::F2) {
        Some(1)
    } else if keys.just_pressed(KeyCode::F3) {
        Some(2)
    } else if keys.just_pressed(KeyCode::F4) {
        Some(3)
    } else {
        None
    };

    if let Some(idx) = teleport_idx {
        let waypoints = default_region_waypoints(&config);
        let wp = waypoints[idx];
        let h = gen_res.0.sample_height(wp.world_xz[0], wp.world_xz[1]);
        let dest = DVec3::new(
            wp.world_xz[0],
            (h + 26.0).max(config.sea_level_meters + 10.0) as f64,
            wp.world_xz[1],
        );
        let (new_cell, new_local) = grid.translation_to_grid(dest);
        *cell = new_cell;
        tf.translation = new_local;
        cam.yaw = wp.look_yaw_deg.to_radians();
        cam.pitch = -0.22;
        cam.active_waypoint = idx;
    }

    // Mouse look while holding Left or Right mouse button
    if mouse_buttons.pressed(MouseButton::Left) || mouse_buttons.pressed(MouseButton::Right) {
        let delta = mouse_motion.delta;
        cam.yaw -= delta.x * 0.0032;
        cam.pitch = (cam.pitch - delta.y * 0.0032).clamp(-1.45, 1.45);
    }

    // Keyboard look fallback (Arrow keys)
    let dt = time.delta_secs().min(0.1);
    if keys.pressed(KeyCode::ArrowLeft) {
        cam.yaw += 1.4 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        cam.yaw -= 1.4 * dt;
    }
    if keys.pressed(KeyCode::ArrowUp) {
        cam.pitch = (cam.pitch + 1.0 * dt).clamp(-1.45, 1.45);
    }
    if keys.pressed(KeyCode::ArrowDown) {
        cam.pitch = (cam.pitch - 1.0 * dt).clamp(-1.45, 1.45);
    }

    tf.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);

    let forward = tf.forward().as_vec3();
    let right = tf.right().as_vec3();
    let mut move_dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        move_dir += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        move_dir -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        move_dir += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        move_dir -= right;
    }
    if !cam.walk_mode {
        if keys.pressed(KeyCode::KeyE) || keys.pressed(KeyCode::Space) {
            move_dir += Vec3::Y;
        }
        if keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::ControlLeft) {
            move_dir -= Vec3::Y;
        }
    }

    let boost = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        3.5
    } else {
        1.0
    };
    if move_dir.length_squared() > 1e-5 {
        let speed = if cam.walk_mode { 14.0 * boost } else { cam.speed_mps * boost };
        tf.translation += move_dir.normalize() * speed * dt;
    }

    // Ground clamp in walk mode or prevent falling under terrain
    let world_pos = grid.grid_position_double(&cell, &tf);
    let ground_h = gen_res.0.sample_height(world_pos.x, world_pos.z);
    if cam.walk_mode {
        let target_y = ground_h.max(config.sea_level_meters) + 2.4;
        let current_y = world_pos.y as f32;
        tf.translation.y += (target_y - current_y) * (dt * 10.0).min(1.0);
    } else if (world_pos.y as f32) < ground_h + 2.5 {
        tf.translation.y += (ground_h + 2.5) - world_pos.y as f32;
    }
}

pub fn stream_world_chunks_system(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    config: Res<WorldConfig>,
    gen_res: Res<WorldGeneratorResource>,
    palette: Res<SharedScenePalette>,
    root_ent: Res<BigSpaceRootEntity>,
    mut chunk_mgr: ResMut<ChunkEntityManager>,
    quality_opt: Option<Res<ActiveQualityState>>,
    root_grid_query: Query<&Grid, With<BigSpace>>,
    cam_query: Query<(&CellCoord, &Transform), With<FloatingOrigin>>,
) {
    let Some(quality) = quality_opt else {
        return;
    };
    let Some(grid) = root_grid_query.iter().next() else {
        return;
    };
    let Some((cam_cell, cam_tf)) = cam_query.iter().next() else {
        return;
    };

    let cam_world = grid.grid_position_double(cam_cell, cam_tf);
    let cam_chunk = ChunkId::from_world_xz(cam_world.x, cam_world.z, &config);
    let fwd = cam_tf.forward().as_vec3();

    let delta = chunk_mgr
        .planner
        .plan_step(cam_chunk, [fwd.x, fwd.z], &quality.profile);

    for evict_chunk in delta.to_evict {
        if let Some((ent, _)) = chunk_mgr.spawned.remove(&evict_chunk) {
            commands.entity(ent).despawn();
        }
    }

    // Handle LOD upgrades by replacing the chunk entity cleanly
    for (chunk, new_lod) in delta.to_upgrade_lod {
        if let Some((old_ent, _)) = chunk_mgr.spawned.remove(&chunk) {
            commands.entity(old_ent).despawn();
        }
        spawn_chunk_entity(
            &mut commands,
            &mut meshes,
            root_ent.0,
            grid,
            &gen_res.0,
            &palette,
            &mut chunk_mgr,
            chunk,
            new_lod,
            quality.profile.vegetation_density,
        );
    }

    for (chunk, lod) in delta.to_load {
        spawn_chunk_entity(
            &mut commands,
            &mut meshes,
            root_ent.0,
            grid,
            &gen_res.0,
            &palette,
            &mut chunk_mgr,
            chunk,
            lod,
            quality.profile.vegetation_density,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_chunk_entity(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    root_entity: Entity,
    grid: &Grid,
    generator: &world_core::WorldGenerator,
    palette: &SharedScenePalette,
    chunk_mgr: &mut ChunkEntityManager,
    chunk: ChunkId,
    lod: TerrainLod,
    veg_density: f32,
) {
    let cfg = generator.config();
    let (cx, cz) = chunk.world_center_xz(cfg);
    let (chunk_cell, chunk_local) = grid.translation_to_grid(DVec3::new(cx, 0.0, cz));
    let (mesh, stats) = build_terrain_chunk_mesh(generator, chunk, lod);
    chunk_mgr.total_meshopt_acmr_before += stats.acmr_before as f64;
    chunk_mgr.total_meshopt_acmr_after += stats.acmr_after as f64;
    chunk_mgr.meshopt_chunk_samples += 1;

    let mesh_handle = meshes.add(mesh);
    let content = if matches!(lod, TerrainLod::Lod0 | TerrainLod::Lod1) {
        Some(populate_chunk_content(generator, chunk, veg_density))
    } else {
        None
    };

    let mut spawned_id = Entity::PLACEHOLDER;
    commands.entity(root_entity).with_children(|parent| {
        let mut ec = parent.spawn((
            Mesh3d(mesh_handle),
            MeshMaterial3d(palette.terrain_mat.clone()),
            Transform::from_translation(chunk_local),
            chunk_cell,
            Visibility::Visible,
        ));
        if let Some(content) = content {
            ec.with_children(|chunk_children| {
                for lm in &content.landmarks {
                    let local_pos = Vec3::new(
                        (lm.world_pos[0] - cx) as f32,
                        lm.world_pos[1] as f32,
                        (lm.world_pos[2] - cz) as f32,
                    );
                    spawn_landmark_children(chunk_children, palette, lm, local_pos);
                }
                for veg in &content.vegetation {
                    let local_pos = Vec3::new(
                        (veg.world_pos[0] - cx) as f32,
                        veg.world_pos[1] as f32,
                        (veg.world_pos[2] - cz) as f32,
                    );
                    spawn_vegetation_children(chunk_children, palette, veg, local_pos);
                }
            });
        }
        spawned_id = ec.id();
    });
    chunk_mgr.spawned.insert(chunk, (spawned_id, lod));
}

pub fn update_clipmap_rings_system(
    mut meshes: ResMut<Assets<Mesh>>,
    gen_res: Res<WorldGeneratorResource>,
    quality_opt: Option<Res<ActiveQualityState>>,
    root_grid_query: Query<&Grid, With<BigSpace>>,
    cam_query: Query<(&CellCoord, &Transform), With<FloatingOrigin>>,
    mut ring_query: Query<(
        &mut ClipmapRing,
        &Mesh3d,
        &mut Transform,
        &mut CellCoord,
        &mut Visibility,
    ), Without<FloatingOrigin>>,
) {
    let Some(quality) = quality_opt else {
        return;
    };
    let Some(grid) = root_grid_query.iter().next() else {
        return;
    };
    let Some((cam_cell, cam_tf)) = cam_query.iter().next() else {
        return;
    };

    let cam_world = grid.grid_position_double(cam_cell, cam_tf);
    let max_rings = quality.profile.clipmap_rings;

    for (mut ring, mesh_handle, mut tf, mut cell, mut vis) in &mut ring_query {
        if ring.ring_index >= max_rings {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Visible;

        let snap_ix = (cam_world.x / ring.snap_step).round() as i64;
        let snap_iz = (cam_world.z / ring.snap_step).round() as i64;

        if [snap_ix, snap_iz] != ring.last_snap {
            ring.last_snap = [snap_ix, snap_iz];
            let snap_x = snap_ix as f64 * ring.snap_step;
            let snap_z = snap_iz as f64 * ring.snap_step;
            let new_mesh = build_clipmap_ring_mesh(
                &gen_res.0,
                snap_x,
                snap_z,
                ring.inner_half_extent,
                ring.outer_half_extent,
                36,
            );
            if let Some(slot) = meshes.get_mut(&mesh_handle.0) {
                *slot = new_mesh;
            }
            let (new_cell, new_local) = grid.translation_to_grid(DVec3::new(snap_x, 0.0, snap_z));
            *cell = new_cell;
            tf.translation = new_local;
        }
    }
}

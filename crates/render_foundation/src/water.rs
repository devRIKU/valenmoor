use bevy::prelude::*;
use world_core::WorldConfig;

use crate::architecture::SharedScenePalette;

#[derive(Component)]
pub struct OceanWaterPlaneTag;

/// Spawns a camera-following sea-level water surface so coastal fjords, river basins,
/// and low-lying valleys reflect sky & terrain smoothly across the entire continent.
pub fn spawn_water_plane(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &SharedScenePalette,
    config: &WorldConfig,
) {
    let plane = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(16_000.0)));
    commands.spawn((
        Mesh3d(plane),
        MeshMaterial3d(palette.water_mat.clone()),
        Transform::from_xyz(0.0, config.sea_level_meters + 0.4, 0.0),
        OceanWaterPlaneTag,
    ));
}

pub fn follow_camera_water_system(
    cam_query: Query<&GlobalTransform, (With<Camera3d>, Without<OceanWaterPlaneTag>)>,
    mut water_query: Query<&mut Transform, With<OceanWaterPlaneTag>>,
    time: Res<Time>,
) {
    let Some(cam_gt) = cam_query.iter().next() else {
        return;
    };
    let cam_pos = cam_gt.translation();
    let gentle_tide = (time.elapsed_secs() * 0.55).sin() * 0.14;
    for mut tf in &mut water_query {
        tf.translation.x = cam_pos.x;
        tf.translation.z = cam_pos.z;
        tf.translation.y = 0.4 + gentle_tide;
    }
}

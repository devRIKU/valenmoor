use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use world_core::{LandmarkKind, LandmarkPlacement, VegetationKind, VegetationPlacement};

#[derive(Resource, Clone)]
pub struct SharedScenePalette {
    pub terrain_mat: Handle<StandardMaterial>,
    pub clipmap_mat: Handle<StandardMaterial>,
    pub limestone_mat: Handle<StandardMaterial>,
    pub slate_roof_mat: Handle<StandardMaterial>,
    pub oak_timber_mat: Handle<StandardMaterial>,
    pub plaster_mat: Handle<StandardMaterial>,
    pub banner_crimson_mat: Handle<StandardMaterial>,
    pub lantern_emissive_mat: Handle<StandardMaterial>,
    pub rune_emissive_mat: Handle<StandardMaterial>,
    pub oak_canopy_mat: Handle<StandardMaterial>,
    pub pine_canopy_mat: Handle<StandardMaterial>,
    pub shrub_mat: Handle<StandardMaterial>,
    pub boulder_mat: Handle<StandardMaterial>,
    pub water_mat: Handle<StandardMaterial>,

    // Reusable primitive handles for GPU instancing / batching
    pub box_mesh: Handle<Mesh>,
    pub cyl_mesh: Handle<Mesh>,
    pub cone_mesh: Handle<Mesh>,
    pub sphere_mesh: Handle<Mesh>,
    pub icosphere_mesh: Handle<Mesh>,
}

impl SharedScenePalette {
    pub fn init(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        Self {
            terrain_mat: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.92,
                reflectance: 0.22,
                ..default()
            }),
            clipmap_mat: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.95,
                reflectance: 0.15,
                ..default()
            }),
            limestone_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.79, 0.75, 0.68),
                perceptual_roughness: 0.86,
                reflectance: 0.3,
                ..default()
            }),
            slate_roof_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.22, 0.27, 0.34),
                perceptual_roughness: 0.72,
                reflectance: 0.35,
                ..default()
            }),
            oak_timber_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.35, 0.23, 0.15),
                perceptual_roughness: 0.88,
                reflectance: 0.2,
                ..default()
            }),
            plaster_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.90, 0.86, 0.77),
                perceptual_roughness: 0.90,
                ..default()
            }),
            banner_crimson_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.62, 0.14, 0.16),
                perceptual_roughness: 0.76,
                ..default()
            }),
            lantern_emissive_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.72, 0.3),
                emissive: LinearRgba::rgb(4.5, 2.3, 0.6),
                ..default()
            }),
            rune_emissive_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.35, 0.88, 1.0),
                emissive: LinearRgba::rgb(0.5, 3.2, 4.6),
                ..default()
            }),
            oak_canopy_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.24, 0.44, 0.20),
                perceptual_roughness: 0.86,
                ..default()
            }),
            pine_canopy_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.14, 0.32, 0.23),
                perceptual_roughness: 0.84,
                ..default()
            }),
            shrub_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.29, 0.48, 0.22),
                perceptual_roughness: 0.90,
                ..default()
            }),
            boulder_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.45, 0.46, 0.48),
                perceptual_roughness: 0.92,
                ..default()
            }),
            water_mat: materials.add(StandardMaterial {
                base_color: Color::srgba(0.11, 0.36, 0.42, 0.82),
                perceptual_roughness: 0.12,
                metallic: 0.08,
                reflectance: 0.88,
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
            box_mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            cyl_mesh: meshes.add(Cylinder::new(0.5, 1.0)),
            cone_mesh: meshes.add(Cone::new(0.5, 1.0)),
            sphere_mesh: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
            icosphere_mesh: meshes.add(Sphere::new(0.5).mesh().ico(0).unwrap()),
        }
    }
}

const LANDMARK_HERO_VISIBILITY: VisibilityRange = VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 750.0..900.0,
    use_aabb: false,
};

const LANDMARK_DETAIL_VISIBILITY: VisibilityRange = VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 220.0..280.0,
    use_aabb: false,
};

const TREE_VISIBILITY: VisibilityRange = VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 380.0..450.0,
    use_aabb: false,
};

const PROP_VISIBILITY: VisibilityRange = VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 210.0..260.0,
    use_aabb: false,
};

/// Spawns a stylized medieval landmark anchored to its chunk entity at `local_pos`.
pub fn spawn_landmark_children(
    parent: &mut ChildSpawnerCommands,
    palette: &SharedScenePalette,
    lm: &LandmarkPlacement,
    local_pos: Vec3,
) {
    parent
        .spawn((
            Transform::from_translation(local_pos)
                .with_rotation(Quat::from_rotation_y(lm.yaw_radians))
                .with_scale(Vec3::splat(lm.scale)),
            Visibility::default(),
        ))
        .with_children(|root| match lm.kind {
            LandmarkKind::MedievalKeep => {
                // Stepped limestone foundation plinth embedded -1.5m into slope
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 0.5, 0.0).with_scale(Vec3::new(15.0, 4.0, 15.0)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Main citadel body
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 7.0, 0.0).with_scale(Vec3::new(11.0, 10.0, 11.0)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Central high donjon tower + slate spire
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 14.5, 0.0).with_scale(Vec3::new(6.0, 8.0, 6.0)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.cone_mesh.clone()),
                    MeshMaterial3d(palette.slate_roof_mat.clone()),
                    Transform::from_xyz(0.0, 21.0, 0.0).with_scale(Vec3::new(7.4, 5.2, 7.4)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // 4 corner turrets with conical slate roofs
                for (tx, tz) in [(-5.4, -5.4), (5.4, -5.4), (-5.4, 5.4), (5.4, 5.4)] {
                    root.spawn((
                        Mesh3d(palette.cyl_mesh.clone()),
                        MeshMaterial3d(palette.limestone_mat.clone()),
                        Transform::from_xyz(tx, 8.5, tz).with_scale(Vec3::new(3.2, 13.0, 3.2)),
                        LANDMARK_HERO_VISIBILITY.clone(),
                    ));
                    root.spawn((
                        Mesh3d(palette.cone_mesh.clone()),
                        MeshMaterial3d(palette.slate_roof_mat.clone()),
                        Transform::from_xyz(tx, 16.5, tz).with_scale(Vec3::new(3.8, 3.4, 3.8)),
                        LANDMARK_HERO_VISIBILITY.clone(),
                    ));
                }
                // Detail tier: heraldic crimson banners + glowing amber gatehouse & slit windows
                for bx in [-2.8, 2.8] {
                    root.spawn((
                        Mesh3d(palette.box_mesh.clone()),
                        MeshMaterial3d(palette.banner_crimson_mat.clone()),
                        Transform::from_xyz(bx, 8.5, 5.62).with_scale(Vec3::new(1.1, 4.2, 0.18)),
                        LANDMARK_DETAIL_VISIBILITY.clone(),
                    ));
                }
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.lantern_emissive_mat.clone()),
                    Transform::from_xyz(0.0, 4.2, 5.6).with_scale(Vec3::new(1.6, 2.4, 0.22)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.lantern_emissive_mat.clone()),
                    Transform::from_xyz(0.0, 15.0, 3.08).with_scale(Vec3::new(0.8, 1.8, 0.2)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
            }
            LandmarkKind::Watchtower => {
                // Stone base + timber belfry gallery + slate roof + glowing beacon
                root.spawn((
                    Mesh3d(palette.cyl_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 4.5, 0.0).with_scale(Vec3::new(4.2, 11.0, 4.2)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.oak_timber_mat.clone()),
                    Transform::from_xyz(0.0, 10.6, 0.0).with_scale(Vec3::new(5.0, 2.2, 5.0)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.cone_mesh.clone()),
                    MeshMaterial3d(palette.slate_roof_mat.clone()),
                    Transform::from_xyz(0.0, 13.8, 0.0).with_scale(Vec3::new(5.8, 4.2, 5.8)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.sphere_mesh.clone()),
                    MeshMaterial3d(palette.lantern_emissive_mat.clone()),
                    Transform::from_xyz(0.0, 10.8, 2.55).with_scale(Vec3::splat(0.7)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
            }
            LandmarkKind::TimberCottage => {
                // Stone plinth
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 0.4, 0.0).with_scale(Vec3::new(6.8, 2.0, 5.2)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Cream plaster cottage walls
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.plaster_mat.clone()),
                    Transform::from_xyz(0.0, 2.7, 0.0).with_scale(Vec3::new(6.2, 3.0, 4.6)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Steep pitched slate roof
                root.spawn((
                    Mesh3d(palette.cone_mesh.clone()),
                    MeshMaterial3d(palette.slate_roof_mat.clone()),
                    Transform::from_xyz(0.0, 5.7, 0.0)
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4))
                        .with_scale(Vec3::new(8.2, 3.2, 6.6)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Timber corner posts + glowing warm window
                for (px, pz) in [(-3.05, -2.25), (3.05, -2.25), (-3.05, 2.25), (3.05, 2.25)] {
                    root.spawn((
                        Mesh3d(palette.box_mesh.clone()),
                        MeshMaterial3d(palette.oak_timber_mat.clone()),
                        Transform::from_xyz(px, 2.7, pz).with_scale(Vec3::new(0.35, 3.1, 0.35)),
                        LANDMARK_DETAIL_VISIBILITY.clone(),
                    ));
                }
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.lantern_emissive_mat.clone()),
                    Transform::from_xyz(1.3, 2.6, 2.34).with_scale(Vec3::new(0.9, 1.0, 0.14)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
            }
            LandmarkKind::StoneBridge => {
                // Span deck + end piers + parapets
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 0.5, 0.0).with_scale(Vec3::new(14.0, 1.4, 4.4)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                for sx in [-5.5, 5.5] {
                    root.spawn((
                        Mesh3d(palette.box_mesh.clone()),
                        MeshMaterial3d(palette.limestone_mat.clone()),
                        Transform::from_xyz(sx, -2.2, 0.0).with_scale(Vec3::new(2.4, 5.0, 4.2)),
                        LANDMARK_HERO_VISIBILITY.clone(),
                    ));
                }
                for sz in [-2.0, 2.0] {
                    root.spawn((
                        Mesh3d(palette.box_mesh.clone()),
                        MeshMaterial3d(palette.limestone_mat.clone()),
                        Transform::from_xyz(0.0, 1.55, sz).with_scale(Vec3::new(14.0, 0.9, 0.4)),
                        LANDMARK_DETAIL_VISIBILITY.clone(),
                    ));
                }
            }
            LandmarkKind::AncientMonolith => {
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 4.5, 0.0)
                        .with_rotation(Quat::from_rotation_z(0.06))
                        .with_scale(Vec3::new(2.2, 10.5, 1.6)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.rune_emissive_mat.clone()),
                    Transform::from_xyz(0.0, 5.2, 0.82)
                        .with_rotation(Quat::from_rotation_z(0.06))
                        .with_scale(Vec3::new(0.42, 6.2, 0.12)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
            }
            LandmarkKind::Windmill => {
                root.spawn((
                    Mesh3d(palette.cyl_mesh.clone()),
                    MeshMaterial3d(palette.limestone_mat.clone()),
                    Transform::from_xyz(0.0, 4.5, 0.0).with_scale(Vec3::new(4.4, 10.0, 4.4)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.cone_mesh.clone()),
                    MeshMaterial3d(palette.slate_roof_mat.clone()),
                    Transform::from_xyz(0.0, 10.8, 0.0).with_scale(Vec3::new(4.8, 3.0, 4.8)),
                    LANDMARK_HERO_VISIBILITY.clone(),
                ));
                // Cross-braced sails
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.oak_timber_mat.clone()),
                    Transform::from_xyz(0.0, 8.0, 2.5)
                        .with_rotation(Quat::from_rotation_z(0.35))
                        .with_scale(Vec3::new(0.4, 10.5, 0.25)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
                root.spawn((
                    Mesh3d(palette.box_mesh.clone()),
                    MeshMaterial3d(palette.oak_timber_mat.clone()),
                    Transform::from_xyz(0.0, 8.0, 2.5)
                        .with_rotation(Quat::from_rotation_z(0.35 + std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::new(0.4, 10.5, 0.25)),
                    LANDMARK_DETAIL_VISIBILITY.clone(),
                ));
            }
        });
}

/// Spawns distance-adaptive stylized vegetation/boulder props anchored to terrain.
pub fn spawn_vegetation_children(
    parent: &mut ChildSpawnerCommands,
    palette: &SharedScenePalette,
    veg: &VegetationPlacement,
    local_pos: Vec3,
) {
    match veg.kind {
        VegetationKind::OakTree => {
            let s = veg.scale;
            parent.spawn((
                Mesh3d(palette.cyl_mesh.clone()),
                MeshMaterial3d(palette.oak_timber_mat.clone()),
                Transform::from_translation(local_pos + Vec3::Y * (1.8 * s))
                    .with_rotation(Quat::from_rotation_y(veg.yaw_radians))
                    .with_scale(Vec3::new(0.75 * s, 4.2 * s, 0.75 * s)),
                TREE_VISIBILITY.clone(),
            ));
            for (ox, oy, oz, rad) in [
                (0.0, 4.8, 0.0, 3.6),
                (-1.2, 4.1, 0.7, 2.6),
                (1.1, 4.2, -0.6, 2.5),
            ] {
                parent.spawn((
                    Mesh3d(palette.sphere_mesh.clone()),
                    MeshMaterial3d(palette.oak_canopy_mat.clone()),
                    Transform::from_translation(local_pos + Vec3::new(ox * s, oy * s, oz * s))
                        .with_scale(Vec3::new(rad * s, rad * 0.78 * s, rad * s)),
                    TREE_VISIBILITY.clone(),
                ));
            }
        }
        VegetationKind::AlpinePine => {
            let s = veg.scale;
            parent.spawn((
                Mesh3d(palette.cyl_mesh.clone()),
                MeshMaterial3d(palette.oak_timber_mat.clone()),
                Transform::from_translation(local_pos + Vec3::Y * (1.6 * s))
                    .with_scale(Vec3::new(0.55 * s, 3.6 * s, 0.55 * s)),
                TREE_VISIBILITY.clone(),
            ));
            for (oy, w, h) in [(3.6, 3.4, 3.2), (5.5, 2.6, 2.8), (7.1, 1.8, 2.4)] {
                parent.spawn((
                    Mesh3d(palette.cone_mesh.clone()),
                    MeshMaterial3d(palette.pine_canopy_mat.clone()),
                    Transform::from_translation(local_pos + Vec3::Y * (oy * s))
                        .with_rotation(Quat::from_rotation_y(veg.yaw_radians))
                        .with_scale(Vec3::new(w * s, h * s, w * s)),
                    TREE_VISIBILITY.clone(),
                ));
            }
        }
        VegetationKind::HighlandBoulder => {
            let s = veg.scale;
            parent.spawn((
                Mesh3d(palette.icosphere_mesh.clone()),
                MeshMaterial3d(palette.boulder_mat.clone()),
                Transform::from_translation(local_pos + Vec3::Y * (0.4 * s))
                    .with_rotation(Quat::from_rotation_y(veg.yaw_radians))
                    .with_scale(Vec3::new(2.2 * s, 1.3 * s, 1.8 * s)),
                PROP_VISIBILITY.clone(),
            ));
        }
        VegetationKind::ShrubCluster => {
            let s = veg.scale;
            parent.spawn((
                Mesh3d(palette.sphere_mesh.clone()),
                MeshMaterial3d(palette.shrub_mat.clone()),
                Transform::from_translation(local_pos + Vec3::Y * (0.55 * s))
                    .with_rotation(Quat::from_rotation_y(veg.yaw_radians))
                    .with_scale(Vec3::new(1.8 * s, 1.15 * s, 1.6 * s)),
                PROP_VISIBILITY.clone(),
            ));
        }
    }
}

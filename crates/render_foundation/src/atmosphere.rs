use crate::capabilities::{ActiveQualityState, GraphicsCapabilities};
use bevy::light::{
    atmosphere::ScatteringMedium, light_consts::lux, Atmosphere, AtmosphereEnvironmentMapLight,
    CascadeShadowConfigBuilder, NotShadowCaster, SunDisk,
};
use bevy::pbr::{AtmosphereSettings, DistanceFog, FogFalloff};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherCondition {
    ClearGoldenHour,
    MistyHighlands,
    StormSquall,
}

impl WeatherCondition {
    pub fn next(self) -> Self {
        match self {
            WeatherCondition::ClearGoldenHour => WeatherCondition::MistyHighlands,
            WeatherCondition::MistyHighlands => WeatherCondition::StormSquall,
            WeatherCondition::StormSquall => WeatherCondition::ClearGoldenHour,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            WeatherCondition::ClearGoldenHour => "Golden Hour (Clear)",
            WeatherCondition::MistyHighlands => "Misty Highlands",
            WeatherCondition::StormSquall => "Highland Squall",
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct AtmosphereAndWeatherState {
    /// Time of day normalized [0.0, 1.0], where 0.28 is crisp golden-hour morning.
    pub time_of_day: f32,
    pub cycle_sun: bool,
    pub weather: WeatherCondition,
    pub scattering_attached: bool,
}

impl Default for AtmosphereAndWeatherState {
    fn default() -> Self {
        Self {
            time_of_day: 0.27,
            cycle_sun: false,
            weather: WeatherCondition::ClearGoldenHour,
            scattering_attached: false,
        }
    }
}

#[derive(Component)]
pub struct SunLightTag;

#[derive(Component)]
pub struct FallbackSkyDomeTag;

pub fn build_cascade_shadow_config(max_distance: f32, num_cascades: usize) -> bevy::light::CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: num_cascades.clamp(1, 4),
        minimum_distance: 0.5,
        maximum_distance: max_distance,
        first_cascade_far_bound: (max_distance * 0.08).max(16.0),
        overlap_proportion: 0.25,
    }
    .build()
}

/// Builds a camera-relative distance fog profile tailored to the current weather & sun elevation.
pub fn compute_distance_fog(weather: WeatherCondition, sun_elevation: f32) -> DistanceFog {
    let day_factor = ((sun_elevation + 0.15) / 0.7).clamp(0.15, 1.0);
    match weather {
        WeatherCondition::ClearGoldenHour => {
            let ext = Color::srgb(0.46 * day_factor, 0.58 * day_factor, 0.75 * day_factor);
            let insc = Color::srgb(0.84 * day_factor, 0.86 * day_factor, 0.94 * day_factor);
            DistanceFog {
                color: Color::srgba(0.62 * day_factor, 0.74 * day_factor, 0.88 * day_factor, 1.0),
                directional_light_color: Color::srgba(1.0, 0.90, 0.72, 0.45 * day_factor),
                directional_light_exponent: 24.0,
                falloff: FogFalloff::from_visibility_colors(5200.0, ext, insc),
            }
        }
        WeatherCondition::MistyHighlands => {
            let ext = Color::srgb(0.56 * day_factor, 0.63 * day_factor, 0.68 * day_factor);
            let insc = Color::srgb(0.75 * day_factor, 0.79 * day_factor, 0.82 * day_factor);
            DistanceFog {
                color: Color::srgba(0.66 * day_factor, 0.72 * day_factor, 0.76 * day_factor, 1.0),
                directional_light_color: Color::srgba(0.95, 0.92, 0.85, 0.25 * day_factor),
                directional_light_exponent: 12.0,
                falloff: FogFalloff::from_visibility_colors(1450.0, ext, insc),
            }
        }
        WeatherCondition::StormSquall => {
            let ext = Color::srgb(0.24 * day_factor, 0.29 * day_factor, 0.36 * day_factor);
            let insc = Color::srgb(0.36 * day_factor, 0.41 * day_factor, 0.48 * day_factor);
            DistanceFog {
                color: Color::srgba(0.30 * day_factor, 0.35 * day_factor, 0.42 * day_factor, 1.0),
                directional_light_color: Color::srgba(0.70, 0.78, 0.88, 0.15 * day_factor),
                directional_light_exponent: 8.0,
                falloff: FogFalloff::from_visibility_colors(850.0, ext, insc),
            }
        }
    }
}

pub fn setup_lighting_and_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(AtmosphereAndWeatherState::default());

    // Stylized sky dome fallback (visible on WebGL2 or Entry tier when Atmosphere LUT is off)
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(24, 16))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.46, 0.68, 0.92),
            unlit: true,
            cull_mode: None,
            ..default()
        })),
        Transform::from_scale(Vec3::splat(18_000.0)),
        NotShadowCaster,
        FallbackSkyDomeTag,
        Visibility::Visible,
    ));

    // Sun directional light with tuned shadow cascades
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.94, 0.84),
            illuminance: lux::RAW_SUNLIGHT * 0.45,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(120.0, 140.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
        build_cascade_shadow_config(360.0, 3),
        SunDisk::EARTH,
        SunLightTag,
    ));

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.68, 0.78, 0.95),
        brightness: 420.0,
        ..default()
    });
}

/// Attaches Bevy PBR `Atmosphere` scattering when hardware supports it, or keeps the
/// WebGL2-safe fallback sky dome + distance fog.
pub fn sync_atmosphere_and_weather_system(
    mut commands: Commands,
    time: Res<Time>,
    caps: Option<Res<GraphicsCapabilities>>,
    quality: Option<Res<ActiveQualityState>>,
    mut state: ResMut<AtmosphereAndWeatherState>,
    mut scattering_mediums: ResMut<Assets<ScatteringMedium>>,
    mut sun_query: Query<(&mut Transform, &mut DirectionalLight), With<SunLightTag>>,
    mut cam_query: Query<(Entity, &mut DistanceFog), With<Camera3d>>,
    mut sky_dome_query: Query<(&mut Visibility, &MeshMaterial3d<StandardMaterial>), With<FallbackSkyDomeTag>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    camera_pos_query: Query<&GlobalTransform, With<Camera3d>>,
) {
    if state.cycle_sun {
        state.time_of_day = (state.time_of_day + time.delta_secs() * 0.025) % 1.0;
    }

    let sun_angle = (state.time_of_day - 0.25) * PI * 2.0;
    let sun_dir = Vec3::new(sun_angle.cos() * 0.65, sun_angle.sin(), 0.48).normalize();
    let sun_elevation = sun_dir.y;

    let want_atmosphere = caps
        .as_ref()
        .map(|c| c.supports_atmosphere_scattering)
        .unwrap_or(false)
        && quality
            .as_ref()
            .map(|q| q.profile.enable_atmosphere_scattering)
            .unwrap_or(false);

    if want_atmosphere && !state.scattering_attached {
        let medium = scattering_mediums.add(ScatteringMedium::earth(128, 128));
        commands.spawn(Atmosphere::earth(medium));
        for (cam_ent, _) in &cam_query {
            commands.entity(cam_ent).insert((
                AtmosphereSettings::default(),
                AtmosphereEnvironmentMapLight::default(),
            ));
        }
        state.scattering_attached = true;
    }

    // Update sky dome visibility & tint for fallback
    let cam_world_pos = camera_pos_query
        .iter()
        .next()
        .map(|gt| gt.translation())
        .unwrap_or(Vec3::ZERO);
    for (mut vis, mat_handle) in &mut sky_dome_query {
        *vis = if state.scattering_attached {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        if let Some(mat) = std_materials.get_mut(&mat_handle.0) {
            let day = ((sun_elevation + 0.12) / 0.7).clamp(0.12, 1.0);
            mat.base_color = match state.weather {
                WeatherCondition::ClearGoldenHour => Color::srgb(0.42 * day, 0.67 * day, 0.94 * day),
                WeatherCondition::MistyHighlands => Color::srgb(0.62 * day, 0.70 * day, 0.76 * day),
                WeatherCondition::StormSquall => Color::srgb(0.28 * day, 0.34 * day, 0.42 * day),
            };
        }
    }

    // Update directional sun light
    for (mut tf, mut light) in &mut sun_query {
        let sun_pos = cam_world_pos + sun_dir * 400.0;
        *tf = Transform::from_translation(sun_pos).looking_at(cam_world_pos, Vec3::Y);
        let day = ((sun_elevation + 0.08) / 0.65).clamp(0.05, 1.0);
        let weather_mul = match state.weather {
            WeatherCondition::ClearGoldenHour => 1.0,
            WeatherCondition::MistyHighlands => 0.68,
            WeatherCondition::StormSquall => 0.38,
        };
        light.illuminance = if state.scattering_attached {
            lux::RAW_SUNLIGHT * 0.85 * weather_mul
        } else {
            28_000.0 * day * weather_mul
        };
        let warmth = (1.0 - sun_elevation.clamp(0.0, 0.8)).powf(1.5);
        light.color = Color::srgb(1.0, 0.95 - warmth * 0.22, 0.88 - warmth * 0.42);
    }

    ambient.brightness = match state.weather {
        WeatherCondition::ClearGoldenHour => 480.0,
        WeatherCondition::MistyHighlands => 620.0,
        WeatherCondition::StormSquall => 340.0,
    };

    let fog = compute_distance_fog(state.weather, sun_elevation);
    for (_, mut cam_fog) in &mut cam_query {
        *cam_fog = fog.clone();
    }
}

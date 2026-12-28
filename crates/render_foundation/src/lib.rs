pub mod architecture;
pub mod atmosphere;
pub mod capabilities;
pub mod clipmap;
pub mod terrain_mesh;
pub mod water;

pub use architecture::{
    spawn_landmark_children, spawn_vegetation_children, SharedScenePalette,
};
pub use atmosphere::{
    build_cascade_shadow_config, compute_distance_fog, setup_lighting_and_sky,
    sync_atmosphere_and_weather_system, AtmosphereAndWeatherState, WeatherCondition,
};
pub use capabilities::{
    probe_capabilities_system, ActiveQualityState, GraphicsBackendKind, GraphicsCapabilities,
    RequestedQualityTier,
};
pub use clipmap::build_clipmap_ring_mesh;
pub use terrain_mesh::{build_terrain_chunk_mesh, compute_terrain_vertex_color, MeshOptStats};
pub use water::{follow_camera_water_system, spawn_water_plane, OceanWaterPlaneTag};

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{ChunkId, TerrainLod, WorldConfig, WorldGenerator};

    #[test]
    fn terrain_chunk_mesh_and_meshopt_optimization_succeed() {
        let cfg = WorldConfig::default();
        let generator = WorldGenerator::new(cfg.clone());
        let chunk = ChunkId::from_world_xz(cfg.region_size_meters * 0.35, cfg.region_size_meters * 0.38, &cfg);
        let (mesh, stats) = build_terrain_chunk_mesh(&generator, chunk, TerrainLod::Lod0);
        assert!(stats.vertex_count > 33 * 33);
        assert!(stats.triangle_count >= 32 * 32 * 2);
        assert!(stats.acmr_after <= stats.acmr_before + 0.05);
        assert!(mesh.attribute(Mesh::ATTRIBUTE_POSITION).is_some());
        assert!(mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_some());
        assert!(mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some());
    }

    #[test]
    fn clipmap_ring_mesh_hollows_inner_square_and_covers_outer_horizon() {
        let cfg = WorldConfig::default();
        let generator = WorldGenerator::new(cfg);
        let mesh = build_clipmap_ring_mesh(&generator, 1500.0, 1500.0, 512.0, 1024.0, 32);
        let tri_count = mesh.indices().unwrap().len() / 3;
        // 32x32 total = 1024 cells; inner half-extent 512 out of 1024 = 16x16 = 256 cells hollowed -> 768 cells * 2 tris = 1536
        assert_eq!(tri_count, 768 * 2);
    }
}

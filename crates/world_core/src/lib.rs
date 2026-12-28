pub mod biome;
pub mod config;
pub mod coords;
pub mod quality;
pub mod streaming;
pub mod structures;
pub mod terrain_gen;

pub use biome::{classify_biome, BiomeId};
pub use config::{ConfigError, WorldConfig, WORLD_CONFIG_SCHEMA_VERSION};
pub use coords::{
    default_region_waypoints, ChunkId, RegionArchetype, RegionDescriptor, RegionId,
    RegionWaypoint, SubregionId, TileId, WorldCoord,
};
pub use quality::{FrameTimeMetrics, FrameTimeMonitor, QualityProfile, QualityTier};
pub use streaming::{ChunkStreamingPlanner, ResidentChunkMeta, StreamingDelta, TerrainLod};
pub use structures::{
    populate_chunk_content, ChunkContent, LandmarkKind, LandmarkPlacement, VegetationKind,
    VegetationPlacement,
};
pub use terrain_gen::{apply_thermal_erosion, TerrainSample, WorldGenerator};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_config_hierarchy_validates() {
        let cfg = WorldConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.chunks_per_tile_axis(), 4);
        assert_eq!(cfg.tiles_per_subregion_axis(), 4);
        assert_eq!(cfg.subregions_per_region_axis(), 4);
        assert_eq!(cfg.chunks_per_region_axis(), 64);

        let mut bad = cfg.clone();
        bad.schema_version = 99;
        assert!(matches!(
            bad.validate(),
            Err(ConfigError::UnsupportedSchemaVersion(99))
        ));

        let mut bad_scale = cfg;
        bad_scale.tile_size_meters = 100.0; // not divisible by 64
        assert!(matches!(
            bad_scale.validate(),
            Err(ConfigError::InvalidHierarchyScale(_))
        ));
    }

    #[test]
    fn large_world_coords_preserve_submillimeter_precision_at_10000km() {
        let cell_size = 64.0f32;
        let far_a = WorldCoord::from_meters([10_000_000.25, 142.5, -8_500_000.125], cell_size);
        let far_b = WorldCoord::from_meters([10_000_005.75, 144.0, -8_499_996.625], cell_size);
        let rel = far_b.relative_to(far_a);
        assert!((rel[0] - 5.5).abs() < 1e-4, "dx={}", rel[0]);
        assert!((rel[1] - 1.5).abs() < 1e-4, "dy={}", rel[1]);
        assert!((rel[2] - 3.5).abs() < 1e-4, "dz={}", rel[2]);

        let roundtrip = far_a.to_meters();
        assert!((roundtrip[0] - 10_000_000.25).abs() < 1e-4);
    }

    #[test]
    fn deterministic_terrain_across_identical_seeds() {
        let cfg = WorldConfig::default();
        let gen_a = WorldGenerator::new(cfg.clone());
        let gen_b = WorldGenerator::new(cfg);

        for i in -5..=5 {
            let x = i as f64 * 713.4;
            let z = i as f64 * -419.8;
            let sa = gen_a.sample_terrain(x, z);
            let sb = gen_b.sample_terrain(x, z);
            assert_eq!(sa.height, sb.height);
            assert_eq!(sa.normal, sb.normal);
            assert_eq!(sa.biome, sb.biome);
            assert_eq!(sa.region, sb.region);
        }
    }

    #[test]
    fn thermal_erosion_reduces_sharp_spikes_without_nan() {
        let mut h = vec![0.0f32; 9 * 9];
        h[4 * 9 + 4] = 100.0;
        apply_thermal_erosion(&mut h, 9, 4.0, 12);
        assert!(h.iter().all(|v| v.is_finite()));
        assert!(h[4 * 9 + 4] < 100.0);
        assert!(h[4 * 9 + 3] > 0.0);
    }

    #[test]
    fn streaming_planner_respects_frame_and_memory_budgets() {
        let profile = QualityProfile::for_tier(QualityTier::Entry);
        let mut planner = ChunkStreamingPlanner::default();
        let cam = ChunkId::new(10, -5);

        // Step 1: must not exceed max_chunks_per_frame
        let d1 = planner.plan_step(cam, [0.0, -1.0], &profile);
        assert!(d1.to_load.len() <= profile.max_chunks_per_frame);
        assert_eq!(d1.to_load[0].0, cam);
        assert_eq!(d1.to_load[0].1, TerrainLod::Lod0);

        // Converge over many frames
        for _ in 0..80 {
            planner.plan_step(cam, [0.0, -1.0], &profile);
        }
        assert!(planner.resident_count() <= profile.max_resident_chunks);
        assert!(planner.total_memory_kib() <= profile.streaming_memory_budget_mib * 1024);

        // Teleport far away -> old chunks should evict
        let far_cam = ChunkId::new(500, 500);
        let d_far = planner.plan_step(far_cam, [1.0, 0.0], &profile);
        assert!(!d_far.to_evict.is_empty());
        assert!(planner.resident_count() <= profile.max_resident_chunks);
    }

    #[test]
    fn frame_time_monitor_computes_percentiles_and_scales_down_when_slow() {
        let mut mon = FrameTimeMonitor::new(60);
        for _ in 0..50 {
            mon.record_frame_seconds(0.028); // 28ms -> > 16.67 * 1.25
        }
        let m = mon.metrics();
        assert!((m.p95_ms - 28.0).abs() < 0.1);
        let next = mon.recommend_render_scale(1.0, 16.67);
        assert!((next - 0.95).abs() < 1e-5);
    }

    #[test]
    fn region_waypoints_span_all_four_interconnected_regions() {
        let cfg = WorldConfig::default();
        let wps = default_region_waypoints(&cfg);
        let generator = WorldGenerator::new(cfg.clone());
        let mut seen = std::collections::HashSet::new();
        for wp in wps {
            let s = generator.sample_terrain(wp.world_xz[0], wp.world_xz[1]);
            assert!(s.height.is_finite());
            seen.insert(s.region);
        }
        assert_eq!(seen.len(), 4);
    }
}

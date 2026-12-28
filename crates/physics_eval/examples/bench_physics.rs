use physics_eval::run_rapier_terrain_evaluation;
use world_core::{ChunkId, WorldConfig, WorldGenerator};

fn main() {
    let cfg = WorldConfig::default();
    let generator = WorldGenerator::new(cfg.clone());
    let chunk = ChunkId::from_world_xz(
        cfg.region_size_meters * 0.35,
        cfg.region_size_meters * 0.38,
        &cfg,
    );
    let report = run_rapier_terrain_evaluation(&generator, chunk, 32);
    println!("=== Rapier Physics Evaluation Benchmark ===");
    println!("{report:#?}");
}

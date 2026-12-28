use std::time::Instant;
use world_core::{
    populate_chunk_content, ChunkId, ChunkStreamingPlanner, QualityProfile, QualityTier,
    WorldConfig, WorldGenerator,
};

fn main() {
    let cfg = WorldConfig::default();
    let generator = WorldGenerator::new(cfg.clone());

    // 1. Analytical terrain sampling throughput (65,536 samples)
    let t0 = Instant::now();
    let mut acc = 0.0f64;
    for z in 0..256 {
        for x in 0..256 {
            let s = generator.sample_terrain(x as f64 * 11.5, z as f64 * 11.5);
            acc += s.height as f64;
        }
    }
    std::hint::black_box(acc);
    let sample_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Offline tile heightfield + thermal erosion (129x129 tile, 16 iterations)
    let t1 = Instant::now();
    let eroded = generator.generate_eroded_heightfield(1024.0, 1024.0, 129, 2.0, 16);
    std::hint::black_box(eroded.len());
    let erosion_ms = t1.elapsed().as_secs_f64() * 1000.0;

    // 3. Streaming planner + structure/vegetation placement across 100 frames
    let profile = QualityProfile::for_tier(QualityTier::High);
    let mut planner = ChunkStreamingPlanner::default();
    let t2 = Instant::now();
    let mut loaded_total = 0usize;
    for f in 0..100 {
        let cam = ChunkId::new(20 + f / 4, 20);
        let d = planner.plan_step(cam, [1.0, 0.0], &profile);
        for (c, _) in &d.to_load {
            let content = populate_chunk_content(&generator, *c, profile.vegetation_density);
            std::hint::black_box(content.vegetation.len());
            loaded_total += 1;
        }
    }
    let stream_ms = t2.elapsed().as_secs_f64() * 1000.0;

    println!("=== world_core Benchmark ===");
    println!("65,536 terrain samples: {:.2} ms ({:.2} us/sample)", sample_ms, sample_ms * 1000.0 / 65536.0);
    println!("129x129 tile + 16 thermal erosion iters: {:.2} ms", erosion_ms);
    println!("100-frame High streaming + content pop ({loaded_total} chunks): {:.2} ms (resident={}, mem={} KiB)", stream_ms, planner.resident_count(), planner.total_memory_kib());
}

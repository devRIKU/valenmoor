use bevy::prelude::*;
use bevy_rapier3d::prelude::*;
use bevy_rapier3d::rapier::prelude::{
    BroadPhaseBvh, CCDSolver, ColliderBuilder, ColliderSet, IntegrationParameters,
    IslandManager, NarrowPhase, PhysicsPipeline, QueryFilter, RigidBodyBuilder, RigidBodySet,
    Vector,
};
use world_core::{ChunkId, WorldGenerator};

/// Result of evaluating Rapier heightfield construction + raycast/step overhead
/// against analytical heightfield sampling for open-world terrain chunks.
#[derive(Debug, Clone)]
pub struct RapierEvalReport {
    pub chunk: ChunkId,
    pub grid_samples: usize,
    pub collider_build_us: u128,
    pub raycast_1000_us: u128,
    pub analytical_1000_us: u128,
    pub physics_step_60_frames_us: u128,
    pub max_height_error_m: f32,
}

/// Builds a Rapier `Collider::heightfield` for a `world_core` chunk.
/// Note: Rapier expects column-major heights of size `num_rows * num_cols` with total span `scale`.
pub fn build_chunk_heightfield_collider(
    generator: &WorldGenerator,
    chunk: ChunkId,
    subdivisions: usize,
) -> Collider {
    let cfg = generator.config();
    let (ox, oz) = chunk.world_origin_xz(cfg);
    let size = cfg.chunk_size_meters;
    let n = subdivisions + 1;
    let step = size / subdivisions as f64;

    // Rapier 3D heightfield maps row index along Z and col index along X (centered at origin).
    let mut heights = Vec::with_capacity(n * n);
    for col in 0..n {
        for row in 0..n {
            let wx = ox + col as f64 * step;
            let wz = oz + row as f64 * step;
            heights.push(generator.sample_height(wx, wz));
        }
    }

    Collider::heightfield(
        heights,
        n,
        n,
        Vec3::new(size as f32, 1.0, size as f32),
    )
}

/// Runs a deterministic benchmark comparing Rapier heightfield raycasts & rigidbody steps
/// against direct analytical `WorldGenerator::sample_height` queries.
pub fn run_rapier_terrain_evaluation(
    generator: &WorldGenerator,
    chunk: ChunkId,
    subdivisions: usize,
) -> RapierEvalReport {
    let cfg = generator.config();
    let (ox, oz) = chunk.world_origin_xz(cfg);
    let size = cfg.chunk_size_meters;
    let n = subdivisions + 1;
    let step = size / subdivisions as f64;

    let t0 = std::time::Instant::now();
    let mut heights = Vec::with_capacity(n * n);
    for col in 0..n {
        for row in 0..n {
            let wx = ox + col as f64 * step;
            let wz = oz + row as f64 * step;
            heights.push(generator.sample_height(wx, wz));
        }
    }
    let hf_shape = bevy_rapier3d::rapier::prelude::Array2::new(n, n, heights);
    let hf_collider = ColliderBuilder::heightfield(
        hf_shape,
        Vector::new(size as f32, 1.0, size as f32),
    )
    .translation(Vector::new(
        (ox + size * 0.5) as f32,
        0.0,
        (oz + size * 0.5) as f32,
    ))
    .build();
    let collider_build_us = t0.elapsed().as_micros();

    let mut bodies = RigidBodySet::new();
    let mut colliders = ColliderSet::new();
    colliders.insert(hf_collider);

    // Dynamic capsule actor dropped onto terrain
    let center_x = (ox + size * 0.5) as f32;
    let center_z = (oz + size * 0.5) as f32;
    let ground_h = generator.sample_height(center_x as f64, center_z as f64);
    let actor_rb = RigidBodyBuilder::dynamic()
        .translation(Vector::new(center_x, ground_h + 3.0, center_z))
        .build();
    let actor_handle = bodies.insert(actor_rb);
    let actor_col = ColliderBuilder::capsule_y(0.6, 0.35).build();
    colliders.insert_with_parent(actor_col, actor_handle, &mut bodies);

    let mut pipeline = PhysicsPipeline::new();
    let gravity = Vector::new(0.0, -9.81, 0.0);
    let integration_parameters = IntegrationParameters::default();
    let mut islands = IslandManager::new();
    let mut broad_phase = BroadPhaseBvh::new();
    let mut narrow_phase = NarrowPhase::new();
    let mut impulse_joints = bevy_rapier3d::rapier::prelude::ImpulseJointSet::new();
    let mut multibody_joints = bevy_rapier3d::rapier::prelude::MultibodyJointSet::new();
    let mut ccd = CCDSolver::new();

    // Step 1 frame to build BVH & query pipeline
    pipeline.step(
        gravity,
        &integration_parameters,
        &mut islands,
        &mut broad_phase,
        &mut narrow_phase,
        &mut bodies,
        &mut colliders,
        &mut impulse_joints,
        &mut multibody_joints,
        &mut ccd,
        &(),
        &(),
    );

    // Benchmark 1000 Rapier raycasts vs analytical sample_height
    let query_pipeline = broad_phase.as_query_pipeline(
        narrow_phase.query_dispatcher(),
        &bodies,
        &colliders,
        QueryFilter::only_fixed(),
    );
    let mut max_height_error_m = 0.0f32;
    let t_ray = std::time::Instant::now();
    for i in 0..1000 {
        let fx = (i % 32) as f64 / 32.0;
        let fz = (i / 32) as f64 / 32.0;
        let rx = (ox + 1.0 + fx * (size - 2.0)) as f32;
        let rz = (oz + 1.0 + fz * (size - 2.0)) as f32;
        let ray = bevy_rapier3d::rapier::prelude::Ray::new(
            Vector::new(rx, 600.0, rz),
            Vector::new(0.0, -1.0, 0.0),
        );
        if let Some((_, toi)) = query_pipeline.cast_ray(&ray, 1200.0, true) {
            let hit_y = 600.0 - toi;
            let analytical_y = generator.sample_height(rx as f64, rz as f64);
            max_height_error_m = max_height_error_m.max((hit_y - analytical_y).abs());
        }
    }
    let raycast_1000_us = t_ray.elapsed().as_micros();

    let t_ana = std::time::Instant::now();
    let mut sink = 0.0f32;
    for i in 0..1000 {
        let fx = (i % 32) as f64 / 32.0;
        let fz = (i / 32) as f64 / 32.0;
        let rx = ox + 1.0 + fx * (size - 2.0);
        let rz = oz + 1.0 + fz * (size - 2.0);
        sink += generator.sample_height(rx, rz);
    }
    std::hint::black_box(sink);
    let analytical_1000_us = t_ana.elapsed().as_micros();

    let t_step = std::time::Instant::now();
    for _ in 0..60 {
        pipeline.step(
            gravity,
            &integration_parameters,
            &mut islands,
            &mut broad_phase,
            &mut narrow_phase,
            &mut bodies,
            &mut colliders,
            &mut impulse_joints,
            &mut multibody_joints,
            &mut ccd,
            &(),
            &(),
        );
    }
    let physics_step_60_frames_us = t_step.elapsed().as_micros();

    RapierEvalReport {
        chunk,
        grid_samples: n * n,
        collider_build_us,
        raycast_1000_us,
        analytical_1000_us,
        physics_step_60_frames_us,
        max_height_error_m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::WorldConfig;

    #[test]
    fn rapier_heightfield_matches_analytical_terrain_and_runs_cleanly() {
        let cfg = WorldConfig::default();
        let generator = WorldGenerator::new(cfg.clone());
        let chunk = ChunkId::from_world_xz(cfg.region_size_meters * 0.35, cfg.region_size_meters * 0.38, &cfg);
        let report = run_rapier_terrain_evaluation(&generator, chunk, 32);
        assert_eq!(report.grid_samples, 33 * 33);
        // 2m grid interpolation vs analytical curve should stay within reasonable bounds on smooth plateau
        assert!(report.max_height_error_m < 1.5, "err={}", report.max_height_error_m);
        println!("Rapier Eval Report: {report:#?}");
    }
}

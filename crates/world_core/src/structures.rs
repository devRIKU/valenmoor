use crate::{
    biome::BiomeId,
    coords::ChunkId,
    terrain_gen::WorldGenerator,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LandmarkKind {
    MedievalKeep,
    Watchtower,
    TimberCottage,
    StoneBridge,
    AncientMonolith,
    Windmill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VegetationKind {
    OakTree,
    AlpinePine,
    HighlandBoulder,
    ShrubCluster,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LandmarkPlacement {
    pub kind: LandmarkKind,
    pub world_pos: [f64; 3],
    pub yaw_radians: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VegetationPlacement {
    pub kind: VegetationKind,
    pub world_pos: [f64; 3],
    pub yaw_radians: f32,
    pub scale: f32,
    pub biome: BiomeId,
}

#[derive(Debug, Clone)]
pub struct ChunkContent {
    pub chunk: ChunkId,
    pub landmarks: Vec<LandmarkPlacement>,
    pub vegetation: Vec<VegetationPlacement>,
}

fn hash_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn rand01(state: &mut u64) -> f32 {
    *state = hash_u64(*state);
    ((*state >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Deterministically places medieval architecture, landmarks, and biome-appropriate vegetation
/// inside a chunk, anchored strictly to sampled terrain height and slope.
pub fn populate_chunk_content(
    generator: &WorldGenerator,
    chunk: ChunkId,
    vegetation_density: f32,
) -> ChunkContent {
    let cfg = generator.config();
    let (ox, oz) = chunk.world_origin_xz(cfg);
    let size = cfg.chunk_size_meters;

    let mut rng = cfg.seed
        ^ ((chunk.x as i64 as u64).wrapping_mul(0x517C_C1B7_2722_0A95))
        ^ ((chunk.z as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));

    let mut landmarks = Vec::new();
    let mut vegetation = Vec::new();

    // Guaranteed hero landmarks near the primary region exploration hubs
    let hero_chunk_emerald = ChunkId::from_world_xz(cfg.region_size_meters * 0.35 + 75.0, cfg.region_size_meters * 0.38 - 65.0, cfg);
    let hero_chunk_citadel = ChunkId::from_world_xz(cfg.region_size_meters * 1.25 - 60.0, cfg.region_size_meters * 0.42 - 70.0, cfg);
    let hero_chunk_coast = ChunkId::from_world_xz(cfg.region_size_meters * 0.45 + 50.0, cfg.region_size_meters * 1.28 + 40.0, cfg);
    let hero_chunk_frost = ChunkId::from_world_xz(cfg.region_size_meters * 1.38 - 40.0, cfg.region_size_meters * 1.35 - 50.0, cfg);

    if chunk == hero_chunk_emerald {
        let wx = ox + size * 0.5;
        let wz = oz + size * 0.5;
        let sample = generator.sample_terrain(wx, wz);
        landmarks.push(LandmarkPlacement {
            kind: LandmarkKind::MedievalKeep,
            world_pos: [wx, sample.height as f64, wz],
            yaw_radians: 0.4,
            scale: 1.15,
        });
        let cx = ox + size * 0.22;
        let cz = oz + size * 0.78;
        let cs = generator.sample_terrain(cx, cz);
        landmarks.push(LandmarkPlacement {
            kind: LandmarkKind::TimberCottage,
            world_pos: [cx, cs.height as f64, cz],
            yaw_radians: 1.1,
            scale: 1.0,
        });
    } else if chunk == hero_chunk_citadel {
        let wx = ox + size * 0.5;
        let wz = oz + size * 0.5;
        let sample = generator.sample_terrain(wx, wz);
        landmarks.push(LandmarkPlacement {
            kind: LandmarkKind::MedievalKeep,
            world_pos: [wx, sample.height as f64, wz],
            yaw_radians: -0.6,
            scale: 1.3,
        });
    } else if chunk == hero_chunk_coast {
        let wx = ox + size * 0.5;
        let wz = oz + size * 0.5;
        let sample = generator.sample_terrain(wx, wz);
        landmarks.push(LandmarkPlacement {
            kind: LandmarkKind::Watchtower,
            world_pos: [wx, sample.height.max(cfg.sea_level_meters + 2.0) as f64, wz],
            yaw_radians: 0.9,
            scale: 1.2,
        });
    } else if chunk == hero_chunk_frost {
        let wx = ox + size * 0.5;
        let wz = oz + size * 0.5;
        let sample = generator.sample_terrain(wx, wz);
        landmarks.push(LandmarkPlacement {
            kind: LandmarkKind::AncientMonolith,
            world_pos: [wx, sample.height as f64, wz],
            yaw_radians: 0.25,
            scale: 1.4,
        });
    } else {
        // Procedural settlement/landmark roll per chunk
        let roll = rand01(&mut rng);
        if roll < 0.085 {
            let lx = ox + (0.2 + rand01(&mut rng) as f64 * 0.6) * size;
            let lz = oz + (0.2 + rand01(&mut rng) as f64 * 0.6) * size;
            let s = generator.sample_terrain(lx, lz);
            if s.height > cfg.sea_level_meters + 2.5 && s.slope < 0.28 {
                let kind = match s.biome {
                    BiomeId::EmeraldLowlands | BiomeId::RiverBasin => {
                        if roll < 0.03 {
                            LandmarkKind::Windmill
                        } else {
                            LandmarkKind::TimberCottage
                        }
                    }
                    BiomeId::GoldenSteppe => LandmarkKind::Watchtower,
                    BiomeId::HighlandCrags | BiomeId::GlacialPeaks => LandmarkKind::AncientMonolith,
                    BiomeId::SunlitCoast => LandmarkKind::Watchtower,
                    BiomeId::AncientWeald => LandmarkKind::AncientMonolith,
                };
                landmarks.push(LandmarkPlacement {
                    kind,
                    world_pos: [lx, s.height as f64, lz],
                    yaw_radians: rand01(&mut rng) * std::f32::consts::TAU,
                    scale: 0.9 + rand01(&mut rng) * 0.35,
                });
            } else if s.river_depth > 2.5 && s.slope < 0.35 {
                landmarks.push(LandmarkPlacement {
                    kind: LandmarkKind::StoneBridge,
                    world_pos: [lx, (cfg.sea_level_meters + 3.0).max(s.height + 2.5) as f64, lz],
                    yaw_radians: rand01(&mut rng) * std::f32::consts::PI,
                    scale: 1.0,
                });
            }
        }
    }

    // Vegetation placement weighted by biome & quality profile density
    let center_sample = generator.sample_terrain(ox + size * 0.5, oz + size * 0.5);
    let max_props = ((18.0 * center_sample.biome.tree_density() * vegetation_density).round() as usize).clamp(1, 32);

    for _ in 0..max_props {
        let vx = ox + rand01(&mut rng) as f64 * size;
        let vz = oz + rand01(&mut rng) as f64 * size;
        let s = generator.sample_terrain(vx, vz);

        if s.height < cfg.sea_level_meters + 0.8 || s.slope > 0.52 {
            continue;
        }
        // Keep clear of any landmark footprint
        if landmarks.iter().any(|lm| {
            let dx = lm.world_pos[0] - vx;
            let dz = lm.world_pos[2] - vz;
            dx * dx + dz * dz < 14.0 * 14.0
        }) {
            continue;
        }

        let r_kind = rand01(&mut rng);
        let kind = match s.biome {
            BiomeId::AncientWeald | BiomeId::EmeraldLowlands | BiomeId::RiverBasin => {
                if r_kind < 0.55 {
                    VegetationKind::OakTree
                } else if r_kind < 0.82 {
                    VegetationKind::ShrubCluster
                } else {
                    VegetationKind::HighlandBoulder
                }
            }
            BiomeId::HighlandCrags | BiomeId::GlacialPeaks => {
                if r_kind < 0.50 {
                    VegetationKind::AlpinePine
                } else {
                    VegetationKind::HighlandBoulder
                }
            }
            BiomeId::GoldenSteppe | BiomeId::SunlitCoast => {
                if r_kind < 0.35 {
                    VegetationKind::OakTree
                } else if r_kind < 0.70 {
                    VegetationKind::ShrubCluster
                } else {
                    VegetationKind::HighlandBoulder
                }
            }
        };

        vegetation.push(VegetationPlacement {
            kind,
            world_pos: [vx, s.height as f64, vz],
            yaw_radians: rand01(&mut rng) * std::f32::consts::TAU,
            scale: 0.75 + rand01(&mut rng) * 0.65,
            biome: s.biome,
        });
    }

    ChunkContent {
        chunk,
        landmarks,
        vegetation,
    }
}

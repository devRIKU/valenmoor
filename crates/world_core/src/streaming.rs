use crate::{
    coords::ChunkId,
    quality::QualityProfile,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Discrete terrain LOD tiers for chunked rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TerrainLod {
    /// 64m chunk @ 32x32 quads (2m vertex spacing) — close hero detail.
    Lod0 = 0,
    /// 64m chunk @ 16x16 quads (4m vertex spacing) — mid-field.
    Lod1 = 1,
    /// 64m chunk @ 8x8 quads (8m vertex spacing) — distant field.
    Lod2 = 2,
    /// 64m chunk @ 4x4 quads (16m vertex spacing) — horizon transition before clipmaps.
    Lod3 = 3,
}

impl TerrainLod {
    pub fn subdivisions(self) -> usize {
        match self {
            TerrainLod::Lod0 => 32,
            TerrainLod::Lod1 => 16,
            TerrainLod::Lod2 => 8,
            TerrainLod::Lod3 => 4,
        }
    }

    pub fn from_chunk_distance(dist: i32) -> Self {
        match dist {
            0..=2 => TerrainLod::Lod0,
            3..=5 => TerrainLod::Lod1,
            6..=8 => TerrainLod::Lod2,
            _ => TerrainLod::Lod3,
        }
    }

    /// Approximate CPU+GPU mesh + collider memory footprint in KiB.
    pub fn estimated_memory_kib(self) -> usize {
        let n = self.subdivisions() + 1;
        let verts = n * n;
        let tris = self.subdivisions() * self.subdivisions() * 2;
        // ~40 bytes/vert (pos+normal+uv+color) + 12 bytes/tri indices
        (verts * 40 + tris * 12) / 1024 + 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResidentChunkMeta {
    pub chunk: ChunkId,
    pub lod: TerrainLod,
    pub last_used_frame: u64,
    pub memory_kib: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingDelta {
    pub to_load: Vec<(ChunkId, TerrainLod)>,
    pub to_upgrade_lod: Vec<(ChunkId, TerrainLod)>,
    pub to_evict: Vec<ChunkId>,
}

/// Camera-driven, budget-aware chunk & LOD streaming planner with LRU eviction.
#[derive(Debug, Default)]
pub struct ChunkStreamingPlanner {
    resident: HashMap<ChunkId, ResidentChunkMeta>,
    frame_counter: u64,
}

impl ChunkStreamingPlanner {
    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }

    pub fn total_memory_kib(&self) -> usize {
        self.resident.values().map(|m| m.memory_kib).sum()
    }

    pub fn get_lod(&self, chunk: ChunkId) -> Option<TerrainLod> {
        self.resident.get(&chunk).map(|m| m.lod)
    }

    /// Computes which chunks should be loaded, upgraded/downgraded in LOD, or evicted this frame
    /// while strictly honoring `profile.max_chunks_per_frame` and `profile.max_resident_chunks`.
    pub fn plan_step(
        &mut self,
        camera_chunk: ChunkId,
        camera_forward_xz: [f32; 2],
        profile: &QualityProfile,
    ) -> StreamingDelta {
        self.frame_counter += 1;
        let r = profile.view_distance_chunks;
        let fwd_len = (camera_forward_xz[0] * camera_forward_xz[0]
            + camera_forward_xz[1] * camera_forward_xz[1])
            .sqrt();
        let fwd = if fwd_len > 1e-4 {
            [camera_forward_xz[0] / fwd_len, camera_forward_xz[1] / fwd_len]
        } else {
            [0.0, -1.0]
        };

        let mut desired: HashSet<ChunkId> = HashSet::new();
        let mut missing_candidates: Vec<(f32, ChunkId, TerrainLod)> = Vec::new();
        let mut lod_updates: Vec<(f32, ChunkId, TerrainLod)> = Vec::new();

        for dz in -r..=r {
            for dx in -r..=r {
                let c = ChunkId::new(camera_chunk.x + dx, camera_chunk.z + dz);
                let cheb = dx.abs().max(dz.abs());
                let euclid_sq = (dx * dx + dz * dz) as f32;
                // Slightly circular horizon culling beyond square corners
                if euclid_sq > ((r as f32 + 0.5) * (r as f32 + 0.5)) {
                    continue;
                }
                desired.insert(c);
                let target_lod = TerrainLod::from_chunk_distance(cheb);

                // Priority score: smaller is higher priority; bias toward chunks in front of camera
                let dist = euclid_sq.sqrt();
                let dir_bias = if dist > 0.1 {
                    let nx = dx as f32 / dist;
                    let nz = dz as f32 / dist;
                    let dot = nx * fwd[0] + nz * fwd[1];
                    (1.0 - dot) * 1.25
                } else {
                    0.0
                };
                let score = dist + dir_bias;

                if let Some(meta) = self.resident.get_mut(&c) {
                    meta.last_used_frame = self.frame_counter;
                    if meta.lod != target_lod {
                        lod_updates.push((score, c, target_lod));
                    }
                } else {
                    missing_candidates.push((score, c, target_lod));
                }
            }
        }

        missing_candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        lod_updates.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let budget = profile.max_chunks_per_frame.max(1);
        let mut ops_used = 0usize;

        let mut to_load = Vec::new();
        for (_, c, lod) in missing_candidates {
            if ops_used >= budget {
                break;
            }
            self.resident.insert(
                c,
                ResidentChunkMeta {
                    chunk: c,
                    lod,
                    last_used_frame: self.frame_counter,
                    memory_kib: lod.estimated_memory_kib(),
                },
            );
            to_load.push((c, lod));
            ops_used += 1;
        }

        let mut to_upgrade_lod = Vec::new();
        for (_, c, lod) in lod_updates {
            if ops_used >= budget {
                break;
            }
            if let Some(meta) = self.resident.get_mut(&c) {
                meta.lod = lod;
                meta.memory_kib = lod.estimated_memory_kib();
            }
            to_upgrade_lod.push((c, lod));
            ops_used += 1;
        }

        // Evict out-of-range chunks first, then LRU if over memory/chunk caps
        let mut to_evict = Vec::new();
        let out_of_range: Vec<ChunkId> = self
            .resident
            .keys()
            .copied()
            .filter(|c| !desired.contains(c))
            .collect();
        for c in out_of_range {
            if self.resident.len() <= profile.max_resident_chunks
                && c.chebyshev_distance(camera_chunk) <= r + 1
                && self.total_memory_kib() <= profile.streaming_memory_budget_mib * 1024
            {
                continue;
            }
            self.resident.remove(&c);
            to_evict.push(c);
        }

        let mem_limit_kib = profile.streaming_memory_budget_mib * 1024;
        while self.resident.len() > profile.max_resident_chunks || self.total_memory_kib() > mem_limit_kib {
            if let Some((&oldest_chunk, _)) = self
                .resident
                .iter()
                .filter(|(c, _)| **c != camera_chunk)
                .min_by_key(|(c, m)| (m.last_used_frame, -c.chebyshev_distance(camera_chunk)))
            {
                self.resident.remove(&oldest_chunk);
                to_evict.push(oldest_chunk);
            } else {
                break;
            }
        }

        StreamingDelta {
            to_load,
            to_upgrade_lod,
            to_evict,
        }
    }
}

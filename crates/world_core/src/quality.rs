use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualityTier {
    Entry,
    Balanced,
    High,
    Ultra,
}

impl QualityTier {
    pub fn as_str(self) -> &'static str {
        match self {
            QualityTier::Entry => "Entry",
            QualityTier::Balanced => "Balanced",
            QualityTier::High => "High",
            QualityTier::Ultra => "Ultra",
        }
    }

    pub fn from_str_insensitive(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "entry" | "low" => Some(QualityTier::Entry),
            "balanced" | "medium" => Some(QualityTier::Balanced),
            "high" => Some(QualityTier::High),
            "ultra" => Some(QualityTier::Ultra),
            _ => None,
        }
    }
}

/// Explicit CPU, GPU, memory, and streaming budgets per quality profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QualityProfile {
    pub tier: QualityTier,
    /// Streaming radius around camera in chunks (1 chunk = 64m).
    pub view_distance_chunks: i32,
    /// Maximum resident chunks held in memory before LRU eviction.
    pub max_resident_chunks: usize,
    /// Max terrain chunks generated/uploaded per frame (CPU/streaming budget).
    pub max_chunks_per_frame: usize,
    /// Number of concentric geometry clipmap rings for far-horizon terrain.
    pub clipmap_rings: usize,
    /// Dynamic resolution scale factor (0.65..=1.0).
    pub render_scale: f32,
    /// Shadow map resolution in pixels (1024..4096).
    pub shadow_map_size: usize,
    /// Number of directional shadow cascades (2..4).
    pub shadow_cascades: usize,
    /// Maximum shadow distance in meters.
    pub shadow_max_distance: f32,
    /// Vegetation density multiplier (0.25..1.5).
    pub vegetation_density: f32,
    /// Target frame time budget in ms (e.g., 16.67ms for 60 FPS).
    pub target_frame_time_ms: f32,
    /// Whether physical atmospheric scattering is enabled (requires WebGPU/Native).
    pub enable_atmosphere_scattering: bool,
    /// Memory budget for resident chunk geometry/data in MiB.
    pub streaming_memory_budget_mib: usize,
}

impl QualityProfile {
    pub fn for_tier(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Entry => Self {
                tier,
                view_distance_chunks: 5, // 320m detailed chunks + clipmaps to 4km
                max_resident_chunks: 169,
                max_chunks_per_frame: 2,
                clipmap_rings: 3,
                render_scale: 0.75,
                shadow_map_size: 1024,
                shadow_cascades: 2,
                shadow_max_distance: 220.0,
                vegetation_density: 0.35,
                target_frame_time_ms: 16.67,
                enable_atmosphere_scattering: false,
                streaming_memory_budget_mib: 64,
            },
            QualityTier::Balanced => Self {
                tier,
                view_distance_chunks: 7, // 448m detailed chunks + clipmaps to 6km
                max_resident_chunks: 289,
                max_chunks_per_frame: 4,
                clipmap_rings: 4,
                render_scale: 0.90,
                shadow_map_size: 2048,
                shadow_cascades: 3,
                shadow_max_distance: 360.0,
                vegetation_density: 0.70,
                target_frame_time_ms: 16.67,
                enable_atmosphere_scattering: true,
                streaming_memory_budget_mib: 128,
            },
            QualityTier::High => Self {
                tier,
                view_distance_chunks: 10, // 640m detailed chunks + clipmaps to 10km
                max_resident_chunks: 529,
                max_chunks_per_frame: 6,
                clipmap_rings: 5,
                render_scale: 1.0,
                shadow_map_size: 2048,
                shadow_cascades: 4,
                shadow_max_distance: 520.0,
                vegetation_density: 1.0,
                target_frame_time_ms: 16.67,
                enable_atmosphere_scattering: true,
                streaming_memory_budget_mib: 256,
            },
            QualityTier::Ultra => Self {
                tier,
                view_distance_chunks: 13, // 832m detailed chunks + clipmaps to 14km
                max_resident_chunks: 841,
                max_chunks_per_frame: 8,
                clipmap_rings: 6,
                render_scale: 1.0,
                shadow_map_size: 4096,
                shadow_cascades: 4,
                shadow_max_distance: 760.0,
                vegetation_density: 1.35,
                target_frame_time_ms: 16.67,
                enable_atmosphere_scattering: true,
                streaming_memory_budget_mib: 512,
            },
        }
    }
}

/// Measures frame-time consistency (not just average FPS) across a rolling window.
#[derive(Debug, Clone)]
pub struct FrameTimeMonitor {
    samples_ms: VecDeque<f32>,
    capacity: usize,
    total_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameTimeMetrics {
    pub sample_count: usize,
    pub total_frames: u64,
    pub avg_ms: f32,
    pub avg_fps: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
}

impl Default for FrameTimeMonitor {
    fn default() -> Self {
        Self::new(180)
    }
}

impl FrameTimeMonitor {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples_ms: VecDeque::with_capacity(capacity.max(1)),
            capacity: capacity.max(1),
            total_frames: 0,
        }
    }

    pub fn record_frame_seconds(&mut self, dt_secs: f32) {
        let ms = (dt_secs * 1000.0).clamp(0.05, 500.0);
        if self.samples_ms.len() == self.capacity {
            self.samples_ms.pop_front();
        }
        self.samples_ms.push_back(ms);
        self.total_frames += 1;
    }

    pub fn metrics(&self) -> FrameTimeMetrics {
        if self.samples_ms.is_empty() {
            return FrameTimeMetrics {
                sample_count: 0,
                total_frames: self.total_frames,
                avg_ms: 0.0,
                avg_fps: 0.0,
                p50_ms: 0.0,
                p95_ms: 0.0,
                p99_ms: 0.0,
                max_ms: 0.0,
            };
        }
        let mut sorted: Vec<f32> = self.samples_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = sorted.len();
        let sum: f32 = sorted.iter().sum();
        let avg_ms = sum / n as f32;
        let pct = |p: f32| -> f32 {
            let idx = ((n - 1) as f32 * p).round() as usize;
            sorted[idx.min(n - 1)]
        };
        FrameTimeMetrics {
            sample_count: n,
            total_frames: self.total_frames,
            avg_ms,
            avg_fps: if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 },
            p50_ms: pct(0.50),
            p95_ms: pct(0.95),
            p99_ms: pct(0.99),
            max_ms: sorted[n - 1],
        }
    }

    /// Adaptive resolution controller: adjusts dynamic render scale between 0.65 and 1.0
    /// based on P95 frame-time consistency vs target frame budget.
    pub fn recommend_render_scale(&self, current_scale: f32, target_ms: f32) -> f32 {
        if self.samples_ms.len() < 30 {
            return current_scale;
        }
        let m = self.metrics();
        if m.p95_ms > target_ms * 1.25 {
            (current_scale - 0.05).max(0.65)
        } else if m.p95_ms < target_ms * 0.80 {
            (current_scale + 0.05).min(1.0)
        } else {
            current_scale
        }
    }
}

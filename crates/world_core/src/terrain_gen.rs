use crate::{
    biome::{classify_biome, BiomeId},
    config::WorldConfig,
    coords::RegionId,
};
use noise::{NoiseFn, Perlin};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainSample {
    pub height: f32,
    pub normal: [f32; 3],
    pub slope: f32,
    pub river_depth: f32,
    pub moisture: f32,
    pub temperature: f32,
    pub biome: BiomeId,
    pub region: RegionId,
}

/// Deterministic procedural world generator supporting analytical runtime sampling
/// (for seamless chunk LODs and geometry clipmaps) as well as offline tile erosion.
#[derive(Debug, Clone)]
pub struct WorldGenerator {
    config: WorldConfig,
    continental: Perlin,
    mountain_ridge: Perlin,
    detail: Perlin,
    river_warp: Perlin,
    moisture: Perlin,
    temperature: Perlin,
}

impl WorldGenerator {
    pub fn new(config: WorldConfig) -> Self {
        let s = config.seed;
        let mix = |salt: u64| -> u32 {
            let mut x = s ^ salt;
            x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            x ^= x >> 30;
            x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x ^= x >> 27;
            (x ^ (x >> 31)) as u32
        };
        Self {
            config,
            continental: Perlin::new(mix(0x1111)),
            mountain_ridge: Perlin::new(mix(0x2222)),
            detail: Perlin::new(mix(0x3333)),
            river_warp: Perlin::new(mix(0x4444)),
            moisture: Perlin::new(mix(0x5555)),
            temperature: Perlin::new(mix(0x6666)),
        }
    }

    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    fn fbm_perlin(noise: &Perlin, x: f64, z: f64, octaves: u32, lacunarity: f64, gain: f64) -> f64 {
        let mut amp = 1.0;
        let mut freq = 1.0;
        let mut sum = 0.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            sum += noise.get([x * freq, z * freq]) * amp;
            norm += amp;
            amp *= gain;
            freq *= lacunarity;
        }
        if norm > 0.0 { sum / norm } else { 0.0 }
    }

    fn ridged_perlin(noise: &Perlin, x: f64, z: f64, octaves: u32) -> f64 {
        let mut amp = 0.55;
        let mut freq = 1.0;
        let mut sum = 0.0;
        let mut weight = 1.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            let mut signal = 1.0 - noise.get([x * freq, z * freq]).abs();
            signal = signal * signal * weight;
            weight = (signal * 1.6).clamp(0.15, 1.0);
            sum += signal * amp;
            norm += amp;
            amp *= 0.5;
            freq *= 2.05;
        }
        if norm > 0.0 { sum / norm } else { 0.0 }
    }

    /// Smoothly blends regional elevation & climate biases across region boundaries
    /// so interconnected regions transition organically with mountain passes & coastal slopes.
    fn regional_blend(&self, x: f64, z: f64) -> (f32, f32, f32) {
        let r = self.config.region_size_meters;
        let rx = (x / r - 0.5).clamp(-1.0, 2.0);
        let rz = (z / r - 0.5).clamp(-1.0, 2.0);
        let tx = rx.clamp(0.0, 1.0) as f32;
        let tz = rz.clamp(0.0, 1.0) as f32;
        let sx = tx * tx * (3.0 - 2.0 * tx);
        let sz = tz * tz * (3.0 - 2.0 * tz);

        let r00 = RegionId { x: 0, z: 0 }.metadata();
        let r10 = RegionId { x: 1, z: 0 }.metadata();
        let r01 = RegionId { x: 0, z: 1 }.metadata();
        let r11 = RegionId { x: 1, z: 1 }.metadata();

        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let bilerp = |v00, v10, v01, v11| {
            let top = lerp(v00, v10, sx);
            let bot = lerp(v01, v11, sx);
            lerp(top, bot, sz)
        };

        (
            bilerp(r00.elevation_bias, r10.elevation_bias, r01.elevation_bias, r11.elevation_bias),
            bilerp(r00.climate_temp_offset, r10.climate_temp_offset, r01.climate_temp_offset, r11.climate_temp_offset),
            bilerp(r00.climate_moisture_offset, r10.climate_moisture_offset, r01.climate_moisture_offset, r11.climate_moisture_offset),
        )
    }

    /// Computes continuous river channel proximity & carving depth in meters.
    pub fn sample_river_depth(&self, x: f64, z: f64) -> f32 {
        let warp_x = Self::fbm_perlin(&self.river_warp, x * 0.00055, z * 0.00055, 3, 2.0, 0.5) * 320.0;
        let warp_z = Self::fbm_perlin(&self.river_warp, (x + 1900.0) * 0.00055, (z - 1300.0) * 0.00055, 3, 2.0, 0.5) * 320.0;
        let wx = x + warp_x;
        let wz = z + warp_z;

        // Primary river meandering from the northern highlands (Highpass) through Emerald Shire into Sunken Coast
        let river_band = Self::fbm_perlin(&self.river_warp, wx * 0.00028, wz * 0.00028, 2, 2.0, 0.5).abs();
        let channel_width = 0.032;
        if river_band < channel_width {
            let t = 1.0 - (river_band / channel_width) as f32;
            let smooth = t * t * (3.0 - 2.0 * t);
            smooth * 14.0
        } else {
            0.0
        }
    }

    /// Fast height-only evaluation at `(x, z)` in meters.
    pub fn sample_height(&self, x: f64, z: f64) -> f32 {
        let (elev_bias, _, _) = self.regional_blend(x, z);

        // Broad continental rolling swells
        let cont = Self::fbm_perlin(&self.continental, x * 0.00032, z * 0.00032, 4, 2.1, 0.5) as f32;
        // Dramatic alpine ridges modulated by continental mask
        let ridge_raw = Self::ridged_perlin(&self.mountain_ridge, x * 0.00075, z * 0.00075, 5) as f32;
        let ridge_mask = ((cont + 0.35) * 1.15).clamp(0.0, 1.0);
        let mountains = ridge_raw * ridge_raw * ridge_mask * (self.config.max_elevation_meters * 0.78);

        // Medium hill & terrace undulation (stylized stepped cliffs / meadows)
        let hills = Self::fbm_perlin(&self.detail, x * 0.0024, z * 0.0024, 3, 2.0, 0.5) as f32 * 26.0;
        let micro = Self::fbm_perlin(&self.detail, x * 0.011, z * 0.011, 2, 2.0, 0.45) as f32 * 3.8;

        // Gentle highland plateau terrace shaping around mid elevations
        let base_elev = elev_bias + cont * 48.0 + mountains + hills + micro;

        // Carve river valleys & smoothly depress down toward sea level along rivers
        let river_depth = self.sample_river_depth(x, z);
        let river_carve = if river_depth > 0.0 {
            let valley_floor = (base_elev * 0.32).clamp(-6.0, 18.0);
            let blend = (river_depth / 14.0).clamp(0.0, 1.0);
            base_elev * (1.0 - blend) + (valley_floor - river_depth * 0.45) * blend
        } else {
            base_elev
        };

        // Keep Emerald Shire waypoint area navigable and scenic around +18..+42m
        let r = self.config.region_size_meters;
        let dx = x - r * 0.35;
        let dz = z - r * 0.38;
        let dist2 = dx * dx + dz * dz;
        let spawn_blend = (-dist2 / (220.0 * 220.0)).exp() as f32;
        let spawn_plateau = 26.0 + hills * 0.25 + micro * 0.4;
        river_carve * (1.0 - spawn_blend * 0.65) + spawn_plateau * (spawn_blend * 0.65)
    }

    pub fn sample_terrain(&self, x: f64, z: f64) -> TerrainSample {
        let h = self.sample_height(x, z);
        let eps = 1.5;
        let hx_p = self.sample_height(x + eps, z);
        let hx_n = self.sample_height(x - eps, z);
        let hz_p = self.sample_height(x, z + eps);
        let hz_n = self.sample_height(x, z - eps);

        let dx = (hx_p - hx_n) / (2.0 * eps as f32);
        let dz = (hz_p - hz_n) / (2.0 * eps as f32);
        let len = (dx * dx + 1.0 + dz * dz).sqrt();
        let normal = [-dx / len, 1.0 / len, -dz / len];
        let slope = (1.0 - normal[1]).clamp(0.0, 1.0);

        let (_, temp_off, moist_off) = self.regional_blend(x, z);
        let height_above_sea = h - self.config.sea_level_meters;
        let lapse_rate = (height_above_sea.max(0.0) / 360.0) * 0.55;

        let raw_temp = 0.56
            + Self::fbm_perlin(&self.temperature, x * 0.00025, z * 0.00025, 2, 2.0, 0.5) as f32 * 0.28
            + temp_off
            - lapse_rate;
        let temperature = raw_temp.clamp(0.0, 1.0);

        let river_depth = self.sample_river_depth(x, z);
        let raw_moist = 0.50
            + Self::fbm_perlin(&self.moisture, x * 0.00035, z * 0.00035, 3, 2.0, 0.5) as f32 * 0.34
            + moist_off
            + (river_depth / 14.0) * 0.35;
        let moisture = raw_moist.clamp(0.0, 1.0);

        let biome = classify_biome(height_above_sea, slope, moisture, temperature, river_depth);
        let region = RegionId::from_world_xz(x, z, &self.config);

        TerrainSample {
            height: h,
            normal,
            slope,
            river_depth,
            moisture,
            temperature,
            biome,
            region,
        }
    }

    /// Generates a deterministic heightmap grid for an entire terrain tile/chunk and applies
    /// an offline thermal + hydraulic erosion relaxation pass for natural scree & gullies.
    pub fn generate_eroded_heightfield(
        &self,
        origin_x: f64,
        origin_z: f64,
        grid_size: usize,
        spacing_meters: f64,
        erosion_iterations: usize,
    ) -> Vec<f32> {
        let mut heights = Vec::with_capacity(grid_size * grid_size);
        for gz in 0..grid_size {
            for gx in 0..grid_size {
                let wx = origin_x + gx as f64 * spacing_meters;
                let wz = origin_z + gz as f64 * spacing_meters;
                heights.push(self.sample_height(wx, wz));
            }
        }
        apply_thermal_erosion(&mut heights, grid_size, spacing_meters as f32, erosion_iterations);
        heights
    }
}

/// Deterministic thermal + talus erosion smoothing pass for offline tile geography baking.
pub fn apply_thermal_erosion(
    heights: &mut [f32],
    grid_size: usize,
    cell_spacing: f32,
    iterations: usize,
) {
    if grid_size < 3 || heights.len() != grid_size * grid_size || iterations == 0 {
        return;
    }
    let talus = cell_spacing * 0.65;
    let transfer_rate = 0.25;
    let mut delta = vec![0.0f32; heights.len()];

    for _ in 0..iterations {
        delta.fill(0.0);
        for z in 1..(grid_size - 1) {
            for x in 1..(grid_size - 1) {
                let idx = z * grid_size + x;
                let h = heights[idx];
                let neighbors = [
                    idx - 1,
                    idx + 1,
                    idx - grid_size,
                    idx + grid_size,
                ];
                let mut max_diff = 0.0f32;
                let mut total_excess = 0.0f32;
                let mut diffs = [0.0f32; 4];
                for (k, &n_idx) in neighbors.iter().enumerate() {
                    let d = h - heights[n_idx];
                    if d > talus {
                        diffs[k] = d - talus;
                        total_excess += diffs[k];
                        if d > max_diff {
                            max_diff = d;
                        }
                    }
                }
                if total_excess > 0.0 {
                    let move_amt = (max_diff - talus) * transfer_rate;
                    delta[idx] -= move_amt;
                    for (k, &n_idx) in neighbors.iter().enumerate() {
                        if diffs[k] > 0.0 {
                            delta[n_idx] += move_amt * (diffs[k] / total_excess);
                        }
                    }
                }
            }
        }
        for (h, d) in heights.iter_mut().zip(delta.iter()) {
            *h += *d;
        }
    }
}
